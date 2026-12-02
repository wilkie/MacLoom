//! The instructions, decoded by their top four bits as the 68000's opcode map
//! is laid out.

use crate::alu::{C, N, V, X, Z};
use crate::ea::{Allow, Loc};
use crate::{Bus, Cpu, Exit, Fault, Registers, Run, Size, timing};

/// Bits of an opcode.
fn bits(op: u16, shift: u16, width: u16) -> u16 {
    (op >> shift) & ((1 << width) - 1)
}

impl Cpu {
    pub(crate) fn execute(&mut self, bus: &mut impl Bus) -> Run<()> {
        let op = self.fetch(bus)?;
        // The opcode was prefetched in the instruction before's time.
        self.elapsed = 0;
        self.ir = op;
        match op >> 12 {
            0x0 => self.line0(bus, op),
            0x1 => self.move_(bus, op, Size::Byte),
            0x2 => self.move_(bus, op, Size::Long),
            0x3 => self.move_(bus, op, Size::Word),
            0x4 => self.line4(bus, op),
            0x5 => self.line5(bus, op),
            0x6 => self.branch(bus, op),
            0x7 => self.moveq(op),
            0x8 => self.line8(bus, op),
            0x9 => self.add_sub(bus, op, true),
            0xA => {
                if self.line_a_exits {
                    Err(Fault::Exit(Exit::ALine(op)))
                } else {
                    Err(Fault::Exception {
                        vector: 10,
                        pc: self.instruction_pc,
                    })
                }
            }
            0xB => self.line_b(bus, op),
            0xC => self.line_c(bus, op),
            0xD => self.add_sub(bus, op, false),
            0xE => self.shift(bus, op),
            _ => {
                if self.line_f_exits {
                    Err(Fault::Exit(Exit::FLine(op)))
                } else {
                    Err(Fault::Exception {
                        vector: 11,
                        pc: self.instruction_pc,
                    })
                }
            }
        }
    }

    fn supervisor(&self) -> bool {
        self.registers.sr & Registers::SUPERVISOR != 0
    }

    /// The privilege violation, the PC pushed the instruction's.
    fn privileged(&self) -> Run<()> {
        if self.supervisor() {
            Ok(())
        } else {
            Err(Fault::Exception {
                vector: 8,
                pc: self.instruction_pc,
            })
        }
    }

    fn mode_reg(op: u16) -> (u16, u16) {
        (bits(op, 3, 3), bits(op, 0, 3))
    }

    // Line 0: bit operations, MOVEP, and the immediate operations.

    fn line0(&mut self, bus: &mut impl Bus, op: u16) -> Run<()> {
        match op {
            0x003C | 0x023C | 0x0A3C => return self.immediate_ccr(bus, op),
            0x007C | 0x027C | 0x0A7C => return self.immediate_sr(bus, op),
            _ => {}
        }
        if op & 0xF138 == 0x0108 {
            return self.movep(bus, op);
        }
        if op & 0x0100 != 0 {
            let bit = self.registers.d[usize::from(bits(op, 9, 3))];
            return self.bit_op(bus, op, bit);
        }
        if op & 0x0F00 == 0x0800 {
            let bit = u32::from(self.fetch(bus)?);
            return self.bit_op(bus, op, bit);
        }
        let Some(size) = Size::from_bits(bits(op, 6, 2)) else {
            return Err(self.illegal());
        };
        let kind = bits(op, 9, 3);
        if !matches!(kind, 0 | 1 | 2 | 3 | 5 | 6) {
            return Err(self.illegal());
        }
        let imm = match size {
            Size::Byte => u32::from(self.fetch(bus)? & 0xFF),
            Size::Word => u32::from(self.fetch(bus)?),
            Size::Long => self.fetch_long(bus)?,
        };
        self.refill(if size == Size::Long { 2 } else { 1 });
        let (mode, reg) = Self::mode_reg(op);
        let loc = self.ea(bus, mode, reg, size, Allow::DataAlterable)?;
        let dst = self.read(bus, loc, size)?;
        // [documented: MC68000 User's Manual, 8.4, table 8-5]
        let long = size == Size::Long;
        self.tick(match (kind, mode == 0, long) {
            (6, true, true) => 14,
            (6, _, false) | (_, true, false) => 8,
            (_, true, true) => 16,
            (6, false, true) | (_, false, false) => 12,
            (_, false, true) => 20,
        });
        let result = match kind {
            0 => {
                let r = dst | imm;
                self.logic_flags(size, r);
                r
            }
            1 => {
                let r = dst & imm;
                self.logic_flags(size, r);
                r
            }
            2 => self.sub(size, imm, dst, false),
            3 => self.add(size, imm, dst, false),
            5 => {
                let r = dst ^ imm;
                self.logic_flags(size, r);
                r
            }
            _ => {
                self.compare(size, imm, dst);
                return Ok(());
            }
        };
        self.write(bus, loc, size, result)
    }

    fn immediate_ccr(&mut self, bus: &mut impl Bus, op: u16) -> Run<()> {
        // [documented: MC68000 User's Manual, 8.8, table 8-12]
        self.tick(20);
        let imm = self.fetch(bus)? & 0x1F;
        let ccr = self.registers.sr & 0x1F;
        let value = match op {
            0x003C => ccr | imm,
            0x023C => ccr & imm,
            _ => ccr ^ imm,
        };
        self.registers.sr = (self.registers.sr & !0x1F) | value;
        Ok(())
    }

    fn immediate_sr(&mut self, bus: &mut impl Bus, op: u16) -> Run<()> {
        self.privileged()?;
        self.tick(20);
        let imm = self.fetch(bus)?;
        let sr = self.registers.sr;
        let value = match op {
            0x007C => sr | imm,
            0x027C => sr & imm,
            _ => sr ^ imm,
        };
        self.set_sr(value);
        Ok(())
    }

    /// BTST, BCHG, BCLR, BSET: a long on a data register, a byte in memory.
    fn bit_op(&mut self, bus: &mut impl Bus, op: u16, bit: u32) -> Run<()> {
        let kind = bits(op, 6, 2);
        let (mode, reg) = Self::mode_reg(op);
        let dynamic = op & 0x0100 != 0;
        let allow = match (kind, dynamic) {
            (0, true) => Allow::Data,
            (0, false) => {
                if mode == 7 && reg == 4 {
                    return Err(self.illegal());
                }
                Allow::Data
            }
            _ => Allow::DataAlterable,
        };
        let size = if mode == 0 { Size::Long } else { Size::Byte };
        let loc = self.ea(bus, mode, reg, size, allow)?;
        let value = self.read(bus, loc, size)?;
        let bit = bit % if mode == 0 { 32 } else { 8 };
        let mask = 1u32 << bit;
        // A register's time by the bit, the manual's the most: 2 more from
        // bit 16 up [documented: MC68000 User's Manual, 8.6, table 8-8].
        // BTST of an immediate takes a register's time and the immediate's,
        // as the vectors count it.
        self.tick(
            match (kind, mode == 0) {
                (0, true) => 6,
                (0, false) if mode == 7 && reg == 4 => 6,
                (0, false) => 4,
                (2, true) => 8 + if bit >= 16 { 2 } else { 0 },
                (_, true) => 6 + if bit >= 16 { 2 } else { 0 },
                (_, false) => 8,
            } + if dynamic { 0 } else { 4 },
        );
        self.set_flag(Z, value & mask == 0);
        let result = match kind {
            0 => return Ok(()),
            1 => value ^ mask,
            2 => value & !mask,
            _ => value | mask,
        };
        self.write(bus, loc, size, result)
    }

    fn movep(&mut self, bus: &mut impl Bus, op: u16) -> Run<()> {
        let dn = usize::from(bits(op, 9, 3));
        let an = usize::from(bits(op, 0, 3));
        let d = i32::from(self.fetch(bus)? as i16) as u32;
        let address = self.registers.an(an).wrapping_add(d);
        let count = if op & 0x0040 != 0 { 4 } else { 2 };
        // [documented: MC68000 User's Manual, 8.8, table 8-12]
        self.tick(8 + 4 * count);
        if op & 0x0080 != 0 {
            let value = self.registers.d[dn];
            for i in 0..count {
                let byte = (value >> (8 * (count - 1 - i))) as u8;
                self.write_byte(bus, address.wrapping_add(2 * i), byte)?;
            }
        } else {
            let mut value = 0u32;
            for i in 0..count {
                value = value << 8 | u32::from(self.read_byte(bus, address.wrapping_add(2 * i))?);
            }
            let size = if count == 4 { Size::Long } else { Size::Word };
            self.write(bus, Loc::D(dn), size, value)?;
        }
        Ok(())
    }

    // Lines 1 to 3: MOVE and MOVEA.

    fn move_(&mut self, bus: &mut impl Bus, op: u16, size: Size) -> Run<()> {
        let (smode, sreg) = Self::mode_reg(op);
        let (dmode, dreg) = (bits(op, 6, 3), bits(op, 9, 3));
        if dmode == 1 {
            if size == Size::Byte {
                return Err(self.illegal());
            }
            let src = self.ea(bus, smode, sreg, size, Allow::All)?;
            let value = self.read(bus, src, size)?;
            self.tick(4);
            self.registers.set_an(usize::from(dreg), size.extend(value));
            return Ok(());
        }
        if size == Size::Byte && smode == 1 {
            return Err(self.illegal());
        }
        if !Allow::DataAlterable.admits(dmode, dreg) {
            return Err(self.illegal());
        }
        let src = self.ea(bus, smode, sreg, size, Allow::All)?;
        let value = self.read(bus, src, size)?;
        // The source's time, 4, and the destination's (`ea_written`'s
        // replaced) [documented: MC68000 User's Manual, 8.2].
        let clock = self.clock + 4 + timing::move_destination(dmode, dreg, size);
        // The next opcode is prefetched before the write: twice over for a
        // register moved to an absolute long address, as the vectors show.
        // An absolute destination's own words are refilled after the write.
        self.refill_next(if smode <= 1 && dmode == 7 && dreg == 1 {
            2
        } else {
            1
        });
        if dmode == 4 && size == Size::Long {
            // A long goes to -(An) low word first, An moved once it is
            // written.
            self.clocks(clock);
            // The next opcode's prefetch is before the write.
            self.elapsed += 4;
            self.move_flags_before_write(size, (smode, sreg), (dmode, dreg), value);
            let n = usize::from(dreg);
            let address = self.registers.an(n).wrapping_sub(4);
            self.write_word(bus, address.wrapping_add(2), value as u16)?;
            self.write_word(bus, address, (value >> 16) as u16)?;
            self.registers.set_an(n, address);
            self.logic_flags(size, value);
            return Ok(());
        }
        let refills = self.refills;
        let elapsed = self.elapsed;
        let dst = self.ea_written(bus, dmode, dreg, size)?;
        self.clocks(clock);
        if dmode == 4 {
            // The next opcode's prefetch is before the write, in place of
            // the decrement's time.
            self.elapsed = elapsed + 4;
        } else if dmode == 7 && dreg == 1 && smode >= 2 && (smode, sreg) != (7, 4) {
            // From memory, an absolute long's second word is fetched after
            // the write.
            self.elapsed -= 4;
        }
        if dmode == 7 {
            self.refills = refills;
        }
        if dmode == 4 {
            // The next opcode is in IR by the time -(An) is written: an
            // address error reports it.
            self.ir_next(bus)?;
        }
        self.move_flags_before_write(size, (smode, sreg), (dmode, dreg), value);
        self.write(bus, dst, size, value)?;
        self.logic_flags(size, value);
        Ok(())
    }

    /// MOVE's flags as they stand when its write is made, which an address
    /// error there pushes (the whole flags are set once the write is made).
    /// Read off the vectors' frames, by the microcode's path to the write.
    /// A byte's or word's are set already. A long's:
    ///
    /// | source                | to (An), (An)+         | to (d16,An), (d8,An,Xn) | to -(An), absolute      |
    /// | --------------------- | ---------------------- | ----------------------- | ----------------------- |
    /// | register, immediate   | untouched              | N Z high word, V C kept | N Z high word, V C clear|
    /// | memory                | N Z low word, V C clear| N Z high word, V C clear| N Z high word, V C clear|
    ///
    /// -- but from (An) or (An)+ to an absolute long address, as to (An).
    fn move_flags_before_write(
        &mut self,
        size: Size,
        (smode, sreg): (u16, u16),
        (dmode, dreg): (u16, u16),
        value: u32,
    ) {
        if size != Size::Long {
            self.logic_flags(size, value);
            return;
        }
        let high = value >> 16;
        let register = smode <= 1 || (smode == 7 && sreg == 4);
        match (register, dmode) {
            (true, 2 | 3) => {}
            (true, 5 | 6) => {
                self.set_flag(N, high & 0x8000 != 0);
                self.set_flag(Z, high == 0);
            }
            (false, 2 | 3) => self.logic_flags(Size::Word, value & 0xFFFF),
            (false, 7) if dreg == 1 && matches!(smode, 2 | 3) => {
                self.logic_flags(Size::Word, value & 0xFFFF);
            }
            _ => self.logic_flags(Size::Word, high),
        }
    }

    // Line 4: everything else.

    #[allow(clippy::too_many_lines)]
    fn line4(&mut self, bus: &mut impl Bus, op: u16) -> Run<()> {
        let (mode, reg) = Self::mode_reg(op);
        // The times here are the manual's [documented: MC68000 User's
        // Manual, 8.5 to 8.8, tables 8-6, 8-10 and 8-12].
        match op {
            0x4AFC => return Err(self.illegal()),
            0x4E70 => {
                self.privileged()?;
                self.tick(132);
                return Ok(());
            }
            0x4E71 => {
                self.tick(4);
                return Ok(());
            }
            0x4E72 => {
                self.privileged()?;
                self.tick(4);
                let sr = self.fetch(bus)?;
                self.set_sr(sr);
                self.stopped = true;
                return Ok(());
            }
            0x4E73 => {
                self.privileged()?;
                self.tick(20);
                let sr = self.pop_word(bus)?;
                let pc = self.pop_long(bus)?;
                self.set_sr(sr);
                self.registers.pc = pc;
                return Ok(());
            }
            0x4E75 => {
                self.tick(16);
                self.registers.pc = self.pop_long(bus)?;
                return Ok(());
            }
            0x4E76 => {
                if self.flag(V) {
                    return Err(Fault::Exception {
                        vector: 7,
                        pc: self.registers.pc,
                    });
                }
                self.tick(4);
                return Ok(());
            }
            0x4E77 => {
                self.tick(20);
                let ccr = self.pop_word(bus)?;
                let pc = self.pop_long(bus)?;
                self.registers.sr = (self.registers.sr & !0x1F) | (ccr & 0x1F);
                self.registers.pc = pc;
                return Ok(());
            }
            _ => {}
        }
        match op & 0xFFF0 {
            0x4E40 => {
                return Err(Fault::Exception {
                    vector: 32 + (op & 15) as u8,
                    pc: self.registers.pc,
                });
            }
            0x4E50 => {
                let n = usize::from(reg);
                self.tick(if op & 8 == 0 { 16 } else { 12 });
                if op & 8 == 0 {
                    let d = i32::from(self.fetch(bus)? as i16) as u32;
                    let value = self.registers.an(n);
                    self.push_long(bus, value)?;
                    let sp = self.registers.sp();
                    self.registers.set_an(n, sp);
                    self.registers.set_sp(sp.wrapping_add(d));
                } else {
                    // Read before SP moves: an odd An faults with SP as it was.
                    let address = self.registers.an(n);
                    self.refill_next(1);
                    let value = self.read_long(bus, address)?;
                    self.registers.set_sp(address.wrapping_add(4));
                    self.registers.set_an(n, value);
                }
                return Ok(());
            }
            0x4E60 => {
                self.privileged()?;
                self.tick(4);
                let n = usize::from(reg);
                if op & 8 == 0 {
                    self.registers.usp = self.registers.an(n);
                } else {
                    let usp = self.registers.usp;
                    self.registers.set_an(n, usp);
                }
                return Ok(());
            }
            _ => {}
        }
        match op & 0xFFC0 {
            0x4E80 | 0x4EC0 => {
                let Loc::Mem(target) = self.ea(bus, mode, reg, Size::Long, Allow::Control)? else {
                    unreachable!()
                };
                self.clocks(if op & 0x0040 == 0 {
                    timing::control(mode, reg, [16, 18, 22, 18, 20])
                } else {
                    timing::control(mode, reg, [8, 10, 14, 10, 12])
                });
                if op & 0x0040 == 0 {
                    // JSR to an odd target faults before the return address
                    // is pushed, its extension words counted in the PC pushed.
                    if target & 1 != 0 {
                        // Its time to the fault is JMP's.
                        self.clocks(timing::control(mode, reg, [8, 10, 14, 10, 12]));
                        self.accessed();
                        self.jump_fault_pc =
                            Some(self.instruction_pc.wrapping_add(2 + 2 * self.refills));
                        return Err(Fault::Address {
                            address: target,
                            write: false,
                            instruction: true,
                        });
                    }
                    let pc = self.registers.pc;
                    self.push_long(bus, pc)?;
                }
                self.registers.pc = target;
                return Ok(());
            }
            0x40C0 => {
                let loc = self.ea(bus, mode, reg, Size::Word, Allow::DataAlterable)?;
                self.read(bus, loc, Size::Word)?;
                self.tick(if mode == 0 { 6 } else { 8 });
                let sr = u32::from(self.registers.sr);
                return self.write(bus, loc, Size::Word, sr);
            }
            0x44C0 => {
                let loc = self.ea(bus, mode, reg, Size::Word, Allow::Data)?;
                let value = self.read(bus, loc, Size::Word)? as u16;
                self.tick(12);
                self.registers.sr = (self.registers.sr & !0x1F) | (value & 0x1F);
                return Ok(());
            }
            0x46C0 => {
                self.privileged()?;
                let loc = self.ea(bus, mode, reg, Size::Word, Allow::Data)?;
                let value = self.read(bus, loc, Size::Word)? as u16;
                self.tick(12);
                self.set_sr(value);
                return Ok(());
            }
            0x4800 => return self.nbcd(bus, mode, reg),
            0x4840 => {
                if mode == 0 {
                    self.tick(4);
                    let d = &mut self.registers.d[usize::from(reg)];
                    *d = d.rotate_left(16);
                    let value = *d;
                    self.logic_flags(Size::Long, value);
                    return Ok(());
                }
                let Loc::Mem(address) = self.ea(bus, mode, reg, Size::Long, Allow::Control)? else {
                    unreachable!()
                };
                self.clocks(timing::control(mode, reg, [12, 16, 20, 16, 20]));
                return self.push_long(bus, address);
            }
            0x4880 | 0x48C0 if mode == 0 => {
                let n = usize::from(reg);
                let (from, to) = if op & 0x0040 == 0 {
                    (Size::Byte, Size::Word)
                } else {
                    (Size::Word, Size::Long)
                };
                let value = from.extend(self.registers.d[n]);
                self.tick(4);
                self.write(bus, Loc::D(n), to, value)?;
                self.logic_flags(to, value);
                return Ok(());
            }
            0x4880 | 0x48C0 | 0x4C80 | 0x4CC0 => return self.movem(bus, op),
            0x4AC0 => {
                let loc = self.ea(bus, mode, reg, Size::Byte, Allow::DataAlterable)?;
                let value = self.read(bus, loc, Size::Byte)?;
                self.tick(if mode == 0 { 4 } else { 10 });
                self.logic_flags(Size::Byte, value);
                return self.write(bus, loc, Size::Byte, value | 0x80);
            }
            _ => {}
        }
        if op & 0xF1C0 == 0x41C0 {
            let Loc::Mem(address) = self.ea(bus, mode, reg, Size::Long, Allow::Control)? else {
                unreachable!()
            };
            self.clocks(timing::control(mode, reg, [4, 8, 12, 8, 12]));
            self.registers.set_an(usize::from(bits(op, 9, 3)), address);
            return Ok(());
        }
        if op & 0xF1C0 == 0x4180 {
            return self.chk(bus, op);
        }
        let Some(size) = Size::from_bits(bits(op, 6, 2)) else {
            return Err(self.illegal());
        };
        // NEGX, CLR, NEG, NOT: a register's long 2 more, memory's 4 more and
        // a long's 4 more again.
        let single = match (mode == 0, size == Size::Long) {
            (true, false) => 4,
            (true, true) => 6,
            (false, false) => 8,
            (false, true) => 12,
        };
        match op & 0xFF00 {
            0x4000 => {
                let loc = self.ea(bus, mode, reg, size, Allow::DataAlterable)?;
                let value = self.read(bus, loc, size)?;
                self.tick(single);
                let z = self.flag(Z);
                let x = self.flag(X);
                let r = self.sub(size, value, 0, x);
                self.set_flag(Z, z && r == 0);
                self.write(bus, loc, size, r)
            }
            0x4200 => {
                let loc = self.ea(bus, mode, reg, size, Allow::DataAlterable)?;
                self.read(bus, loc, size)?;
                self.tick(single);
                self.set_flags(N | Z | V | C, Z);
                self.write(bus, loc, size, 0)
            }
            0x4400 => {
                let loc = self.ea(bus, mode, reg, size, Allow::DataAlterable)?;
                let value = self.read(bus, loc, size)?;
                self.tick(single);
                let r = self.sub(size, value, 0, false);
                self.write(bus, loc, size, r)
            }
            0x4600 => {
                let loc = self.ea(bus, mode, reg, size, Allow::DataAlterable)?;
                let value = !self.read(bus, loc, size)?;
                self.tick(single);
                self.logic_flags(size, value);
                self.write(bus, loc, size, value)
            }
            0x4A00 => {
                let loc = self.ea(bus, mode, reg, size, Allow::DataAlterable)?;
                let value = self.read(bus, loc, size)?;
                self.tick(4);
                self.logic_flags(size, value);
                Ok(())
            }
            _ => Err(self.illegal()),
        }
    }

    fn chk(&mut self, bus: &mut impl Bus, op: u16) -> Run<()> {
        let (mode, reg) = Self::mode_reg(op);
        let loc = self.ea(bus, mode, reg, Size::Word, Allow::Data)?;
        let bound = self.read(bus, loc, Size::Word)? as u16 as i16;
        let value = self.registers.d[usize::from(bits(op, 9, 3))] as u16 as i16;
        // N is the value's sign, trapped or not (a negative value always
        // traps); V and C are cleared, Z set by a value of nought.
        self.set_flag(N, value < 0);
        self.set_flag(Z, value == 0);
        self.set_flag(V, false);
        self.set_flag(C, false);
        if value < 0 || value > bound {
            // The trap's time is 40 where the value is negative but not
            // past the bound -- unless the bound less the value comes out
            // negative, overflowing -- and otherwise 38: read off the
            // vectors (the manual gives 40).
            if value <= bound && bound.wrapping_sub(value) >= 0 {
                self.tick(2);
            }
            return Err(Fault::Exception {
                vector: 6,
                pc: self.registers.pc,
            });
        }
        self.tick(10);
        Ok(())
    }

    #[allow(clippy::too_many_lines)]
    fn movem(&mut self, bus: &mut impl Bus, op: u16) -> Run<()> {
        let size = if op & 0x0040 != 0 {
            Size::Long
        } else {
            Size::Word
        };
        let to_registers = op & 0x0400 != 0;
        let mask = self.fetch(bus)?;
        self.refill(1);
        let (mode, reg) = Self::mode_reg(op);
        let n = usize::from(reg);
        let clocks = timing::movem(mode, reg, size, to_registers, mask);
        if !to_registers && mode == 4 {
            self.refill_next(1);
            self.clocks(clocks);
            // -(An): the mask's bit 0 is A7, its bit 15 D0; written from A7 down.
            let mut address = self.registers.an(n);
            let original = address;
            for i in 0..16 {
                if mask & (1 << i) == 0 {
                    continue;
                }
                let r = 15 - i;
                let value = if r >= 8 {
                    if r - 8 == n {
                        original
                    } else {
                        self.registers.an(r - 8)
                    }
                } else {
                    self.registers.d[r]
                };
                address = address.wrapping_sub(size.bytes());
                if size == Size::Word {
                    self.write_word(bus, address, value as u16)?;
                } else {
                    // Low word first, as to every -(An).
                    self.write_word(bus, address.wrapping_add(2), value as u16)?;
                    self.write_word(bus, address, (value >> 16) as u16)?;
                }
            }
            self.registers.set_an(n, address);
            return Ok(());
        }
        let allow = if to_registers {
            if mode == 4 {
                return Err(self.illegal());
            }
            if mode == 3 {
                Allow::Memory
            } else {
                Allow::Control
            }
        } else {
            Allow::Control
        };
        // (An)+ is resolved by hand: the address moves by every register.
        let mut address = if mode == 3 {
            if !allow.admits(mode, reg) {
                return Err(self.illegal());
            }
            self.registers.an(n)
        } else {
            match self.ea(bus, mode, reg, size, allow)? {
                Loc::Mem(a) => a,
                _ => return Err(self.illegal()),
            }
        };
        // The extension words are refilled, and the next opcode prefetched,
        // before the first transfer.
        self.clocks(clocks);
        let program = self.program_space;
        self.accessed();
        self.program_space = program;
        self.refill_next(1);
        for r in 0..16 {
            if mask & (1 << r) == 0 {
                continue;
            }
            if to_registers {
                let value = match size {
                    Size::Word => {
                        i32::from(u32::from(self.read_word(bus, address)?) as u16 as i16) as u32
                    }
                    _ => self.read_long(bus, address)?,
                };
                if r < 8 {
                    self.registers.d[r] = value;
                } else {
                    self.registers.set_an(r - 8, value);
                }
            } else {
                let value = if r < 8 {
                    self.registers.d[r]
                } else {
                    self.registers.an(r - 8)
                };
                match size {
                    Size::Word => self.write_word(bus, address, value as u16)?,
                    _ => self.write_long(bus, address, value)?,
                }
            }
            address = address.wrapping_add(size.bytes());
        }
        if mode == 3 {
            self.registers.set_an(n, address);
        }
        Ok(())
    }

    // Line 5: ADDQ, SUBQ, Scc, DBcc.

    fn line5(&mut self, bus: &mut impl Bus, op: u16) -> Run<()> {
        let (mode, reg) = Self::mode_reg(op);
        let Some(size) = Size::from_bits(bits(op, 6, 2)) else {
            let cc = bits(op, 8, 4);
            if mode == 1 {
                // 12 where the condition holds, 10 where it branches, 14
                // where the count runs out [documented: MC68000 User's
                // Manual, 8.6, table 8-9].
                self.tick(12);
                let d = i32::from(self.fetch(bus)? as i16) as u32;
                if !self.condition(cc) {
                    let n = usize::from(reg);
                    let count = (self.registers.d[n] as u16).wrapping_sub(1);
                    let target = self.instruction_pc.wrapping_add(2).wrapping_add(d);
                    if count != 0xFFFF && target & 1 != 0 {
                        // An odd target faults before the count is written.
                        self.clocks(10);
                        self.jump_fault_pc = Some(self.instruction_pc.wrapping_add(4));
                        return Err(Fault::Address {
                            address: target,
                            write: false,
                            instruction: true,
                        });
                    }
                    self.registers.d[n] = (self.registers.d[n] & 0xFFFF_0000) | u32::from(count);
                    if count == 0xFFFF {
                        self.clocks(14);
                    } else {
                        self.clocks(10);
                        self.registers.pc = target;
                    }
                }
                return Ok(());
            }
            let loc = self.ea(bus, mode, reg, Size::Byte, Allow::DataAlterable)?;
            self.read(bus, loc, Size::Byte)?;
            let value = if self.condition(cc) { 0xFF } else { 0 };
            // A register's 2 more where the condition holds [documented:
            // MC68000 User's Manual, 8.5, table 8-6].
            self.tick(match (mode, value) {
                (0, 0) => 4,
                (0, _) => 6,
                _ => 8,
            });
            return self.write(bus, loc, Size::Byte, value);
        };
        let data = match bits(op, 9, 3) {
            0 => 8,
            q => u32::from(q),
        };
        let subtract = op & 0x0100 != 0;
        if mode == 1 {
            if size == Size::Byte {
                return Err(self.illegal());
            }
            let n = usize::from(reg);
            // [documented: MC68000 User's Manual, 8.4, table 8-5]
            self.tick(8);
            let value = self.registers.an(n);
            let r = if subtract {
                value.wrapping_sub(data)
            } else {
                value.wrapping_add(data)
            };
            self.registers.set_an(n, r);
            return Ok(());
        }
        let loc = self.ea(bus, mode, reg, size, Allow::DataAlterable)?;
        let value = self.read(bus, loc, size)?;
        self.tick(match (mode == 0, size == Size::Long) {
            (true, false) => 4,
            (true, true) | (false, false) => 8,
            (false, true) => 12,
        });
        let r = if subtract {
            self.sub(size, data, value, false)
        } else {
            self.add(size, data, value, false)
        };
        self.write(bus, loc, size, r)
    }

    // Line 6: Bcc, BRA, BSR.

    fn branch(&mut self, bus: &mut impl Bus, op: u16) -> Run<()> {
        let base = self.instruction_pc.wrapping_add(2);
        // 10 taken, BSR 18; not taken 8 short, 12 with a word displacement
        // [documented: MC68000 User's Manual, 8.6, table 8-9].
        let short = op as u8 != 0;
        let d = match op as u8 {
            0 => i32::from(self.fetch(bus)? as i16) as u32,
            d => i32::from(d as i8) as u32,
        };
        let cc = bits(op, 8, 4);
        let target = base.wrapping_add(d);
        if cc == 1 {
            self.tick(18);
            let pc = self.registers.pc;
            self.push_long(bus, pc)?;
            self.jump_fault_pc = Some(target);
        } else if !self.condition(cc) {
            self.tick(if short { 8 } else { 12 });
            return Ok(());
        } else {
            self.tick(10);
        }
        self.registers.pc = target;
        Ok(())
    }

    fn moveq(&mut self, op: u16) -> Run<()> {
        if op & 0x0100 != 0 {
            return Err(self.illegal());
        }
        let value = i32::from(op as u8 as i8) as u32;
        self.tick(4);
        self.registers.d[usize::from(bits(op, 9, 3))] = value;
        self.logic_flags(Size::Long, value);
        Ok(())
    }

    // Line 8: OR, DIVU, DIVS, SBCD.

    fn line8(&mut self, bus: &mut impl Bus, op: u16) -> Run<()> {
        match op & 0xF1C0 {
            0x80C0 => return self.divide(bus, op, false),
            0x81C0 => return self.divide(bus, op, true),
            _ => {}
        }
        if op & 0xF1F0 == 0x8100 {
            return self.bcd(bus, op, true);
        }
        self.logical(bus, op, |a, b| a | b)
    }

    /// OR and AND: `<ea> op Dn -> Dn`, or `Dn op <ea> -> <ea>`.
    fn logical(&mut self, bus: &mut impl Bus, op: u16, f: fn(u32, u32) -> u32) -> Run<()> {
        let Some(size) = Size::from_bits(bits(op, 6, 2)) else {
            return Err(self.illegal());
        };
        let (mode, reg) = Self::mode_reg(op);
        let dn = usize::from(bits(op, 9, 3));
        // [documented: MC68000 User's Manual, 8.3, table 8-4]
        if op & 0x0100 == 0 {
            let loc = self.ea(bus, mode, reg, size, Allow::Data)?;
            let value = self.read(bus, loc, size)?;
            self.tick(Self::to_register(size, mode, reg));
            let r = f(value, self.registers.d[dn]);
            self.logic_flags(size, r);
            self.write(bus, Loc::D(dn), size, r)
        } else {
            let loc = self.ea(bus, mode, reg, size, Allow::MemoryAlterable)?;
            let value = self.read(bus, loc, size)?;
            self.tick(if size == Size::Long { 12 } else { 8 });
            let r = f(value, self.registers.d[dn]);
            self.logic_flags(size, r);
            self.write(bus, loc, size, r)
        }
    }

    /// The standard operations' time to a data register: 4, a long 6 -- or 8
    /// where the operand is a register or immediate [documented: MC68000
    /// User's Manual, 8.3, table 8-4, note].
    fn to_register(size: Size, mode: u16, reg: u16) -> u32 {
        match size {
            Size::Long if mode <= 1 || (mode == 7 && reg == 4) => 8,
            Size::Long => 6,
            _ => 4,
        }
    }

    fn divide(&mut self, bus: &mut impl Bus, op: u16, signed: bool) -> Run<()> {
        let (mode, reg) = Self::mode_reg(op);
        let loc = self.ea(bus, mode, reg, Size::Word, Allow::Data)?;
        let divisor = self.read(bus, loc, Size::Word)?;
        let dn = usize::from(bits(op, 9, 3));
        let dividend = self.registers.d[dn];
        if divisor == 0 {
            self.set_flags(N | Z | V | C, 0);
            return Err(Fault::Exception {
                vector: 5,
                pc: self.registers.pc,
            });
        }
        self.tick(if signed {
            timing::divs(dividend as i32, divisor as u16 as i16)
        } else {
            timing::divu(dividend, divisor as u16)
        });
        let (quotient, remainder, overflow) = if signed {
            let (a, b) = (i64::from(dividend as i32), i64::from(divisor as u16 as i16));
            let q = a / b;
            let r = a % b;
            (
                q as u32,
                r as u32,
                q > i64::from(i16::MAX) || q < i64::from(i16::MIN),
            )
        } else {
            let q = dividend / divisor;
            (q, dividend % divisor, q > 0xFFFF)
        };
        if overflow {
            self.set_flags(N | Z | V | C, N | V);
            return Ok(());
        }
        self.registers.d[dn] = (remainder << 16) | (quotient & 0xFFFF);
        self.logic_flags(Size::Word, quotient);
        Ok(())
    }

    /// ABCD and SBCD: Dy,Dx or -(Ay),-(Ax).
    fn bcd(&mut self, bus: &mut impl Bus, op: u16, subtract: bool) -> Run<()> {
        let (rx, ry) = (usize::from(bits(op, 9, 3)), usize::from(bits(op, 0, 3)));
        let (src, dst, loc) = if op & 8 == 0 {
            (
                self.registers.d[ry] & 0xFF,
                self.registers.d[rx] & 0xFF,
                Loc::D(rx),
            )
        } else {
            let a = self.ea(bus, 4, ry as u16, Size::Byte, Allow::All)?;
            let s = self.read(bus, a, Size::Byte)?;
            let b = self.ea(bus, 4, rx as u16, Size::Byte, Allow::All)?;
            let d = self.read(bus, b, Size::Byte)?;
            (s, d, b)
        };
        // [documented: MC68000 User's Manual, 8.8, table 8-11]
        if op & 8 == 0 {
            self.tick(6);
        } else {
            self.clocks(18);
        }
        let x = u32::from(self.flag(X));
        let r = if subtract {
            self.sbcd(src, dst, x)
        } else {
            self.abcd(src, dst, x)
        };
        self.write(bus, loc, Size::Byte, r)
    }

    /// ABCD: the binary sum, then a correction -- 6 where the low digit
    /// carried or passed 9, `$60` where the sum passed `$99` -- which is the
    /// decimal carry. V is the top bit the correction turned on.
    fn abcd(&mut self, src: u32, dst: u32, x: u32) -> u32 {
        let binary = dst + src + x;
        let mut correction = 0;
        if (dst ^ src ^ binary) & 0x10 != 0 || binary & 0xF > 9 {
            correction = 6;
        }
        let carry = binary > 0x99;
        if carry {
            correction |= 0x60;
        }
        let result = binary + correction;
        self.bcd_flags(result, carry, !binary & result & 0x80 != 0)
    }

    /// SBCD: the binary difference, then a correction -- 6 where the low
    /// digit borrowed, `$60` where the byte did -- the decimal borrow the
    /// byte's borrow or the correction's. V is the top bit the correction
    /// turned off.
    fn sbcd(&mut self, src: u32, dst: u32, x: u32) -> u32 {
        let binary = dst.wrapping_sub(src).wrapping_sub(x);
        let mut correction = 0;
        if (dst ^ src ^ binary) & 0x10 != 0 {
            correction = 6;
        }
        let borrow = binary & 0x100 != 0;
        if borrow {
            correction |= 0x60;
        }
        let result = binary.wrapping_sub(correction);
        let carry = borrow || result & 0x100 != 0;
        self.bcd_flags(result, carry, binary & !result & 0x80 != 0)
    }

    /// The BCD flags: X and C the decimal carry, Z cleared by a non-zero
    /// result and otherwise kept, N the result's top bit, V as given.
    fn bcd_flags(&mut self, r: u32, carry: bool, overflow: bool) -> u32 {
        let r8 = r & 0xFF;
        let z = self.flag(Z) && r8 == 0;
        let mut f = 0;
        if carry {
            f |= X | C;
        }
        if z {
            f |= Z;
        }
        if r8 & 0x80 != 0 {
            f |= N;
        }
        if overflow {
            f |= V;
        }
        self.set_flags(X | N | Z | V | C, f);
        r8
    }

    fn nbcd(&mut self, bus: &mut impl Bus, mode: u16, reg: u16) -> Run<()> {
        let loc = self.ea(bus, mode, reg, Size::Byte, Allow::DataAlterable)?;
        let value = self.read(bus, loc, Size::Byte)?;
        self.tick(if mode == 0 { 6 } else { 8 });
        let x = u32::from(self.flag(X));
        let r = self.sbcd(value, 0, x);
        self.write(bus, loc, Size::Byte, r)
    }

    // Lines 9 and D: SUB, SUBA, SUBX, ADD, ADDA, ADDX.

    fn add_sub(&mut self, bus: &mut impl Bus, op: u16, subtract: bool) -> Run<()> {
        let (mode, reg) = Self::mode_reg(op);
        let dn = usize::from(bits(op, 9, 3));
        let opmode = bits(op, 6, 3);
        if opmode == 3 || opmode == 7 {
            let size = if opmode == 3 { Size::Word } else { Size::Long };
            let loc = self.ea(bus, mode, reg, size, Allow::All)?;
            let value = size.extend(self.read(bus, loc, size)?);
            self.tick(if size == Size::Word {
                8
            } else {
                Self::to_register(size, mode, reg)
            });
            let a = self.registers.an(dn);
            let r = if subtract {
                a.wrapping_sub(value)
            } else {
                a.wrapping_add(value)
            };
            self.registers.set_an(dn, r);
            return Ok(());
        }
        let size = Size::from_bits(opmode & 3).unwrap();
        if opmode & 4 != 0 && mode <= 1 {
            // ADDX, SUBX.
            let (src, dst, loc) = if mode == 0 {
                let ry = usize::from(reg);
                (self.registers.d[ry], self.registers.d[dn], Loc::D(dn))
            } else if size == Size::Long {
                // A long is read low word first, and An moved once it is read.
                self.refill_next(1);
                // One decrement's time, before the first read.
                self.elapsed += 2;
                let s = self.predecrement_long(bus, usize::from(reg))?;
                let (d, address) = (self.predecrement_long(bus, dn)?, self.registers.an(dn));
                (s, d, Loc::Mem(address))
            } else {
                let a = self.ea(bus, 4, reg, size, Allow::All)?;
                let s = self.read(bus, a, size)?;
                let b = self.ea(bus, 4, dn as u16, size, Allow::All)?;
                // The second decrement is made in the first read's time.
                self.elapsed -= 2;
                let d = self.read(bus, b, size)?;
                (s, d, b)
            };
            // [documented: MC68000 User's Manual, 8.8, table 8-11]
            match (mode, size) {
                (0, Size::Long) => self.tick(8),
                (0, _) => self.tick(4),
                (_, Size::Long) => self.clocks(30),
                _ => self.clocks(18),
            }
            let z = self.flag(Z);
            let x = self.flag(X);
            let r = if subtract {
                self.sub(size, src, dst, x)
            } else {
                self.add(size, src, dst, x)
            };
            self.set_flag(Z, z && r == 0);
            return self.write(bus, loc, size, r);
        }
        if opmode & 4 == 0 {
            if size == Size::Byte && mode == 1 {
                return Err(self.illegal());
            }
            let loc = self.ea(bus, mode, reg, size, Allow::All)?;
            let value = self.read(bus, loc, size)?;
            self.tick(Self::to_register(size, mode, reg));
            let d = self.registers.d[dn];
            let r = if subtract {
                self.sub(size, value, d, false)
            } else {
                self.add(size, value, d, false)
            };
            self.write(bus, Loc::D(dn), size, r)
        } else {
            let loc = self.ea(bus, mode, reg, size, Allow::MemoryAlterable)?;
            let value = self.read(bus, loc, size)?;
            self.tick(if size == Size::Long { 12 } else { 8 });
            let d = self.registers.d[dn];
            let r = if subtract {
                self.sub(size, d, value, false)
            } else {
                self.add(size, d, value, false)
            };
            self.write(bus, loc, size, r)
        }
    }

    /// A long at -(An), read low word first as ADDX and SUBX read it; An is
    /// moved only once both words are read.
    fn predecrement_long(&mut self, bus: &mut impl Bus, n: usize) -> Run<u32> {
        let address = self.registers.an(n).wrapping_sub(4);
        let low = self.read_word(bus, address.wrapping_add(2))?;
        let high = self.read_word(bus, address)?;
        self.registers.set_an(n, address);
        Ok(u32::from(high) << 16 | u32::from(low))
    }

    // Line B: CMP, CMPA, CMPM, EOR.

    fn line_b(&mut self, bus: &mut impl Bus, op: u16) -> Run<()> {
        let (mode, reg) = Self::mode_reg(op);
        let dn = usize::from(bits(op, 9, 3));
        let opmode = bits(op, 6, 3);
        if opmode == 3 || opmode == 7 {
            let size = if opmode == 3 { Size::Word } else { Size::Long };
            let loc = self.ea(bus, mode, reg, size, Allow::All)?;
            let value = size.extend(self.read(bus, loc, size)?);
            self.tick(6);
            let a = self.registers.an(dn);
            self.compare(Size::Long, value, a);
            return Ok(());
        }
        let size = Size::from_bits(opmode & 3).unwrap();
        if opmode & 4 == 0 {
            if size == Size::Byte && mode == 1 {
                return Err(self.illegal());
            }
            let loc = self.ea(bus, mode, reg, size, Allow::All)?;
            let value = self.read(bus, loc, size)?;
            self.tick(if size == Size::Long { 6 } else { 4 });
            let d = self.registers.d[dn];
            self.compare(size, value, d);
            return Ok(());
        }
        if mode == 1 {
            // CMPM prefetches the next opcode before its first read, and
            // steps its second An only once that operand is read.
            self.refill_next(1);
            let s = if size == Size::Long {
                // The first An steps a word at a time, so an address error on
                // the first word leaves it 2 on.
                let n = usize::from(reg);
                let address = self.registers.an(n);
                self.registers.set_an(n, address.wrapping_add(2));
                let v = self.read_long(bus, address)?;
                self.registers.set_an(n, address.wrapping_add(4));
                v
            } else {
                let a = self.ea(bus, 3, reg, size, Allow::All)?;
                self.read(bus, a, size)?
            };
            let b = self.ea_written(bus, 3, dn as u16, size)?;
            let d = self.read(bus, b, size)?;
            self.clocks(if size == Size::Long { 20 } else { 12 });
            self.compare(size, s, d);
            return Ok(());
        }
        let loc = self.ea(bus, mode, reg, size, Allow::DataAlterable)?;
        let value = self.read(bus, loc, size)?;
        self.tick(match (mode == 0, size == Size::Long) {
            (true, false) => 4,
            (true, true) | (false, false) => 8,
            (false, true) => 12,
        });
        let r = value ^ self.registers.d[dn];
        self.logic_flags(size, r);
        self.write(bus, loc, size, r)
    }

    // Line C: AND, MULU, MULS, ABCD, EXG.

    fn line_c(&mut self, bus: &mut impl Bus, op: u16) -> Run<()> {
        match op & 0xF1C0 {
            0xC0C0 | 0xC1C0 => {
                let (mode, reg) = Self::mode_reg(op);
                let loc = self.ea(bus, mode, reg, Size::Word, Allow::Data)?;
                let value = self.read(bus, loc, Size::Word)?;
                let dn = usize::from(bits(op, 9, 3));
                let d = self.registers.d[dn];
                self.tick(if op & 0x0100 != 0 {
                    timing::muls(value as u16)
                } else {
                    timing::mulu(value as u16)
                });
                let r = if op & 0x0100 != 0 {
                    (i32::from(value as u16 as i16) * i32::from(d as u16 as i16)) as u32
                } else {
                    (value & 0xFFFF) * (d & 0xFFFF)
                };
                self.registers.d[dn] = r;
                self.logic_flags(Size::Long, r);
                return Ok(());
            }
            _ => {}
        }
        if op & 0xF1F0 == 0xC100 {
            return self.bcd(bus, op, false);
        }
        let (rx, ry) = (usize::from(bits(op, 9, 3)), usize::from(bits(op, 0, 3)));
        if matches!(op & 0xF1F8, 0xC140 | 0xC148 | 0xC188) {
            self.tick(6);
        }
        match op & 0xF1F8 {
            0xC140 => {
                self.registers.d.swap(rx, ry);
                return Ok(());
            }
            0xC148 => {
                let (a, b) = (self.registers.an(rx), self.registers.an(ry));
                self.registers.set_an(rx, b);
                self.registers.set_an(ry, a);
                return Ok(());
            }
            0xC188 => {
                let (d, a) = (self.registers.d[rx], self.registers.an(ry));
                self.registers.d[rx] = a;
                self.registers.set_an(ry, d);
                return Ok(());
            }
            _ => {}
        }
        self.logical(bus, op, |a, b| a & b)
    }

    // Line E: shifts and rotates.

    fn shift(&mut self, bus: &mut impl Bus, op: u16) -> Run<()> {
        let left = op & 0x0100 != 0;
        let (size, kind, count, loc) = if let Some(size) = Size::from_bits(bits(op, 6, 2)) {
            let count = if op & 0x0020 != 0 {
                self.registers.d[usize::from(bits(op, 9, 3))] % 64
            } else {
                match bits(op, 9, 3) {
                    0 => 8,
                    c => u32::from(c),
                }
            };
            (
                size,
                bits(op, 3, 2),
                count,
                Loc::D(usize::from(bits(op, 0, 3))),
            )
        } else {
            if op & 0x0800 != 0 {
                return Err(self.illegal());
            }
            let (mode, reg) = Self::mode_reg(op);
            let loc = self.ea(bus, mode, reg, Size::Word, Allow::MemoryAlterable)?;
            (Size::Word, bits(op, 9, 2), 1, loc)
        };
        let value = self.read(bus, loc, size)?;
        // A register's 6, a long's 8, and 2 a bit; memory's 8 for its one
        // [documented: MC68000 User's Manual, 8.5, table 8-7].
        self.tick(match (loc, size) {
            (Loc::D(_), Size::Long) => 8 + 2 * count,
            (Loc::D(_), _) => 6 + 2 * count,
            _ => 8,
        });
        let r = self.shift_value(size, kind, left, count, value);
        self.write(bus, loc, size, r)
    }

    /// One shift or rotate, a bit at a time, setting the flags.
    fn shift_value(&mut self, size: Size, kind: u16, left: bool, count: u32, value: u32) -> u32 {
        let msb = size.msb();
        let mut v = value & size.mask();
        let mut x = self.flag(X);
        let mut c = false;
        let mut overflow = false;
        for _ in 0..count {
            let out = if left { v & msb != 0 } else { v & 1 != 0 };
            v = match (kind, left) {
                (0 | 1, true) => (v << 1) & size.mask(),
                (0, false) => (v >> 1) | (v & msb),
                (1, false) => v >> 1,
                (2, true) => ((v << 1) | u32::from(x)) & size.mask(),
                (2, false) => (v >> 1) | if x { msb } else { 0 },
                (_, true) => ((v << 1) | u32::from(out)) & size.mask(),
                (_, false) => (v >> 1) | if out { msb } else { 0 },
            };
            if kind == 0 && left && (v & msb != 0) != out {
                overflow = true;
            }
            c = out;
            if kind != 3 {
                x = out;
            }
        }
        let mut f = 0;
        if v & msb != 0 {
            f |= N;
        }
        if v == 0 {
            f |= Z;
        }
        if overflow {
            f |= V;
        }
        match kind {
            // ASx, LSx: with no count, C clear and X kept.
            0 | 1 => {
                if count > 0 && c {
                    f |= C;
                }
                let keep = if count == 0 {
                    self.registers.sr & X
                } else if c {
                    X
                } else {
                    0
                };
                f |= keep;
            }
            // ROXx: C is X, whatever the count.
            2 => {
                if x {
                    f |= C | X;
                }
            }
            // ROx: X kept.
            _ => {
                if count > 0 && c {
                    f |= C;
                }
                f |= self.registers.sr & X;
            }
        }
        self.set_flags(X | N | Z | V | C, f);
        v
    }
}
