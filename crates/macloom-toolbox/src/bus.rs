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

    fn rom_byte(&self, address: u32) -> Option<u8> {
        let offset = address.checked_sub(ROM_BASE)? as usize;
        self.rom.get(offset).copied()
    }
}

impl Bus for MacBus {
    fn read_byte(&mut self, address: u32) -> Result<u8, Host> {
        self.ram
            .byte(address)
            .or_else(|| self.rom_byte(address))
            .or_else(|| via_register(address).map(|r| self.via[r]))
            .ok_or(Host(address))
    }

    fn write_byte(&mut self, address: u32, value: u8) -> Result<(), Host> {
        if self.ram.set_byte(address, value).is_some() {
            return Ok(());
        }
        // The ROM takes writes and keeps nothing.
        if self.rom_byte(address).is_some() {
            return Ok(());
        }
        if let Some(r) = via_register(address) {
            self.via[r] = value;
            return Ok(());
        }
        Err(Host(address))
    }
}
