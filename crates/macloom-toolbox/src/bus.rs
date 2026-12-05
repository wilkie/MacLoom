//! The Mac's address space, as the 68000 sees it: RAM from 0, and MacLoom's
//! own ROM where the Mac Plus has its ROM, at `$400000`. MacLoom's ROM holds
//! no Toolbox code, only a stub for each trap (`traps::stub_address`), which
//! the trap tables point at.
//!
//! And the VIA's registers, where programs reach them themselves -- MPW's
//! `SetSoundVol` glue writes the volume into register A, keeping its other
//! bits: sixteen registers, one each `$200` bytes from `$EFE1FE`
//! (`$E80000` to `$EFFFFF` select it), each keeping what is written. Not
//! yet what the bits do: the alternate screen and sound buffers, the clock
//! chip, the timers.
//!
//! And what the 68000 reads in the Plus's chips' spaces above, which a
//! program runs into when its stack goes wrong (Consecutive Four, whose
//! return goes to `$800000`) [measured: `iospace`]: the SCC's reads,
//! `$800000` to `$9FFFFF`, are `$5400 $5400 $0000 $0000` again and again
//! -- harmless instructions, `addq.b #2,d0` and `ori.b #0,d0`; its writes'
//! space, `$A00000` to `$BFFFFF`, reads nought; and so do `$E00000` to
//! `$E7FFFF` and `$F00000` up, where writes are lost -- low memory's first
//! long, which a NIL handle's dereference reads, is `$00F80000`. Not the
//! IWM's, from
//! `$C00000`: its reads are the floppy's bytes as they pass the head
//! (`$CECE $F6F6 $E7E7 $D7D7`, GCR nibbles, each nought read again), which
//! no run could have the same; a program that comes to them stops there.

use macloom_m68k::{Bus, Host};
use macloom_machine::{Addressing, Memory};

/// Where the ROM is, as on the Plus (`ROMBase`, measured by `lowmem`).
pub const ROM_BASE: u32 = 0x0040_0000;

#[derive(Debug)]
pub struct MacBus {
    pub ram: Memory,
    pub rom: Vec<u8>,
    /// The VIA's registers, by number.
    pub via: [u8; 16],
}

/// The VIA's register A as a program finds it: the main screen and sound
/// buffers ($40, $08), the head select ($20), the volume 7 [inferred: the
/// bits' meanings, Guide to the Macintosh Family Hardware].
pub const VIA_A: u8 = 0x6F;

/// What the SCC's spaces read, and the spaces that read nought: past the
/// ROM's 128K from $420000 to the SCC's (the SCSI chip's $580000 among
/// them) but for $420000's word, $FFFF, and $440000's, $AAAA [measured:
/// `iospace` `far`].
///
/// The IWM's space reads the floppy's bytes as the disk turns, each
/// read another, their top bits set ($9A, $D5, $FA ...) [measured:
/// `iospace` `far`, two recordings apart]. Run as code -- Unicycle and
/// Consecutive Four come to it through the spaces before -- the first
/// F-line word among them is "coprocessor not installed" [observed: both
/// programs' screens]. Here every read is $FF, the F-line word at once.
fn chip_byte(address: u32) -> Option<u8> {
    let a = address & 0x00FF_FFFF;
    match a {
        0x0080_0000..=0x009F_FFFF => Some(if a & 5 == 0 { 0x54 } else { 0 }),
        0x00C0_0000..=0x00DF_FFFF | 0x0042_0000..=0x0042_0001 => Some(0xFF),
        0x0044_0000..=0x0044_0001 => Some(0xAA),
        0x0042_0002..=0x007F_FFFF
        | 0x00A0_0000..=0x00BF_FFFF
        | 0x00E0_0000..=0x00E7_FFFF
        | 0x00F0_0000.. => Some(0),
        _ => None,
    }
}

/// The VIA's register for an address, if the address selects it.
fn via_register(address: u32) -> Option<usize> {
    let a = address & 0x00FF_FFFF;
    (0x00E8_0000..=0x00EF_FFFF)
        .contains(&a)
        .then_some(((a >> 9) & 0xF) as usize)
}

impl MacBus {
    pub fn new(ram: usize, rom: Vec<u8>) -> Self {
        Self {
            ram: Memory::new(ram, Addressing::TwentyFour),
            rom,
            via: {
                let mut v = [0; 16];
                v[15] = VIA_A;
                v[1] = VIA_A;
                v
            },
        }
    }

    pub(crate) fn rom_byte(&self, address: u32) -> Option<u8> {
        let offset = (address & 0x00FF_FFFF).checked_sub(ROM_BASE)? as usize;
        self.rom.get(offset).copied()
    }

    /// The rest of the ROM's 128K, past what MacLoom puts there: Apple's
    /// code, which MacLoom neither has nor runs. Read as data it is nought
    /// -- a program that looks at the code an exception vector points to
    /// for a debugger's signature (Afterburner: `$487A` at vector $38's
    /// `$40113C`) finds it is not there; fetched as an instruction it is
    /// still the host's to answer, and stops the run.
    fn rom_unbacked(address: u32) -> bool {
        (ROM_BASE..ROM_BASE + 0x2_0000).contains(&(address & 0x00FF_FFFF))
    }
}

impl Bus for MacBus {
    fn read_byte(&mut self, address: u32) -> Result<u8, Host> {
        self.ram
            .byte(address)
            .or_else(|| self.rom_byte(address))
            .or_else(|| via_register(address).map(|r| self.via[r]))
            .or_else(|| chip_byte(address))
            .or_else(|| Self::rom_unbacked(address).then_some(0))
            .ok_or(Host(address))
    }

    fn fetch_word(&mut self, address: u32) -> Result<u16, Host> {
        let a = address & 0x00FF_FFFF;
        if Self::rom_unbacked(a) && self.rom_byte(a).is_none() {
            return Err(Host(address));
        }
        self.read_word(address)
    }

    fn write_byte(&mut self, address: u32, value: u8) -> Result<(), Host> {
        if self.ram.set_byte(address, value).is_some() {
            return Ok(());
        }
        // The ROM takes writes and keeps nothing, and so does all the
        // space from it to the VIA's: its copies, the SCC's read and write
        // spaces and the IWM's -- no fault, nothing read back [measured:
        // `iowrite`; observed: AutoCat's start-up, which adds into longs
        // a table it misreads names, the ROM's, the SCC's and the IWM's
        // among them, and runs on].
        if self.rom_byte(address).is_some()
            || (ROM_BASE..0x00E0_0000).contains(&(address & 0x00FF_FFFF))
        {
            return Ok(());
        }
        if let Some(r) = via_register(address) {
            self.via[r] = value;
            return Ok(());
        }
        // Lost, as on the Plus [measured: `iospace` `write`].
        if matches!(address & 0x00FF_FFFF, 0x00E0_0000..=0x00E7_FFFF | 0x00F0_0000..) {
            return Ok(());
        }
        Err(Host(address))
    }
}
