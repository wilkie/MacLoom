//! The condition codes, and the arithmetic that sets them.

use crate::{Cpu, Size};

pub(crate) const C: u16 = 0x01;
pub(crate) const V: u16 = 0x02;
pub(crate) const Z: u16 = 0x04;
pub(crate) const N: u16 = 0x08;
pub(crate) const X: u16 = 0x10;

impl Cpu {
    pub(crate) fn flag(&self, bit: u16) -> bool {
        self.registers.sr & bit != 0
    }

    pub(crate) fn set_flag(&mut self, bit: u16, on: bool) {
        if on {
            self.registers.sr |= bit;
        } else {
            self.registers.sr &= !bit;
        }
    }

    /// Sets the condition codes in `which` to `value`'s, the rest kept.
    pub(crate) fn set_flags(&mut self, which: u16, value: u16) {
        self.registers.sr = (self.registers.sr & !which) | (value & which);
    }

    /// N and Z from a result, V and C cleared: the logical operations'.
    pub(crate) fn logic_flags(&mut self, size: Size, result: u32) {
        let r = result & size.mask();
        let mut f = 0;
        if r == 0 {
            f |= Z;
        }
        if r & size.msb() != 0 {
            f |= N;
        }
        self.set_flags(N | Z | V | C, f);
    }

    /// `dst + src + extend`, setting X N Z V C (Z as ADD sets it).
    pub(crate) fn add(&mut self, size: Size, src: u32, dst: u32, extend: bool) -> u32 {
        let (s, d) = (src & size.mask(), dst & size.mask());
        let wide = u64::from(s) + u64::from(d) + u64::from(extend);
        let r = (wide as u32) & size.mask();
        let carry = wide > u64::from(size.mask());
        let overflow = (!(s ^ d) & (s ^ r)) & size.msb() != 0;
        let mut f = 0;
        if carry {
            f |= C | X;
        }
        if overflow {
            f |= V;
        }
        if r & size.msb() != 0 {
            f |= N;
        }
        if r == 0 {
            f |= Z;
        }
        self.set_flags(X | N | Z | V | C, f);
        r
    }

    /// `dst - src - extend`, setting X N Z V C.
    pub(crate) fn sub(&mut self, size: Size, src: u32, dst: u32, extend: bool) -> u32 {
        let (s, d) = (src & size.mask(), dst & size.mask());
        let r = d.wrapping_sub(s).wrapping_sub(u32::from(extend)) & size.mask();
        let borrow = u64::from(s) + u64::from(extend) > u64::from(d);
        let overflow = ((s ^ d) & (r ^ d)) & size.msb() != 0;
        let mut f = 0;
        if borrow {
            f |= C | X;
        }
        if overflow {
            f |= V;
        }
        if r & size.msb() != 0 {
            f |= N;
        }
        if r == 0 {
            f |= Z;
        }
        self.set_flags(X | N | Z | V | C, f);
        r
    }

    /// `dst - src` as CMP sets the flags: N Z V C, X kept.
    pub(crate) fn compare(&mut self, size: Size, src: u32, dst: u32) {
        let x = self.registers.sr & X;
        self.sub(size, src, dst, false);
        self.registers.sr = (self.registers.sr & !X) | x;
    }

    /// The condition a four-bit field names.
    pub(crate) fn condition(&self, cc: u16) -> bool {
        let (c, v, z, n) = (self.flag(C), self.flag(V), self.flag(Z), self.flag(N));
        match cc & 15 {
            0 => true,
            1 => false,
            2 => !c && !z,
            3 => c || z,
            4 => !c,
            5 => c,
            6 => !z,
            7 => z,
            8 => !v,
            9 => v,
            10 => !n,
            11 => n,
            12 => n == v,
            13 => n != v,
            14 => !z && n == v,
            _ => z || n != v,
        }
    }
}
