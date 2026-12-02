//! Binary to decimal and back: SANE's `FOB2D` and `FOD2B`, by the decimal
//! record (`sgn` byte, `exp` word at 2, `sig` a string at 4, 19 digits at
//! most) and the decform (`style` byte, `digits` word at 2) [measured: the
//! `sane` probe, `b2d` and `d2b`].
//!
//! Both are exactly rounded: a value's digits are those of x x 10^m rounded
//! once, in the environment's direction; a decimal's value rounded once to
//! the destination's precision. The flags are SANE's, as though it scaled
//! by 10^m in the extended format: 10^m inexact from m = 28 (5^28 needs
//! more than 64 bits), the scaled value overflowing or underflowing as an
//! extended number would.
//!
//! Not yet SANE's own way with exponents far from 0 (`|exp|` in the
//! hundreds and thousands): there its results are a few units in the last
//! place from exact, by direction, and its scaling overflows below
//! 10^-4932 -- a known gap, `sane:d2b`.

use crate::big::Big;
use crate::{
    EXTENDED, Env, Extended, Format, INEXACT, LAST_ROUND, NAN_ZERO, OVERFLOW, Rounded, Value,
};

/// The decimal record's size, as a 68000 compiler lays it out.
pub const SIZE: usize = 26;
/// The most digits a significand carries.
const DIGITS: usize = 19;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decimal {
    pub neg: bool,
    /// Not written for a zero, an infinity or a NaN, whose `exp` is left as
    /// it was [measured: `b2d`].
    pub exp: Option<i16>,
    pub sig: Vec<u8>,
}

impl Decimal {
    pub fn from_bytes(b: &[u8]) -> Self {
        let len = usize::from(b[4]).min(SIZE - 5);
        Self {
            neg: b[0] != 0,
            exp: Some(i16::from_be_bytes([b[2], b[3]])),
            sig: b[5..5 + len].to_vec(),
        }
    }

    /// Written over a record's bytes.
    pub fn write(&self, out: &mut [u8]) {
        out[0] = u8::from(self.neg);
        if let Some(e) = self.exp {
            out[2..4].copy_from_slice(&e.to_be_bytes());
        }
        out[4] = self.sig.len() as u8;
        out[5..5 + self.sig.len()].copy_from_slice(&self.sig);
    }
}

/// `num / den` as a significand of at least 70 bits, its exponent, and
/// whether anything was lost.
fn ratio(num: &Big, den: &Big) -> (u128, i32, bool) {
    let s = (70 + den.bits() as i32 - num.bits() as i32).max(0) as u32;
    let (q, r) = num.shl(s).divmod(den);
    let extra = q.bits().saturating_sub(120);
    let (top, lost) = q.shr(extra);
    (
        top.low_u128(),
        extra as i32 - s as i32,
        lost || !r.is_zero(),
    )
}

/// `sig` x 2^`e` x 10^`m` as a fraction.
fn scaled(sig: u64, e: i32, m: i32) -> (Big, Big) {
    let mut num = Big::from_u128(u128::from(sig)).shl(e.max(0) as u32);
    let mut den = Big::from_u128(1).shl((-e).max(0) as u32);
    if m >= 0 {
        num = num.mul(&Big::pow10(m as u32));
    } else {
        den = den.mul(&Big::pow10((-m) as u32));
    }
    (num, den)
}

/// A decimal record's value, in the extended format, by the environment
/// (`FOD2B`): its first 19 digits; one that begins with 0 is zero; `I`
/// infinite; `N` and hex digits a NaN, quiet, of code 21 where it has none.
pub fn to_binary(d: &Decimal, env: &mut Env) -> Extended {
    let last = env.0 & LAST_ROUND;
    let x = binary(d, env);
    env.0 = env.0 & !LAST_ROUND | last;
    x
}

fn binary(d: &Decimal, env: &mut Env) -> Extended {
    let sign = |x: Extended| Extended {
        se: x.se & 0x7FFF | if d.neg { 0x8000 } else { 0 },
        m: x.m,
    };
    match d.sig.first() {
        None | Some(b'0') => sign(Extended { se: 0, m: 0 }),
        Some(b'I') => sign(Extended { se: 0x7FFF, m: 0 }),
        Some(b'N') => {
            let mut m = 0u64;
            for (i, c) in d.sig[1..].iter().take(16).enumerate() {
                let v = (*c as char).to_digit(16).unwrap_or(0);
                m |= u64::from(v) << (60 - 4 * i);
            }
            let f = m & 0x7FFF_FFFF_FFFF_FFFF;
            if f.trailing_zeros() >= 62 {
                return sign(Extended::nan(NAN_ZERO, false));
            }
            if f & 0x4000_0000_0000_0000 == 0 {
                env.raise(crate::INVALID);
            }
            sign(Extended {
                se: 0x7FFF,
                m: f | 0x4000_0000_0000_0000,
            })
        }
        Some(_) => {
            let digits: Vec<u8> = d.sig.iter().take(DIGITS).copied().collect();
            let n = digits.iter().fold(0u64, |v, &c| {
                v * 10 + u64::from(c.wrapping_sub(b'0').min(9))
            });
            if n == 0 {
                return sign(Extended { se: 0, m: 0 });
            }
            let lost = d.sig.iter().skip(DIGITS).any(|&c| c != b'0');
            scale(n, d.neg, i32::from(d.exp.unwrap_or(0)), lost, env)
        }
    }
}

/// The powers of ten `FP68K` builds others from, largest first: the
/// power, whether the stored (nearest) value lies above (1) or below (-1)
/// the true one, and the value [read out: the Plus ROM's `PACK 4`, $41ED76].
const POWERS: [(u32, i8, [u8; 10]); 9] = [
    (
        3296,
        1,
        [0x6A, 0xC4, 0x86, 0xD4, 0x8D, 0x66, 0x26, 0xC2, 0x7E, 0xEC],
    ),
    (
        1648,
        1,
        [0x55, 0x61, 0xB9, 0xC9, 0x4B, 0x7F, 0xA8, 0xD7, 0x65, 0x15],
    ),
    (
        824,
        1,
        [0x4A, 0xB0, 0x9A, 0x35, 0xB2, 0x46, 0x41, 0xD0, 0x59, 0x53],
    ),
    (
        412,
        1,
        [0x45, 0x57, 0xC6, 0xB0, 0xA0, 0x96, 0xA9, 0x52, 0x02, 0xBE],
    ),
    (
        206,
        -1,
        [0x42, 0xAB, 0x9F, 0x79, 0xA1, 0x69, 0xBD, 0x20, 0x3E, 0x41],
    ),
    (
        108,
        1,
        [0x41, 0x65, 0xDA, 0x01, 0xEE, 0x64, 0x1A, 0x70, 0x8D, 0xEA],
    ),
    (
        55,
        1,
        [0x40, 0xB5, 0xD0, 0xCF, 0x4B, 0x50, 0xCF, 0xE2, 0x07, 0x66],
    ),
    (
        27,
        0,
        [0x40, 0x58, 0xCE, 0xCB, 0x8F, 0x27, 0xF4, 0x20, 0x0F, 0x3A],
    ),
    (
        14,
        0,
        [0x40, 0x2D, 0xB5, 0xE6, 0x20, 0xF4, 0x80, 0x00, 0x00, 0x00],
    ),
];

/// An integer below 2^64 as an extended number, exactly.
fn exact(n: u64, neg: bool) -> Extended {
    let shift = n.leading_zeros();
    Extended {
        se: (16383 + 63 - shift) as u16 | if neg { 0x8000 } else { 0 },
        m: n << shift,
    }
}

/// 10^n as `FP68K` builds it [read out: `PACK 4`, $41EDF4]: n held to
/// 5000; the stored powers that fit, largest first, then 10^(the rest
/// below 15) exactly, multiplied in the environment's rounding. A stored
/// power not exact makes it inexact, and, rounding upward or downward, is
/// first stepped a unit to the side the direction wants.
fn power_of_ten(n: u32, env: &mut Env) -> Extended {
    let mut left = n.min(5000);
    let mut acc: Option<Extended> = None;
    let times = |acc: &mut Option<Extended>, v: Extended, env: &mut Env| {
        *acc = Some(match *acc {
            None => v,
            Some(a) => crate::arith(crate::Op::Mul, a, v, env),
        });
    };
    for (k, err, bytes) in POWERS {
        if left < k {
            continue;
        }
        left -= k;
        let mut v = Extended::from_bytes(&bytes);
        if err != 0 {
            env.raise(INEXACT);
            let down = env.0 & 0x4000 != 0;
            let up = !down && env.0 & 0x2000 != 0;
            if down && err > 0 {
                v.m -= 1;
            } else if up && err < 0 {
                v.m += 1;
            }
        }
        times(&mut acc, v, env);
    }
    times(&mut acc, exact(10u64.pow(left), false), env);
    acc.expect("one power at least")
}

/// The digits' integer scaled by 10^`exp` as `FP68K` scales it [read
/// out: `PACK 4`, $41ECCC; measured: `sane` `d2b`]: the power built
/// rounded to the side that errs the way the direction wants (to nearest,
/// to nearest); the integer times or over it rounded toward zero; then,
/// where anything was inexact (digits past the 19th not all nought
/// included), the last bit set to nearest -- the next rounding is then
/// right -- or, upward and downward, half a unit added in the caller's
/// direction.
fn scale(n: u64, neg: bool, exp: i32, lost: bool, env: &mut Env) -> Extended {
    const ROUNDING: u16 = 0x6000;
    let user = *env;
    let x = exact(n, neg);
    let rounding = user.0 & ROUNDING;
    let dir = if rounding == 0 {
        0
    } else {
        // Up (0x2000) or down (0x4000) for the power's magnitude.
        let mut up = if neg {
            rounding == 0x4000
        } else {
            rounding == 0x2000
        };
        if exp < 0 {
            up = !up;
        }
        if up { 0x2000 } else { 0x4000 }
    };
    let mut work = Env(user.0 & !(ROUNDING | crate::FLAGS) | dir);
    let p = power_of_ten(exp.unsigned_abs(), &mut work);
    work.0 |= ROUNDING;
    let op = if exp < 0 {
        crate::Op::Div
    } else {
        crate::Op::Mul
    };
    let mut r = crate::arith(op, x, p, &mut work);
    let inexact = work.0 & INEXACT != 0 || lost;
    env.0 = user.0 | work.0 & crate::FLAGS;
    if inexact {
        env.raise(INEXACT);
        match rounding {
            0 => {
                if r.se & 0x7FFF != 0x7FFF {
                    r.m |= 1;
                }
            }
            ROUNDING => {}
            _ => {
                let se = if r.se.trailing_zeros() >= 15 {
                    r.se
                } else {
                    r.se - 1
                };
                r = crate::arith(crate::Op::Add, r, Extended { se, m: 1 }, env);
            }
        }
    }
    r
}

/// A decimal record converted to another format: to extended first, then
/// to it, rounded twice as SANE rounds it [measured: `d2b:dbl`].
pub fn to_format(d: &Decimal, format: Format, env: &mut Env) -> Vec<u8> {
    let x = to_binary(d, env);
    crate::from_extended(format, x, env)
}

/// Whether `sig` x 2^`e` is less than 10^`k`.
fn below_pow10(sig: u64, e: i32, k: i32) -> bool {
    let (num, den) = scaled(sig, e, -k);
    num < den
}

/// A number's decimal record (`FOB2D`): `fixed`, `digits` after the point
/// (19 digits at most, else `?`); floating, `digits` significant (1 to 19).
pub fn to_decimal(x: Extended, fixed: bool, digits: i16, env: &mut Env) -> Decimal {
    let last = env.0 & LAST_ROUND;
    let d = decimal(x, fixed, digits, env);
    env.0 = env.0 & !LAST_ROUND | last;
    d
}

fn decimal(x: Extended, fixed: bool, digits: i16, env: &mut Env) -> Decimal {
    let neg = x.negative();
    let special = |sig: Vec<u8>| Decimal {
        neg,
        exp: None,
        sig,
    };
    let (sig, e) = match Value::of(x) {
        Value::Zero(_) => return special(b"0".to_vec()),
        Value::Inf(_) => return special(b"I".to_vec()),
        Value::NaN(..) => {
            return special(format!("N{:016X}", x.m | 0x4000_0000_0000_0000).into_bytes());
        }
        Value::Finite(_, e, sig) => (sig, e),
    };
    let n = i32::from(digits.clamp(1, DIGITS as i16));
    let mut m = if fixed {
        i32::from(digits)
    } else {
        // The decimal exponent: 10^k <= x < 10^(k+1).
        let mut k = ((f64::from(e) + 63.0) * std::f64::consts::LOG10_2).floor() as i32;
        while below_pow10(sig, e, k) {
            k -= 1;
        }
        while !below_pow10(sig, e, k + 1) {
            k += 1;
        }
        n - 1 - k
    };
    // Beyond the extended range, 10^m itself overflows: SANE's digits are
    // then a 1 and noughts, at 10^-4932 [measured: `b2d` of the least
    // normal to 6 digits, and of denormals].
    if !fixed && m > 4932 {
        env.raise(OVERFLOW | INEXACT);
        let mut s = vec![b'1'];
        s.resize(n as usize, b'0');
        return Decimal {
            neg,
            exp: Some(-4932),
            sig: s,
        };
    }
    loop {
        if m.unsigned_abs() >= 28 {
            env.raise(INEXACT);
        }
        if m.unsigned_abs() > 4932 {
            env.raise(OVERFLOW | INEXACT);
        }
        let (num, den) = scaled(sig, e, m);
        // The flags of the product, as an extended number.
        let (q128, qe, lost) = ratio(&num, &den);
        let mut scratch = *env;
        let product = crate::round(neg, qe, q128, lost, EXTENDED, &mut scratch);
        env.raise(scratch.0 & (OVERFLOW | crate::UNDERFLOW | INEXACT));
        let overflowed = matches!(product, Rounded::Inf(_)) || scratch.0 & OVERFLOW != 0;
        // The digits: x x 10^m rounded once to an integer.
        let (q, r) = num.divmod(&den);
        let twice = r.shl(1);
        let half = twice >= den;
        let rest = twice != den && !r.is_zero();
        let exact = r.is_zero();
        let up = match env.round() {
            crate::Round::Nearest => half && (rest || q.bit(0)),
            crate::Round::Up => !neg && !exact,
            crate::Round::Down => neg && !exact,
            crate::Round::Zero => false,
        };
        if !exact {
            env.raise(INEXACT);
        }
        let q = if up { q.add(&Big::from_u128(1)) } else { q };
        if fixed {
            let sig = if overflowed || q >= Big::pow10(DIGITS as u32) {
                b"?".to_vec()
            } else {
                q.decimal()
            };
            return Decimal {
                neg,
                exp: Some(-m as i16),
                sig,
            };
        }
        if q >= Big::pow10(n as u32) {
            m -= 1;
            continue;
        }
        return Decimal {
            neg,
            exp: Some(-m as i16),
            sig: q.decimal(),
        };
    }
}
