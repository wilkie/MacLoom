//! The machine's RAM, as the 68000 addresses it.

/// How many bits of an address reach memory. A 68000 has 24 address lines,
/// and so does a Mac II's Memory Manager in 24-bit mode, which keeps a
/// handle's flags (locked, purgeable, resource) in its master pointer's high
/// byte -- programs that read or write that byte rely on it being ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Addressing {
    TwentyFour,
    ThirtyTwo,
}

impl Addressing {
    pub fn mask(self) -> u32 {
        match self {
            Addressing::TwentyFour => 0x00FF_FFFF,
            Addressing::ThirtyTwo => 0xFFFF_FFFF,
        }
    }
}

/// RAM from address 0, its size fixed when the machine is made (a Mac Plus's
/// 1, 2.5 or 4 MiB; a Mac II's up to 8 in 24-bit mode).
#[derive(Clone, Debug)]
pub struct Memory {
    bytes: Vec<u8>,
    pub addressing: Addressing,
}

impl Memory {
    pub fn new(size: usize, addressing: Addressing) -> Self {
        Self {
            bytes: vec![0; size],
            addressing,
        }
    }

    pub fn size(&self) -> usize {
        self.bytes.len()
    }

    fn index(&self, address: u32) -> Option<usize> {
        let address = (address & self.addressing.mask()) as usize;
        (address < self.bytes.len()).then_some(address)
    }

    /// A byte, or `None` past the end of RAM (where a real machine finds the
    /// ROM, a device, or a bus error: the host's to say).
    pub fn byte(&self, address: u32) -> Option<u8> {
        self.index(address).map(|i| self.bytes[i])
    }

    pub fn set_byte(&mut self, address: u32, value: u8) -> Option<()> {
        let i = self.index(address)?;
        self.bytes[i] = value;
        Some(())
    }

    pub fn word(&self, address: u32) -> Option<u16> {
        Some(u16::from_be_bytes([
            self.byte(address)?,
            self.byte(address.wrapping_add(1))?,
        ]))
    }

    pub fn set_word(&mut self, address: u32, value: u16) -> Option<()> {
        let [high, low] = value.to_be_bytes();
        self.set_byte(address, high)?;
        self.set_byte(address.wrapping_add(1), low)
    }

    pub fn long(&self, address: u32) -> Option<u32> {
        Some(u32::from(self.word(address)?) << 16 | u32::from(self.word(address.wrapping_add(2))?))
    }

    pub fn set_long(&mut self, address: u32, value: u32) -> Option<()> {
        self.set_word(address, (value >> 16) as u16)?;
        self.set_word(address.wrapping_add(2), value as u16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_endian() {
        let mut m = Memory::new(0x1000, Addressing::TwentyFour);
        m.set_long(0x10, 0x1234_5678).unwrap();
        assert_eq!(m.byte(0x10), Some(0x12));
        assert_eq!(m.word(0x12), Some(0x5678));
    }

    #[test]
    fn twenty_four_bit_mode_ignores_the_high_byte() {
        let mut m = Memory::new(0x1000, Addressing::TwentyFour);
        m.set_byte(0x0000_0042, 7).unwrap();
        // A master pointer with its handle's flags in the high byte.
        assert_eq!(m.byte(0x8000_0042), Some(7));
        let m32 = Memory {
            addressing: Addressing::ThirtyTwo,
            ..m
        };
        assert_eq!(m32.byte(0x8000_0042), None);
    }
}
