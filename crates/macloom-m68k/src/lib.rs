//! The 68000 core: the instruction set a Macintosh program's own machine code
//! runs on, held to vectors (`tests/conformance.rs`).
//!
//! What this crate decides, and what it leaves to its host, is the same split
//! as WinLoom's x86 core: the core runs instructions until something only the
//! host can answer comes up, and says why it stopped (`Exit`). On a Mac the
//! thing that matters most is the A-line opcode: every Toolbox and Operating
//! System call is one (`$Axxx`), and a 68000 raises the Line 1010 Emulator
//! exception for it. With `Cpu::line_a_exits` set, as the Mac's engine sets
//! it, the core does not take that exception; it stops with `Exit::ALine`,
//! the trap word in hand, and the host's trap dispatcher answers it
//! (`macloom-toolbox`). With it clear, as the vectors want, it takes the
//! exception as the part does.
//!
//! The core decodes every instruction each time it runs it and computes flags
//! as it goes; nothing decoded is cached, so code written as it runs is read
//! afresh. It does not model the prefetch queue or bus cycles one by one,
//! but counts each instruction's clocks by the manual's tables (`timing`,
//! `Cpu::cycles`).

mod alu;
mod ea;
mod exec;
mod timing;

pub use ea::Size;

/// The core's view of memory: big-endian, by address. The core masks every
/// address to the part's address lines (`Cpu::address_mask`) before it asks.
///
/// Any access may answer that only the host can say (`Err(Host)`): a
/// memory-mapped device, or a page the machine makes as it is first touched.
pub trait Bus {
    fn read_byte(&mut self, address: u32) -> Result<u8, Host>;
    fn write_byte(&mut self, address: u32, value: u8) -> Result<(), Host>;

    fn read_word(&mut self, address: u32) -> Result<u16, Host> {
        Ok(u16::from_be_bytes([
            self.read_byte(address)?,
            self.read_byte(address.wrapping_add(1))?,
        ]))
    }

    /// A word of the instruction stream: by default as any read.
    fn fetch_word(&mut self, address: u32) -> Result<u16, Host> {
        self.read_word(address)
    }

    fn write_word(&mut self, address: u32, value: u16) -> Result<(), Host> {
        let [high, low] = value.to_be_bytes();
        self.write_byte(address, high)?;
        self.write_byte(address.wrapping_add(1), low)
    }
}

/// An access only the host can answer, at this address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Host(pub u32);

/// The registers a program sees.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Registers {
    /// D0 to D7.
    pub d: [u32; 8],
    /// A0 to A6; A7 is the stack pointer of the mode the core is in.
    pub a: [u32; 7],
    pub usp: u32,
    pub ssp: u32,
    /// The address of the next instruction word to fetch. All 32 bits are
    /// kept, as the part keeps them; the bus sees `address_mask` of them.
    pub pc: u32,
    /// The status register: the system byte and the condition codes.
    pub sr: u16,
}

impl Registers {
    /// Trace, SR bit 15.
    pub const TRACE: u16 = 0x8000;
    /// Supervisor mode, SR bit 13. Classic Mac OS runs applications in it.
    pub const SUPERVISOR: u16 = 0x2000;
    /// The bits of SR a 68000 has.
    pub const SR_MASK: u16 = 0xA71F;

    /// A7, as the mode in SR picks it.
    pub fn sp(&self) -> u32 {
        if self.sr & Self::SUPERVISOR != 0 {
            self.ssp
        } else {
            self.usp
        }
    }

    pub fn set_sp(&mut self, value: u32) {
        if self.sr & Self::SUPERVISOR != 0 {
            self.ssp = value;
        } else {
            self.usp = value;
        }
    }

    /// An address register, A7 by mode.
    pub fn an(&self, n: usize) -> u32 {
        if n == 7 { self.sp() } else { self.a[n] }
    }

    pub fn set_an(&mut self, n: usize, value: u32) {
        if n == 7 {
            self.set_sp(value);
        } else {
            self.a[n] = value;
        }
    }
}

/// Why the core stopped. An instruction that stops the run for the host is
/// not counted and changes no register: the registers are as they were and
/// PC at its start, so the host can run it whole -- as WinLoom's core leaves
/// an `INT`. (A bus access the host must answer, `Exit::Host`, may come after
/// the instruction has written memory; the registers are still put back.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// The budget of instructions was spent.
    Budget,
    /// An A-line opcode, with `line_a_exits` set: the trap word.
    ALine(u16),
    /// An F-line opcode, with `line_f_exits` set: the word.
    FLine(u16),
    /// `STOP`: the processor waits for an interrupt.
    Stopped,
    /// An exception taken with nowhere sensible to go: a double bus fault,
    /// which halts the part.
    Halted,
    /// An access only the host can answer.
    Host(Host),
}

/// The 68000.
// Its four flags are the part's states and the host's choices, each its own.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug)]
pub struct Cpu {
    pub registers: Registers,
    /// The address lines the part has: 24 on a 68000.
    pub address_mask: u32,
    /// Stop at an A-line opcode (`Exit::ALine`) instead of taking its
    /// exception.
    pub line_a_exits: bool,
    /// Stop at an F-line opcode (`Exit::FLine`) instead of taking its
    /// exception.
    pub line_f_exits: bool,
    /// Stopped by `STOP`, until an interrupt.
    pub stopped: bool,
    /// Instructions run whole by `run`, so far: the host's clock.
    pub instructions: u64,
    /// Clocks the part has spent, so far: every instruction's time as it
    /// runs and every exception's as it is taken (`timing`). An instruction
    /// that stops for the host (`Exit`) is undone and charged nothing -- an
    /// A-line or F-line word with `line_a_exits` or `line_f_exits` set
    /// among them, its time the host's to charge (`EXCEPTION_CYCLES`, as
    /// the part would take it). Nothing is charged while `stopped`.
    pub cycles: u64,
    /// The clocks the last instruction or exception took, as `cycles` was
    /// charged them.
    pub last_cycles: u32,
    /// The last exception taken (address errors' included): its vector and
    /// the instruction it was taken in -- for telling where guest code
    /// went wrong.
    pub last_exception: Option<(u8, u32)>,
    /// The instruction that last sent the PC below `wild_below` from above
    /// it -- on a Mac, into the exception vectors and low memory, where no
    /// code runs: a jump through a nil or wild pointer.
    pub wild_jump: Option<(u32, u32)>,
    /// The address below which a jump is wild; 0, none watched.
    pub wild_below: u32,
    /// A trace exception due before the next instruction: the last ran with
    /// SR's T set.
    pub trace_pending: bool,
    /// The clocks of the instruction under way, so far.
    clock: u32,
    /// The clocks the instruction under way has spent before the access
    /// being made, bus cycle by bus cycle: what an address error charges
    /// for the instruction's part (`timing::ADDRESS_ERROR`).
    elapsed: u32,
    /// The opcode of the instruction under way, as the address error's frame
    /// reports it.
    ir: u16,
    /// Where the instruction under way began.
    instruction_pc: u32,
    /// The prefetch refills the microcode has made in the instruction under
    /// way, so far: what an address error's pushed PC counts (`refill`).
    refills: u32,
    /// Refills owed once the operand being resolved has been accessed (an
    /// extension word in the queue until then).
    refills_after: u32,
    /// Whether the next opcode's word has been prefetched already.
    next_fetched: bool,
    /// (An)+'s step, made once its operand has been accessed: an address
    /// error leaves An as it was.
    increment_after: Option<(usize, u32)>,
    /// The operand being accessed is PC-relative, read in program space.
    program_space: bool,
    /// Where an odd jump target faults, the PC to push in place of the
    /// instruction's start plus 2 (BSR pushes the target).
    jump_fault_pc: Option<u32>,
}

impl Default for Cpu {
    fn default() -> Self {
        Self {
            registers: Registers {
                sr: 0x2700,
                ..Registers::default()
            },
            address_mask: 0x00FF_FFFF,
            line_a_exits: false,
            line_f_exits: false,
            stopped: false,
            instructions: 0,
            cycles: 0,
            last_cycles: 0,
            clock: 0,
            elapsed: 0,
            last_exception: None,
            wild_jump: None,
            wild_below: 0,
            trace_pending: false,
            ir: 0,
            instruction_pc: 0,
            refills: 0,
            refills_after: 0,
            next_fetched: false,
            increment_after: None,
            program_space: false,
            jump_fault_pc: None,
        }
    }
}

/// What stops an instruction partway: an exception the part takes, or the
/// host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// A word or long access at an odd address.
    Address {
        address: u32,
        write: bool,
        instruction: bool,
    },
    /// An exception by vector number, with the PC to push.
    Exception { vector: u8, pc: u32 },
    /// Stop for the host, the instruction undone.
    Exit(Exit),
}

impl From<Host> for Fault {
    fn from(host: Host) -> Self {
        Fault::Exit(Exit::Host(host))
    }
}

pub(crate) type Run<T> = Result<T, Fault>;

impl Cpu {
    /// The clocks a group 2 exception takes, as for an A-line or F-line
    /// word, a TRAP or an illegal instruction [documented: MC68000 User's
    /// Manual, 8.10, table 8-14].
    pub const EXCEPTION_CYCLES: u32 = 34;
    /// The clocks an interrupt's acknowledgement and processing take
    /// [documented: MC68000 User's Manual, 8.10, table 8-14]. The core takes
    /// no interrupts itself; a host that makes them charges this.
    pub const INTERRUPT_CYCLES: u32 = 44;

    /// Runs until `cycles` reaches `limit` -- the instruction that crosses
    /// it completed -- or something stops it.
    pub fn run_to(&mut self, bus: &mut impl Bus, limit: u64) -> Exit {
        while self.cycles < limit {
            if let Err(exit) = self.step(bus) {
                return exit;
            }
            self.instructions += 1;
        }
        Exit::Budget
    }

    /// Runs up to `budget` instructions.
    pub fn run(&mut self, bus: &mut impl Bus, budget: u64) -> Exit {
        for _ in 0..budget {
            if let Err(exit) = self.step(bus) {
                return exit;
            }
            self.instructions += 1;
        }
        Exit::Budget
    }

    /// Runs one instruction -- or, where the last ran with SR's T set, takes
    /// the trace exception it left due, as the part does before its next
    /// instruction.
    pub fn step(&mut self, bus: &mut impl Bus) -> Result<(), Exit> {
        if self.trace_pending {
            self.trace_pending = false;
            let pc = self.registers.pc;
            self.clock = 0;
            self.charge(timing::exception(9));
            return self.take(bus, |cpu, bus| cpu.exception(bus, 9, pc));
        }
        if self.stopped {
            return Err(Exit::Stopped);
        }
        let saved = self.registers.clone();
        let tracing = self.registers.sr & Registers::TRACE != 0;
        self.instruction_pc = self.registers.pc;
        self.refills = 0;
        self.refills_after = 0;
        self.next_fetched = false;
        self.increment_after = None;
        self.program_space = false;
        self.jump_fault_pc = None;
        self.clock = 0;
        let mut result = self.execute(bus);
        if self.registers.pc < self.wild_below
            && self.instruction_pc >= self.wild_below
            && self.wild_jump.is_none()
        {
            self.wild_jump = Some((self.instruction_pc, self.registers.pc));
        }
        // A jump to an odd address faults as the part prefetches from it,
        // within the instruction that jumped.
        if result.is_ok() && self.registers.pc & 1 != 0 {
            result = Err(Fault::Address {
                address: self.registers.pc,
                write: false,
                instruction: true,
            });
        }
        match result {
            Ok(()) => {
                self.charge(0);
                self.trace_pending = tracing;
                Ok(())
            }
            Err(Fault::Exit(exit)) => {
                self.registers = saved;
                if exit == Exit::Stopped {
                    // STOP has loaded SR and moved on; it is not undone.
                    return Err(exit);
                }
                Err(exit)
            }
            Err(Fault::Exception { vector, pc }) => {
                self.charge(timing::exception(vector));
                self.take(bus, |cpu, bus| cpu.exception(bus, vector, pc))
            }
            Err(Fault::Address {
                address,
                write,
                instruction,
            }) => {
                if instruction {
                    // A jump's target: the jump's whole time, the target's
                    // fetch the access that faults.
                    self.charge(timing::ADDRESS_ERROR);
                } else {
                    // An operand: the time to the access, and the access's.
                    self.clock = self.elapsed;
                    self.charge(timing::ADDRESS_ERROR + 8);
                }
                self.take(bus, |cpu, bus| {
                    cpu.address_error(bus, address, write, instruction)
                })
            }
        }
    }

    /// Charges the instruction under way its clocks so far and `more`.
    fn charge(&mut self, more: u32) {
        self.last_cycles = self.clock + more;
        self.cycles += u64::from(self.last_cycles);
    }

    /// Adds clocks to the instruction under way.
    pub(crate) fn tick(&mut self, clocks: u32) {
        self.clock += clocks;
    }

    /// Sets the instruction under way's clocks, where its time is a whole
    /// from the tables rather than a sum of what it has charged.
    pub(crate) fn clocks(&mut self, clocks: u32) {
        self.clock = clocks;
    }

    /// Takes an exception; a fault while taking it halts the part.
    fn take<B: Bus>(
        &mut self,
        bus: &mut B,
        f: impl FnOnce(&mut Self, &mut B) -> Run<()>,
    ) -> Result<(), Exit> {
        match f(self, bus) {
            Ok(()) => Ok(()),
            Err(Fault::Exit(exit)) => Err(exit),
            Err(_) => {
                self.stopped = true;
                Err(Exit::Halted)
            }
        }
    }

    /// The function code of an access: supervisor or user, program or data.
    fn function_code(&self, program: bool) -> u16 {
        let supervisor = self.registers.sr & Registers::SUPERVISOR != 0;
        match (supervisor, program) {
            (false, false) => 1,
            (false, true) => 2,
            (true, false) => 5,
            (true, true) => 6,
        }
    }

    /// Enters supervisor mode for an exception, clearing trace, and answers
    /// the SR as it was.
    fn enter_supervisor(&mut self) -> u16 {
        let sr = self.registers.sr;
        self.set_sr(sr | Registers::SUPERVISOR);
        self.registers.sr &= !Registers::TRACE;
        sr
    }

    /// A group 1 or 2 exception: PC and SR pushed, the vector taken.
    pub(crate) fn exception(&mut self, bus: &mut impl Bus, vector: u8, pc: u32) -> Run<()> {
        self.last_exception = Some((vector, self.instruction_pc));
        let sr = self.enter_supervisor();
        self.push_long(bus, pc)?;
        self.push_word(bus, sr)?;
        self.registers.pc = self.read_long(bus, u32::from(vector) * 4)?;
        Ok(())
    }

    /// The address error: the group 0 frame -- status word, access address,
    /// instruction register, SR, PC -- pushed, vector 3 taken.
    ///
    /// The frame is as MAME's microcoded 68000 writes it, read off the
    /// vectors: the status word's top bits are the opcode's, its I/N bit is
    /// clear, and the PC pushed is where the prefetch queue had got to -- the
    /// instruction's start plus 2, and 2 for each refill the microcode had
    /// made before the access that faulted (`refill`). An odd jump target
    /// faults as the queue is filled from it, the instruction's start plus 2
    /// pushed.
    fn address_error(
        &mut self,
        bus: &mut impl Bus,
        address: u32,
        write: bool,
        instruction: bool,
    ) -> Run<()> {
        self.last_exception = Some((3, self.instruction_pc));
        let fc = self.function_code(instruction || self.program_space);
        let sr = self.enter_supervisor();
        let status = (self.ir & 0xFFE0) | (u16::from(!write) << 4) | fc;
        let pc = if instruction {
            self.jump_fault_pc
                .unwrap_or(self.instruction_pc.wrapping_add(2))
        } else {
            self.instruction_pc.wrapping_add(2 + 2 * self.refills)
        };
        self.push_long(bus, pc)?;
        self.push_word(bus, sr)?;
        self.push_word(bus, self.ir)?;
        self.push_long(bus, address)?;
        self.push_word(bus, status)?;
        self.registers.pc = self.read_long(bus, 3 * 4)?;
        Ok(())
    }

    /// Counts prefetch refills the microcode makes (`address_error`).
    pub(crate) fn refill(&mut self, words: u32) {
        self.refills += words;
    }

    /// The next opcode's prefetch, made before an instruction's last write
    /// where it has not been made already.
    pub(crate) fn refill_next(&mut self, words: u32) {
        if !self.next_fetched {
            self.next_fetched = true;
            self.refills += words;
        }
    }

    /// The next opcode, loaded into IR as the part loads it before some
    /// instructions' last write.
    pub(crate) fn ir_next(&mut self, bus: &mut impl Bus) -> Run<()> {
        let pc = self.registers.pc;
        if pc & 1 == 0 {
            self.ir = bus.read_word(pc & self.address_mask)?;
        }
        Ok(())
    }

    /// The refills an operand owed once accessed.
    pub(crate) fn accessed(&mut self) {
        self.refills += self.refills_after;
        self.refills_after = 0;
        self.program_space = false;
        if let Some((n, step)) = self.increment_after.take() {
            let a = self.registers.an(n);
            self.registers.set_an(n, a.wrapping_add(step));
        }
    }

    /// Sets SR, moving A7 between the two stack pointers as S changes.
    pub(crate) fn set_sr(&mut self, value: u16) {
        self.registers.sr = value & Registers::SR_MASK;
    }

    // Memory, through the address lines, with the 68000's alignment rule.

    fn bus_byte(&mut self, bus: &mut impl Bus, address: u32) -> Run<u8> {
        let value = bus.read_byte(address & self.address_mask)?;
        self.elapsed += 4;
        Ok(value)
    }

    pub(crate) fn read_byte(&mut self, bus: &mut impl Bus, address: u32) -> Run<u8> {
        self.bus_byte(bus, address)
    }

    pub(crate) fn read_word(&mut self, bus: &mut impl Bus, address: u32) -> Run<u16> {
        if address & 1 != 0 {
            return Err(Fault::Address {
                address,
                write: false,
                instruction: false,
            });
        }
        let value = bus.read_word(address & self.address_mask)?;
        self.elapsed += 4;
        Ok(value)
    }

    pub(crate) fn read_long(&mut self, bus: &mut impl Bus, address: u32) -> Run<u32> {
        let high = u32::from(self.read_word(bus, address)?);
        let low = u32::from(self.read_word(bus, address.wrapping_add(2))?);
        Ok(high << 16 | low)
    }

    pub(crate) fn write_byte(&mut self, bus: &mut impl Bus, address: u32, value: u8) -> Run<()> {
        bus.write_byte(address & self.address_mask, value)?;
        self.elapsed += 4;
        Ok(())
    }

    pub(crate) fn write_word(&mut self, bus: &mut impl Bus, address: u32, value: u16) -> Run<()> {
        if address & 1 != 0 {
            return Err(Fault::Address {
                address,
                write: true,
                instruction: false,
            });
        }
        bus.write_word(address & self.address_mask, value)?;
        self.elapsed += 4;
        Ok(())
    }

    pub(crate) fn write_long(&mut self, bus: &mut impl Bus, address: u32, value: u32) -> Run<()> {
        self.write_word(bus, address, (value >> 16) as u16)?;
        self.write_word(bus, address.wrapping_add(2), value as u16)
    }

    /// The next word of the instruction stream.
    pub(crate) fn fetch(&mut self, bus: &mut impl Bus) -> Run<u16> {
        let pc = self.registers.pc;
        if pc & 1 != 0 {
            return Err(Fault::Address {
                address: pc,
                write: false,
                instruction: true,
            });
        }
        let word = bus.fetch_word(pc & self.address_mask)?;
        self.registers.pc = pc.wrapping_add(2);
        self.elapsed += 4;
        Ok(word)
    }

    pub(crate) fn fetch_long(&mut self, bus: &mut impl Bus) -> Run<u32> {
        let high = u32::from(self.fetch(bus)?);
        Ok(high << 16 | u32::from(self.fetch(bus)?))
    }

    pub(crate) fn push_word(&mut self, bus: &mut impl Bus, value: u16) -> Run<()> {
        let sp = self.registers.sp().wrapping_sub(2);
        self.registers.set_sp(sp);
        self.write_word(bus, sp, value)
    }

    pub(crate) fn push_long(&mut self, bus: &mut impl Bus, value: u32) -> Run<()> {
        let sp = self.registers.sp().wrapping_sub(4);
        self.registers.set_sp(sp);
        self.write_word(bus, sp.wrapping_add(2), value as u16)?;
        self.write_word(bus, sp, (value >> 16) as u16)
    }

    pub(crate) fn pop_word(&mut self, bus: &mut impl Bus) -> Run<u16> {
        let sp = self.registers.sp();
        let value = self.read_word(bus, sp)?;
        self.registers.set_sp(sp.wrapping_add(2));
        Ok(value)
    }

    pub(crate) fn pop_long(&mut self, bus: &mut impl Bus) -> Run<u32> {
        let sp = self.registers.sp();
        let value = self.read_long(bus, sp)?;
        self.registers.set_sp(sp.wrapping_add(4));
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a7_follows_the_mode() {
        let mut r = Registers {
            usp: 0x100,
            ssp: 0x200,
            ..Registers::default()
        };
        assert_eq!(r.sp(), 0x100);
        r.sr |= Registers::SUPERVISOR;
        assert_eq!(r.sp(), 0x200);
        r.set_sp(0x300);
        assert_eq!((r.usp, r.ssp), (0x100, 0x300));
    }

    struct Ram(Vec<u8>);

    impl Bus for Ram {
        fn read_byte(&mut self, address: u32) -> Result<u8, Host> {
            Ok(self.0[address as usize])
        }

        fn write_byte(&mut self, address: u32, value: u8) -> Result<(), Host> {
            self.0[address as usize] = value;
            Ok(())
        }
    }

    /// The clocks of one pass of a loop at $1000 of one-word instructions
    /// and `DBRA D0`, D0 2: its second pass, the `DBRA` taken.
    fn loop_clocks(body: &[u16]) -> u64 {
        let mut ram = Ram(vec![0; 0x4000]);
        let words: Vec<u16> = body
            .iter()
            .copied()
            .chain([0x51C8, (-2 * (body.len() as i16 + 1)) as u16])
            .collect();
        for (k, w) in words.iter().enumerate() {
            ram.0[0x1000 + 2 * k..0x1002 + 2 * k].copy_from_slice(&w.to_be_bytes());
        }
        let mut cpu = Cpu::default();
        cpu.registers.pc = 0x1000;
        cpu.registers.ssp = 0x3000;
        cpu.registers.d = [2, 0, 0, 0, 0x5555, 0x1234, 0, 0];
        cpu.registers.a[0] = 0x2000;
        let steps = body.len() as u64 + 1;
        let one = |cpu: &mut Cpu, ram: &mut Ram| {
            let before = cpu.cycles;
            for _ in 0..steps {
                cpu.step(ram).unwrap();
            }
            cpu.cycles - before
        };
        one(&mut cpu, &mut ram);
        one(&mut cpu, &mut ram)
    }

    #[test]
    fn the_plus_measured_loops() {
        // [measured: the `timing` probe]
        assert_eq!(loop_clocks(&[0x4E71]), 14); // NOP
        assert_eq!(loop_clocks(&[0x2410]), 22); // MOVE.L (A0),D2
        assert_eq!(loop_clocks(&[0xCAC4]), 64); // MULU D4,D5, D4 $5555
    }

    #[test]
    fn jsr_and_rts() {
        // JSR (d16,PC) to an RTS, then the RTS.
        let mut ram = Ram(vec![0; 0x4000]);
        for (k, w) in [0x4EBA_u16, 0x0006, 0x4E71, 0x4E71, 0x4E75]
            .iter()
            .enumerate()
        {
            ram.0[0x1000 + 2 * k..0x1002 + 2 * k].copy_from_slice(&w.to_be_bytes());
        }
        let mut cpu = Cpu::default();
        cpu.registers.pc = 0x1000;
        cpu.registers.ssp = 0x3000;
        cpu.step(&mut ram).unwrap();
        assert_eq!((cpu.registers.pc, cpu.last_cycles), (0x1008, 18));
        cpu.step(&mut ram).unwrap();
        assert_eq!((cpu.registers.pc, cpu.last_cycles), (0x1004, 16));
        assert_eq!(cpu.cycles, 34);
    }
}
