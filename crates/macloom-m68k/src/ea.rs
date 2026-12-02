//! Operand sizes and effective addresses: the six-bit mode and register
//! fields, resolved to a register, a memory address or an immediate.

use crate::{Bus, Cpu, Fault, Run, timing};

/// An operand's size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Byte,
    Word,
    Long,
}

impl Size {
    pub fn bytes(self) -> u32 {
        match self {
            Size::Byte => 1,
            Size::Word => 2,
            Size::Long => 4,
        }
    }

    pub fn mask(self) -> u32 {
        match self {
            Size::Byte => 0xFF,
            Size::Word => 0xFFFF,
            Size::Long => 0xFFFF_FFFF,
        }
    }

    pub fn msb(self) -> u32 {
        match self {
            Size::Byte => 0x80,
            Size::Word => 0x8000,
            Size::Long => 0x8000_0000,
        }
    }

    /// A value of this size, sign-extended to 32 bits.
    pub fn extend(self, value: u32) -> u32 {
        match self {
            Size::Byte => i32::from(value as u8 as i8) as u32,
            Size::Word => i32::from(value as u16 as i16) as u32,
            Size::Long => value,
        }
    }

    /// The common two-bit size field: 0 byte, 1 word, 2 long.
    pub fn from_bits(bits: u16) -> Option<Size> {
        match bits & 3 {
            0 => Some(Size::Byte),
            1 => Some(Size::Word),
            2 => Some(Size::Long),
            _ => None,
        }
    }
}

/// Where an operand is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Loc {
    D(usize),
    A(usize),
    Mem(u32),
    Imm(u32),
}

/// Which addressing modes an instruction allows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Allow {
    /// Every mode.
    All,
    /// Data addressing: all but An.
    Data,
    /// Memory: all but Dn and An.
    Memory,
    /// Data alterable: Dn and the memory modes but PC-relative and immediate.
    DataAlterable,
    /// Memory alterable.
    MemoryAlterable,
    /// Control: (An), (d16,An), (d8,An,Xn), absolute, PC-relative.
    Control,
}

impl Allow {
    /// Whether a mode and register is allowed.
    pub(crate) fn admits(self, mode: u16, reg: u16) -> bool {
        let kind = match mode {
            0 => 0,         // Dn
            1 => 1,         // An
            2 | 5 | 6 => 2, // control, alterable memory
            3 | 4 => 3,     // (An)+, -(An): alterable memory, not control
            7 => match reg {
                0 | 1 => 2,
                2 | 3 => 4, // PC-relative: control, not alterable
                4 => 5,     // immediate
                _ => return false,
            },
            _ => return false,
        };
        match self {
            Allow::All => true,
            Allow::Data => kind != 1,
            Allow::Memory => kind >= 2,
            Allow::DataAlterable => kind == 0 || kind == 2 || kind == 3,
            Allow::MemoryAlterable => kind == 2 || kind == 3,
            Allow::Control => kind == 2 || kind == 4,
        }
    }
}

impl Cpu {
    /// Resolves a mode and register to a location, fetching extension words
    /// and moving An for (An)+ and -(An), and charges its calculation time
    /// (`timing::ea`). An illegal mode is an illegal instruction.
    pub(crate) fn ea(
        &mut self,
        bus: &mut impl Bus,
        mode: u16,
        reg: u16,
        size: Size,
        allow: Allow,
    ) -> Run<Loc> {
        if !allow.admits(mode, reg) {
            return Err(self.illegal());
        }
        self.tick(timing::ea(mode, reg, size));
        if matches!((mode, reg), (4 | 6, _) | (7, 3)) {
            // The decrement's or the index's internal 2, before the access.
            self.elapsed += 2;
        }
        let r = reg as usize;
        // The prefetch refills before and after the access (`Cpu::refill`).
        match (mode, reg) {
            // -(An) prefetches the next opcode before its access -- but not
            // for a long, as the vectors show.
            (4, _) if size != Size::Long => self.refill_next(1),
            (5 | 6, _) => self.refills_after += 1,
            // PC-relative operands are read in program space.
            (7, 2 | 3) => {
                self.refills_after += 1;
                self.program_space = true;
            }
            (7, 0) => self.refill(1),
            (7, 1) => self.refill(2),
            (7, 4) => self.refill(if size == Size::Long { 2 } else { 1 }),
            _ => {}
        }
        Ok(match mode {
            0 => Loc::D(r),
            1 => Loc::A(r),
            2 => Loc::Mem(self.registers.an(r)),
            3 => {
                // A long's step is made once both words are read, so an
                // address error on its first word leaves An as it was; a
                // byte's or a word's is made at once.
                let address = self.registers.an(r);
                let step = if r == 7 && size == Size::Byte {
                    2
                } else {
                    size.bytes()
                };
                if size == Size::Long {
                    self.increment_after = Some((r, step));
                } else {
                    self.registers.set_an(r, address.wrapping_add(step));
                }
                Loc::Mem(address)
            }
            4 => {
                let step = if r == 7 && size == Size::Byte {
                    2
                } else {
                    size.bytes()
                };
                let address = self.registers.an(r).wrapping_sub(step);
                self.registers.set_an(r, address);
                Loc::Mem(address)
            }
            5 => {
                let base = self.registers.an(r);
                let d = i32::from(self.fetch(bus)? as i16) as u32;
                Loc::Mem(base.wrapping_add(d))
            }
            6 => {
                let base = self.registers.an(r);
                Loc::Mem(self.indexed(bus, base)?)
            }
            7 => match reg {
                0 => Loc::Mem(i32::from(self.fetch(bus)? as i16) as u32),
                1 => Loc::Mem(self.fetch_long(bus)?),
                2 => {
                    let base = self.registers.pc;
                    let d = i32::from(self.fetch(bus)? as i16) as u32;
                    Loc::Mem(base.wrapping_add(d))
                }
                3 => {
                    let base = self.registers.pc;
                    Loc::Mem(self.indexed(bus, base)?)
                }
                4 => Loc::Imm(match size {
                    Size::Byte => u32::from(self.fetch(bus)? & 0xFF),
                    Size::Word => u32::from(self.fetch(bus)?),
                    Size::Long => self.fetch_long(bus)?,
                }),
                _ => unreachable!(),
            },
            _ => unreachable!(),
        })
    }

    /// An operand that is written (or, for CMPM's second, read last):
    /// (An)+ steps An only once it has been accessed, so an address error
    /// leaves An as it was.
    pub(crate) fn ea_written(
        &mut self,
        bus: &mut impl Bus,
        mode: u16,
        reg: u16,
        size: Size,
    ) -> Run<Loc> {
        if mode == 3 {
            let r = usize::from(reg);
            let address = self.registers.an(r);
            let step = if r == 7 && size == Size::Byte {
                2
            } else {
                size.bytes()
            };
            self.increment_after = Some((r, step));
            self.tick(timing::ea(mode, reg, size));
            return Ok(Loc::Mem(address));
        }
        self.ea(bus, mode, reg, size, Allow::DataAlterable)
    }

    /// The brief extension word: base + Xn (word or long) + d8.
    fn indexed(&mut self, bus: &mut impl Bus, base: u32) -> Run<u32> {
        let ext = self.fetch(bus)?;
        let n = usize::from((ext >> 12) & 7);
        let index = if ext & 0x8000 != 0 {
            self.registers.an(n)
        } else {
            self.registers.d[n]
        };
        let index = if ext & 0x0800 != 0 {
            index
        } else {
            i32::from(index as u16 as i16) as u32
        };
        let d = i32::from(ext as u8 as i8) as u32;
        Ok(base.wrapping_add(index).wrapping_add(d))
    }

    pub(crate) fn read(&mut self, bus: &mut impl Bus, loc: Loc, size: Size) -> Run<u32> {
        let value = self.read_operand(bus, loc, size)?;
        self.accessed();
        Ok(value)
    }

    fn read_operand(&mut self, bus: &mut impl Bus, loc: Loc, size: Size) -> Run<u32> {
        Ok(match loc {
            Loc::D(n) => self.registers.d[n] & size.mask(),
            Loc::A(n) => self.registers.an(n) & size.mask(),
            Loc::Imm(v) => v & size.mask(),
            Loc::Mem(a) => match size {
                Size::Byte => u32::from(self.read_byte(bus, a)?),
                Size::Word => u32::from(self.read_word(bus, a)?),
                Size::Long => self.read_long(bus, a)?,
            },
        })
    }

    /// Writes an operand. A data register keeps its bits above the size; an
    /// address register takes the value sign-extended to 32 bits.
    pub(crate) fn write(
        &mut self,
        bus: &mut impl Bus,
        loc: Loc,
        size: Size,
        value: u32,
    ) -> Run<()> {
        match loc {
            Loc::D(n) => {
                let d = &mut self.registers.d[n];
                *d = (*d & !size.mask()) | (value & size.mask());
            }
            Loc::A(n) => self.registers.set_an(n, size.extend(value)),
            Loc::Imm(_) => return Err(self.illegal()),
            Loc::Mem(a) => match size {
                Size::Byte => self.write_byte(bus, a, value as u8)?,
                Size::Word => self.write_word(bus, a, value as u16)?,
                Size::Long => self.write_long(bus, a, value)?,
            },
        }
        self.accessed();
        Ok(())
    }

    /// The illegal instruction exception, the PC pushed the instruction's.
    pub(crate) fn illegal(&self) -> Fault {
        Fault::Exception {
            vector: 4,
            pc: self.instruction_pc,
        }
    }
}
