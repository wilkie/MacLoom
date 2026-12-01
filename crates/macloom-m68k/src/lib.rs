//! The 68000 core: the instruction set a Macintosh program's own machine code
//! runs on, held to vectors captured from real parts (`ROADMAP.md`, phase 1).
//!
//! What this crate decides, and what it leaves to its host, is the same split
//! as WinLoom's x86 core: the core runs instructions until something only the
//! host can answer comes up, and says why it stopped (`Exit`). On a Mac the
//! thing that matters most is the A-line opcode: every Toolbox and Operating
//! System call is one (`$Axxx`), and a 68000 raises the Line 1010 Emulator
//! exception for it. The core does not take that exception itself; it stops
//! with `Exit::ALine`, the trap word in hand, and the host's trap dispatcher
//! answers it (`macloom-toolbox`).
//!
//! Not written yet: this file holds the boundary the rest of the engine is
//! built against, so the core can be filled in behind it.

/// The core's view of memory: big-endian, by 24- or 32-bit address.
///
/// Any access may answer that only the host can say (`Err(Host)`): a
/// memory-mapped device (the VIA, the SCC, the IWM), or a page the machine
/// makes as it is first touched.
pub trait Bus {
    fn read_byte(&mut self, address: u32) -> Result<u8, Host>;
    fn write_byte(&mut self, address: u32, value: u8) -> Result<(), Host>;

    fn read_word(&mut self, address: u32) -> Result<u16, Host> {
        Ok(u16::from_be_bytes([self.read_byte(address)?, self.read_byte(address.wrapping_add(1))?]))
    }

    fn write_word(&mut self, address: u32, value: u16) -> Result<(), Host> {
        let [high, low] = value.to_be_bytes();
        self.write_byte(address, high)?;
        self.write_byte(address.wrapping_add(1), low)
    }

    fn read_long(&mut self, address: u32) -> Result<u32, Host> {
        let high = u32::from(self.read_word(address)?);
        let low = u32::from(self.read_word(address.wrapping_add(2))?);
        Ok(high << 16 | low)
    }

    fn write_long(&mut self, address: u32, value: u32) -> Result<(), Host> {
        self.write_word(address, (value >> 16) as u16)?;
        self.write_word(address.wrapping_add(2), value as u16)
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
    pub pc: u32,
    /// The status register: the system byte and the condition codes.
    pub sr: u16,
}

impl Registers {
    /// Supervisor mode, SR bit 13. Classic Mac OS runs applications in it.
    pub const SUPERVISOR: u16 = 0x2000;

    /// A7, as the mode in SR picks it.
    pub fn sp(&self) -> u32 {
        if self.sr & Self::SUPERVISOR != 0 { self.ssp } else { self.usp }
    }

    pub fn set_sp(&mut self, value: u32) {
        if self.sr & Self::SUPERVISOR != 0 {
            self.ssp = value;
        } else {
            self.usp = value;
        }
    }
}

/// Why the core stopped. An instruction that stops the run is not counted
/// and changes nothing: the registers are as they were and PC at its start,
/// so the host can run it whole -- as WinLoom's core leaves an `INT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// The budget of instructions was spent.
    Budget,
    /// An A-line opcode, a Toolbox or OS trap: the trap word.
    ALine(u16),
    /// An F-line opcode: on a 68000 Mac, nothing (the 68881 is the 68020's).
    FLine(u16),
    /// `STOP`.
    Stopped,
    /// An exception the host takes: its vector number (address error 3,
    /// illegal instruction 4, zero divide 5, privilege 8, ...).
    Exception(u8),
    /// An access only the host can answer.
    Host(Host),
}

/// The 68000: registers, and the run loop to come.
#[derive(Clone, Debug, Default)]
pub struct Cpu {
    pub registers: Registers,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a7_follows_the_mode() {
        let mut r = Registers { usp: 0x100, ssp: 0x200, ..Registers::default() };
        assert_eq!(r.sp(), 0x100);
        r.sr |= Registers::SUPERVISOR;
        assert_eq!(r.sp(), 0x200);
        r.set_sp(0x300);
        assert_eq!((r.usp, r.ssp), (0x100, 0x300));
    }
}
