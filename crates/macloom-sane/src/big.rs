//! Unsigned integers of any size, as much of them as exact arithmetic on
//! floating-point values needs: the remainder, the square root, and
//! decimal conversion, whose operands span thousands of bits.

use std::cmp::Ordering;

/// Little-endian 32-bit limbs, no high zero limbs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[must_use]
pub struct Big(Vec<u32>);

impl Big {
    pub fn zero() -> Self {
        Self(Vec::new())
    }

    pub fn from_u128(mut v: u128) -> Self {
        let mut limbs = Vec::new();
        while v != 0 {
            limbs.push(v as u32);
            v >>= 32;
        }
        Self(limbs)
    }

    fn trim(mut self) -> Self {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
        self
    }

    pub fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    /// How many bits it takes: 0 for zero.
    pub fn bits(&self) -> u32 {
        match self.0.last() {
            None => 0,
            Some(&top) => 32 * (self.0.len() as u32 - 1) + (32 - top.leading_zeros()),
        }
    }

    pub fn bit(&self, i: u32) -> bool {
        let limb = (i / 32) as usize;
        limb < self.0.len() && self.0[limb] >> (i % 32) & 1 != 0
    }

    /// Its low 128 bits.
    pub fn low_u128(&self) -> u128 {
        self.0
            .iter()
            .take(4)
            .enumerate()
            .fold(0, |v, (i, &l)| v | u128::from(l) << (32 * i))
    }

    pub fn shl(&self, n: u32) -> Self {
        if self.is_zero() {
            return Self::zero();
        }
        let (limbs, bits) = ((n / 32) as usize, n % 32);
        let mut out = vec![0u32; limbs];
        let mut carry = 0u32;
        for &l in &self.0 {
            if bits == 0 {
                out.push(l);
            } else {
                out.push(l << bits | carry);
                carry = l >> (32 - bits);
            }
        }
        if carry != 0 {
            out.push(carry);
        }
        Self(out).trim()
    }

    /// Shifted right; and whether any bit shifted out was set.
    pub fn shr(&self, n: u32) -> (Self, bool) {
        let (limbs, bits) = ((n / 32) as usize, n % 32);
        if limbs >= self.0.len() {
            return (Self::zero(), !self.is_zero());
        }
        let lost = self.0[..limbs].iter().any(|&l| l != 0)
            || (bits != 0 && self.0[limbs] & ((1 << bits) - 1) != 0);
        let rest = &self.0[limbs..];
        let mut out = Vec::with_capacity(rest.len());
        for i in 0..rest.len() {
            let hi = rest.get(i + 1).copied().unwrap_or(0);
            out.push(if bits == 0 {
                rest[i]
            } else {
                rest[i] >> bits | hi << (32 - bits)
            });
        }
        (Self(out).trim(), lost)
    }

    pub fn add(&self, other: &Self) -> Self {
        let n = self.0.len().max(other.0.len());
        let mut out = Vec::with_capacity(n + 1);
        let mut carry = 0u64;
        for i in 0..n {
            let s = u64::from(self.0.get(i).copied().unwrap_or(0))
                + u64::from(other.0.get(i).copied().unwrap_or(0))
                + carry;
            out.push(s as u32);
            carry = s >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        Self(out).trim()
    }

    /// `self - other`, which must not be negative.
    pub fn sub(&self, other: &Self) -> Self {
        let mut out = Vec::with_capacity(self.0.len());
        let mut borrow = 0i64;
        for i in 0..self.0.len() {
            let mut d =
                i64::from(self.0[i]) - i64::from(other.0.get(i).copied().unwrap_or(0)) - borrow;
            borrow = 0;
            if d < 0 {
                d += 1 << 32;
                borrow = 1;
            }
            out.push(d as u32);
        }
        assert_eq!(borrow, 0, "a negative difference");
        Self(out).trim()
    }

    pub fn mul_small(&self, m: u32) -> Self {
        let mut out = Vec::with_capacity(self.0.len() + 1);
        let mut carry = 0u64;
        for &l in &self.0 {
            let p = u64::from(l) * u64::from(m) + carry;
            out.push(p as u32);
            carry = p >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        Self(out).trim()
    }

    pub fn mul(&self, other: &Self) -> Self {
        let mut out = vec![0u32; self.0.len() + other.0.len()];
        for (i, &a) in self.0.iter().enumerate() {
            let mut carry = 0u64;
            for (j, &b) in other.0.iter().enumerate() {
                let t = u64::from(out[i + j]) + u64::from(a) * u64::from(b) + carry;
                out[i + j] = t as u32;
                carry = t >> 32;
            }
            let mut k = i + other.0.len();
            while carry != 0 {
                let t = u64::from(out[k]) + carry;
                out[k] = t as u32;
                carry = t >> 32;
                k += 1;
            }
        }
        Self(out).trim()
    }

    /// Divided by a small number: the quotient and remainder.
    pub fn div_small(&self, d: u32) -> (Self, u32) {
        let mut out = vec![0u32; self.0.len()];
        let mut rem = 0u64;
        for i in (0..self.0.len()).rev() {
            let cur = rem << 32 | u64::from(self.0[i]);
            out[i] = (cur / u64::from(d)) as u32;
            rem = cur % u64::from(d);
        }
        (Self(out).trim(), rem as u32)
    }

    /// The quotient and remainder, by shifting and subtracting.
    pub fn divmod(&self, d: &Self) -> (Self, Self) {
        assert!(!d.is_zero(), "division by zero");
        if self.cmp(d) == Ordering::Less {
            return (Self::zero(), self.clone());
        }
        let shift = self.bits() - d.bits();
        let mut rem = self.clone();
        let mut q = vec![0u32; (shift / 32 + 1) as usize];
        let mut dd = d.shl(shift);
        for i in (0..=shift).rev() {
            if rem.cmp(&dd) != Ordering::Less {
                rem = rem.sub(&dd);
                q[(i / 32) as usize] |= 1 << (i % 32);
            }
            dd = dd.shr(1).0;
        }
        (Self(q).trim(), rem)
    }

    pub fn pow10(n: u32) -> Self {
        let mut v = Self::from_u128(1);
        let mut left = n;
        while left >= 9 {
            v = v.mul_small(1_000_000_000);
            left -= 9;
        }
        v.mul_small(10u32.pow(left))
    }

    /// The integer square root, and whether it is exact.
    pub fn isqrt(&self) -> (Self, bool) {
        if self.is_zero() {
            return (Self::zero(), true);
        }
        // Newton's method from above.
        let mut x = Self::from_u128(1).shl(self.bits().div_ceil(2));
        loop {
            let (q, _) = self.divmod(&x);
            let y = x.add(&q).shr(1).0;
            if y.cmp(&x) != Ordering::Less {
                break;
            }
            x = y;
        }
        let exact = x.mul(&x) == *self;
        (x, exact)
    }

    /// Its decimal digits.
    pub fn decimal(&self) -> Vec<u8> {
        if self.is_zero() {
            return vec![b'0'];
        }
        let mut digits = Vec::new();
        let mut v = self.clone();
        while !v.is_zero() {
            let (q, r) = v.div_small(10);
            digits.push(b'0' + r as u8);
            v = q;
        }
        digits.reverse();
        digits
    }
}

impl PartialOrd for Big {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Big {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0
            .len()
            .cmp(&other.0.len())
            .then_with(|| self.0.iter().rev().cmp(other.0.iter().rev()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic() {
        let a = Big::from_u128(0x1234_5678_9ABC_DEF0_1122_3344);
        let b = Big::from_u128(0xFEDC_BA98);
        let (q, r) = a.divmod(&b);
        assert_eq!(q.mul(&b).add(&r), a);
        assert_eq!(Big::pow10(25).decimal(), b"10000000000000000000000000");
        assert_eq!(Big::from_u128(144).isqrt(), (Big::from_u128(12), true));
        assert_eq!(Big::from_u128(145).isqrt(), (Big::from_u128(12), false));
        assert_eq!(a.shl(77).shr(77), (a.clone(), false));
        assert_eq!(Big::from_u128(5).shr(1), (Big::from_u128(2), true));
    }
}
