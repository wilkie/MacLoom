//! SANE's elementary functions (`_Elems68K`, `PACK 5`): ln, log2, ln(1+x),
//! log2(1+x), e^x, 2^x, e^x - 1, 2^x - 1, x^i, x^y, compound, annuity, sin,
//! cos, tan, atan and random, as the Plus's ROM computes them [read out:
//! its `PACK 5`, translated operation by operation; measured: `elems`].
//!
//! The package does all its arithmetic through `FP68K`, which this crate
//! reproduces bit for bit: so each function here makes the same `FP68K`
//! operations, in the same order, on the same constants and polynomial
//! coefficients (the package's own, read out), with the same tests of the
//! environment's flags -- and gets the same results, not the correctly
//! rounded ones. Its own error is a few units in the last place; trig
//! reduces by `rem` with an extended pi/2, so large arguments are far from
//! the true sine.
//!
//! Each call is bracketed as the package brackets it: `FOPROCENTRY` (the
//! caller's environment kept, the default in force), then `FOPROCEXIT` (it
//! put back, the exceptions raised meanwhile added). Some functions call
//! the package again (compound through log2(1+x) and 2^x; x^y through log2
//! and 2^x), bracketed the same.

use crate::{
    DIV_BY_ZERO, Env, Extended, FLAGS, Format, INEXACT, INVALID, OVERFLOW, Op, Order, UNDERFLOW,
    arith, class, compare, from_extended, integral, logb, rem, scalb, to_extended,
};

/// The operations, by their opcodes.
pub const LN: u16 = 0x0000;
pub const LOG2: u16 = 0x0002;
pub const LN1: u16 = 0x0004;
pub const LOG21: u16 = 0x0006;
pub const EXP: u16 = 0x0008;
pub const EXP2: u16 = 0x000A;
pub const EXP1: u16 = 0x000C;
pub const EXP21: u16 = 0x000E;
pub const XPWRI: u16 = 0x8010;
pub const XPWRY: u16 = 0x8012;
pub const COMPOUND: u16 = 0xC014;
pub const ANNUITY: u16 = 0xC016;
pub const SIN: u16 = 0x0018;
pub const COS: u16 = 0x001A;
pub const TAN: u16 = 0x001C;
pub const ATAN: u16 = 0x001E;
pub const RANDOM: u16 = 0x0020;

/// The NaN codes the package gives.
const NAN_TRIG: u8 = 33;
const NAN_LOG: u8 = 36;
const NAN_POWER: u8 = 37;
const NAN_FINANCIAL: u8 = 38;

fn x(b: [u8; 10]) -> Extended {
    Extended::from_bytes(&b)
}

const ONE: [u8; 10] = [0x3F, 0xFF, 0x80, 0, 0, 0, 0, 0, 0, 0];
const MINUS_ONE: [u8; 10] = [0xBF, 0xFF, 0x80, 0, 0, 0, 0, 0, 0, 0];
const ZERO: [u8; 10] = [0; 10];
const MINUS_ZERO: [u8; 10] = [0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const TWO: [u8; 10] = [0x40, 0x00, 0x80, 0, 0, 0, 0, 0, 0, 0];
const MAX_SCALE: [u8; 10] = [0x40, 0x0D, 0xFF, 0xFE, 0, 0, 0, 0, 0, 0];
const INF: [u8; 10] = [0x7F, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0];
const MINUS_INF: [u8; 10] = [0xFF, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0];
const THREE: [u8; 10] = [0x40, 0x00, 0xC0, 0, 0, 0, 0, 0, 0, 0];
const QUARTER: [u8; 10] = [0x3F, 0xFD, 0x80, 0, 0, 0, 0, 0, 0, 0];
const HALF: [u8; 10] = [0x3F, 0xFE, 0x80, 0, 0, 0, 0, 0, 0, 0];
const THREE_QUARTERS: [u8; 10] = [0x3F, 0xFE, 0xC0, 0, 0, 0, 0, 0, 0, 0];
const SEVEN_EIGHTHS: [u8; 10] = [0x3F, 0xFE, 0xE0, 0, 0, 0, 0, 0, 0, 0];
const HALF_PI: [u8; 10] = [0x3F, 0xFF, 0xC9, 0x0F, 0xDA, 0xA2, 0x21, 0x68, 0xC2, 0x35];
const MULTIPLIER: [u8; 10] = [0x40, 0x0D, 0x83, 0x4E, 0, 0, 0, 0, 0, 0];
const MODULUS: [u8; 10] = [0x40, 0x1D, 0xFF, 0xFF, 0xFF, 0xFE, 0, 0, 0, 0];
const SQRT2: [u8; 10] = [0x3F, 0xFF, 0xB5, 0x04, 0xF3, 0x33, 0xF9, 0xDE, 0x64, 0x84];
const SQRT_HALF: [u8; 10] = [0x3F, 0xFE, 0xB5, 0x04, 0xF3, 0x33, 0xF9, 0xDE, 0x64, 0x84];
const LN2: [u8; 10] = [0x3F, 0xFE, 0xB1, 0x72, 0x17, 0xF7, 0xD1, 0xCF, 0x79, 0xAC];
const RSQRT3: [u8; 10] = [0x3F, 0xFE, 0x93, 0xCD, 0x3A, 0x2C, 0x81, 0x98, 0xE2, 0x6A];
const ATAN_OFFSET: [u8; 10] = [0x3F, 0xFA, 0xDC, 0x2A, 0x86, 0xB1, 0x5F, 0xDB, 0x64, 0x62];
const TAN_PI_12: [u8; 10] = [0x3F, 0xFD, 0x89, 0x30, 0xA2, 0xF4, 0xF6, 0x6A, 0xB1, 0x8A];

const LOG2_P: [[u8; 10]; 6] = [
    [0x3F, 0xF6, 0xB9, 0x46, 0x46, 0xAF, 0xF6, 0xCE, 0x3B, 0xFF],
    [0x3F, 0xF9, 0x94, 0xF4, 0x32, 0x21, 0x4D, 0x61, 0xFB, 0xEB],
    [0x3F, 0xFB, 0xDC, 0x97, 0x89, 0x03, 0xD9, 0x44, 0x78, 0x93],
    [0x3F, 0xFF, 0x9F, 0x9E, 0x39, 0x46, 0x57, 0xCA, 0x1D, 0x05],
    [0xC0, 0x01, 0xCD, 0x6B, 0xC5, 0x3A, 0x46, 0xEC, 0xDC, 0x9A],
    [0x40, 0x01, 0xB4, 0x83, 0x97, 0xE7, 0xBA, 0xE6, 0xFC, 0xE0],
];
const LOG2_Q: [[u8; 10]; 3] = [
    [0x3F, 0xFF, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    [0xC0, 0x00, 0xB8, 0x18, 0x35, 0xC3, 0xCE, 0x0A, 0x5E, 0x1D],
    [0x3F, 0xFF, 0xFA, 0x3E, 0xDF, 0x0E, 0xDD, 0xF4, 0x1A, 0x96],
];
const EXP2_P: [[u8; 10]; 4] = [
    [0xBF, 0xEE, 0xFF, 0x88, 0x90, 0xC8, 0x1B, 0x20, 0x9B, 0x79],
    [0x3F, 0xF9, 0xDA, 0x5C, 0x84, 0xEF, 0xB8, 0x13, 0x27, 0x2F],
    [0x40, 0x03, 0x97, 0xD3, 0xBA, 0xEA, 0xF8, 0x0F, 0xFD, 0x45],
    [0x40, 0x09, 0xAB, 0x86, 0x71, 0xA1, 0x95, 0xBE, 0xFF, 0x0C],
];
const EXP2_Q: [[u8; 10]; 3] = [
    [0x3F, 0xFF, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    [0x40, 0x06, 0xD5, 0x48, 0x70, 0x02, 0x98, 0x4B, 0x5A, 0xB4],
    [0x40, 0x0A, 0xF7, 0x75, 0x61, 0x2E, 0x96, 0xB7, 0x07, 0x80],
];
const SIN_P1: [[u8; 10]; 4] = [
    [0x3F, 0xFF, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    [0x40, 0x07, 0x88, 0xD8, 0xB8, 0x44, 0xA6, 0xA8, 0x5A, 0x30],
    [0x40, 0x0E, 0x8A, 0x15, 0x8A, 0x49, 0x09, 0x79, 0x23, 0x20],
    [0x40, 0x13, 0xFA, 0xA9, 0xFE, 0x26, 0xFE, 0x63, 0xF2, 0x2B],
];
const SIN_P2: [[u8; 10]; 4] = [
    [0xBF, 0xFE, 0xC2, 0x50, 0x86, 0xAE, 0x43, 0xF5, 0xCB, 0xF5],
    [0x40, 0x06, 0x9E, 0x76, 0xEC, 0x66, 0xBE, 0xE7, 0x6B, 0xA2],
    [0xC0, 0x0C, 0xAF, 0x51, 0xA1, 0xD6, 0xC4, 0xC4, 0xAA, 0x01],
    [0x40, 0x11, 0xA7, 0x1B, 0xFE, 0xC4, 0xA9, 0x97, 0xF6, 0xCE],
];
const COS_P1: [[u8; 10]; 4] = [
    [0x3F, 0xFF, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    [0x40, 0x07, 0xA6, 0xD9, 0x6A, 0x95, 0xFB, 0xDF, 0x96, 0x85],
    [0x40, 0x0E, 0xC7, 0xA7, 0xEA, 0x65, 0xE8, 0x5D, 0x15, 0x6B],
    [0x40, 0x14, 0xD2, 0x6E, 0x87, 0x1C, 0x7B, 0x17, 0x52, 0xB2],
];
const COS_P2: [[u8; 10]; 4] = [
    [0xBF, 0xFB, 0xD5, 0x7E, 0x18, 0xD7, 0xA6, 0xF6, 0xD7, 0x58],
    [0x40, 0x03, 0xE3, 0x64, 0x93, 0x7E, 0x32, 0xB3, 0xD0, 0x72],
    [0xC0, 0x0A, 0xA6, 0x2D, 0x40, 0x56, 0x58, 0x6B, 0xC0, 0x45],
    [0x40, 0x10, 0x8C, 0x49, 0xAF, 0x68, 0x52, 0x0F, 0x8C, 0x7A],
];
const TAN_P1: [[u8; 10]; 4] = [
    [0xBF, 0xFF, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    [0x40, 0x05, 0xB5, 0x13, 0x03, 0x24, 0x83, 0xC0, 0x09, 0x55],
    [0xC0, 0x09, 0xD1, 0xFF, 0xB2, 0x42, 0x57, 0x62, 0xE0, 0xCF],
    [0x40, 0x0A, 0xE1, 0x90, 0x93, 0x09, 0x93, 0x76, 0x66, 0xAB],
];
const TAN_P2: [[u8; 10]; 4] = [
    [0xBF, 0xE9, 0xB1, 0xFC, 0x33, 0x63, 0xD7, 0x9B, 0x28, 0x38],
    [0x3F, 0xFD, 0xAA, 0x9D, 0x71, 0xD8, 0x3E, 0xC7, 0x4C, 0xD1],
    [0xC0, 0x03, 0xE9, 0xCD, 0x8E, 0x24, 0xB9, 0x65, 0x7D, 0xBB],
    [0x40, 0x07, 0xF0, 0x9A, 0x36, 0x70, 0x9D, 0x4B, 0x18, 0x36],
];
const ATAN_P1: [[u8; 10]; 5] = [
    [0x3F, 0xFF, 0x98, 0xD3, 0x1E, 0xAE, 0x2A, 0xFA, 0x5D, 0xAD],
    [0x40, 0x03, 0x8F, 0x79, 0x4C, 0xD8, 0xB3, 0xCD, 0xEF, 0xD9],
    [0x40, 0x05, 0x8E, 0x37, 0xED, 0x85, 0x70, 0xB8, 0xB3, 0x68],
    [0x40, 0x05, 0xCD, 0xA4, 0xBE, 0xA1, 0xAC, 0x59, 0xF3, 0xB8],
    [0x40, 0x04, 0xC4, 0x05, 0x9C, 0x55, 0x4C, 0xF0, 0xC6, 0x56],
];
const ATAN_P2: [[u8; 10]; 5] = [
    [0x3F, 0xFF, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    [0x40, 0x02, 0xA2, 0x3B, 0x6C, 0x13, 0x1F, 0x92, 0x0E, 0x30],
    [0x40, 0x03, 0xC3, 0xC8, 0x59, 0x3D, 0xFA, 0x3A, 0x48, 0x6F],
    [0x40, 0x03, 0x82, 0xAE, 0x68, 0x38, 0xDD, 0xF5, 0xD9, 0x45],
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
];

/// The package's operands: one; a number and an integer power (`x^i`); two
/// (`x^y`); the rate and the periods (compound, annuity).
#[derive(Clone, Copy, Debug)]
pub enum Operands {
    One(Extended),
    Int(Extended, i16),
    Two(Extended, Extended),
    Three { rate: Extended, periods: Extended },
}

/// An operand's class, as the package keeps it in a register: the class
/// less 3 -- 0 infinite, 1 zero, 2 normal, 3 denormal, below 0 a NaN --
/// and the sign.
#[derive(Clone, Copy, Debug)]
struct Cls {
    k: i8,
    neg: bool,
}

fn cls(x: Extended) -> Cls {
    let c = class(x);
    Cls {
        k: c.unsigned_abs() as i8 - 3,
        neg: c < 0,
    }
}

fn neg(x: Extended) -> Extended {
    Extended {
        se: x.se ^ 0x8000,
        ..x
    }
}

fn abs(x: Extended) -> Extended {
    Extended {
        se: x.se & 0x7FFF,
        ..x
    }
}

/// The condition codes' tests the package branches by, after `FOCMP`.
fn hi(o: Order) -> bool {
    matches!(o, Order::Greater | Order::Unordered)
}
fn le(o: Order) -> bool {
    matches!(o, Order::Less | Order::Equal | Order::Unordered)
}
fn ls(o: Order) -> bool {
    matches!(o, Order::Less | Order::Equal)
}
fn ge(o: Order) -> bool {
    matches!(o, Order::Greater | Order::Equal)
}
fn lt(o: Order) -> bool {
    matches!(o, Order::Less | Order::Unordered)
}

/// The package at work: the environment its `FP68K` calls share.
struct Elems {
    env: Env,
}

/// `_Elems68K`: the operation, its operands, the caller's environment
/// (its exceptions added to); the destination's new value.
pub fn elems(op: u16, operands: Operands, env: &mut Env) -> Extended {
    let mut e = Elems { env: *env };
    let r = e.call(op, operands);
    *env = e.env;
    r
}

impl Elems {
    // `FP68K`'s operations, the source converted to extended as `FP68K`
    // converts it.
    fn src(&mut self, s: Extended) -> Extended {
        to_extended(Format::Extended, &s.to_bytes(), &mut self.env)
    }
    fn op(&mut self, op: Op, d: Extended, s: Extended) -> Extended {
        let s = self.src(s);
        arith(op, d, s, &mut self.env)
    }
    fn add(&mut self, d: Extended, s: Extended) -> Extended {
        self.op(Op::Add, d, s)
    }
    fn sub(&mut self, d: Extended, s: Extended) -> Extended {
        self.op(Op::Sub, d, s)
    }
    fn mul(&mut self, d: Extended, s: Extended) -> Extended {
        self.op(Op::Mul, d, s)
    }
    fn div(&mut self, d: Extended, s: Extended) -> Extended {
        self.op(Op::Div, d, s)
    }
    fn cmp(&mut self, d: Extended, s: Extended) -> Order {
        let s = self.src(s);
        compare(d, s)
    }
    fn rem(&mut self, d: Extended, s: Extended) -> (Extended, i16) {
        let s = self.src(s);
        let (r, q) = rem(d, s, &mut self.env);
        (r, q.unwrap_or(0))
    }
    fn rint(&mut self, x: Extended) -> Extended {
        integral(x, false, &mut self.env)
    }
    fn int_of(&mut self, x: Extended) -> i16 {
        let b = from_extended(Format::Int, x, &mut self.env);
        i16::from_be_bytes([b[0], b[1]])
    }
    fn extended_of(&mut self, i: i16) -> Extended {
        to_extended(Format::Int, &i.to_be_bytes(), &mut self.env)
    }
    fn raise(&mut self, f: u16) {
        self.env.raise(f);
    }
    fn clear(&mut self, f: u16) {
        self.env.0 &= !f;
    }
    fn test(&self, f: u16) -> bool {
        self.env.0 & f != 0
    }
    /// A NaN of the package's, its code given, `invalid` raised.
    fn nan(&mut self, code: u8) -> Extended {
        self.raise(INVALID);
        Extended {
            se: 0x7FFF,
            m: 0x4000_0000_0000_0000 | u64::from(code) << 48,
        }
    }

    /// A polynomial's value by Horner's rule: its first coefficient, then
    /// each time the value times `z` and the next coefficient added.
    fn poly(&mut self, table: &[[u8; 10]], z: Extended) -> Extended {
        let mut r = self.src(x(table[0]));
        for c in &table[1..] {
            r = self.mul(r, z);
            r = self.add(r, x(*c));
        }
        r
    }

    /// `x` scaled by 2 to the extended `n`, in steps an integer holds: a
    /// first of 32767 where `n` is more, then the rest.
    fn scale(&mut self, mut v: Extended, n: Extended) -> Extended {
        let mut a = abs(n);
        let big = x(MAX_SCALE);
        if !ge(self.cmp(big, a)) {
            a = self.sub(a, big);
            v = scalb(v, if n.negative() { -32767 } else { 32767 }, &mut self.env);
        }
        let c = if ge(self.cmp(big, a)) { a } else { big };
        let mut k = self.int_of(c);
        if n.negative() {
            k = k.wrapping_neg();
        }
        scalb(v, k, &mut self.env)
    }

    /// An operation bracketed as the package brackets each call.
    fn call(&mut self, op: u16, operands: Operands) -> Extended {
        let saved = self.env;
        self.env = Env(0);
        let r = self.body(op, operands);
        let flags = self.env.0 & FLAGS;
        self.env = saved;
        self.env.raise(flags);
        r
    }

    fn unary(&mut self, op: u16, v: Extended) -> Extended {
        self.call(op, Operands::One(v))
    }

    fn body(&mut self, op: u16, operands: Operands) -> Extended {
        let (first, second, int) = match operands {
            Operands::One(v) => (v, None, 0),
            Operands::Int(v, i) => (v, None, i),
            Operands::Two(v, y) => (v, Some(y), 0),
            Operands::Three { rate, periods } => (rate, Some(periods), 0),
        };
        let d1 = cls(first);
        let d2 = second.map(cls);
        // A NaN: the second's, added to the first; the first's, quieted.
        if let (Some(y), Some(c)) = (second, d2)
            && c.k < 0
        {
            return self.add(first, y);
        }
        if d1.k < 0 {
            return self.src(first);
        }
        let d2 = d2.unwrap_or(Cls { k: 12, neg: false });
        let second = second.unwrap_or(first);
        match op & 0x00FE {
            0x00..=0x06 => self.log(op, first, d1),
            0x08 | 0x0A => self.exp(op, first, d1),
            0x0C | 0x0E => self.exp1(op, first, d1),
            0x10 => self.xpwri(first, int, d1),
            0x12 => self.xpwry(first, second, d1, d2),
            0x14 => self.compound(first, second, d1, d2),
            0x16 => self.annuity(first, second, d1, d2),
            0x18 | 0x1A => self.sin_cos(op == COS, first, d1),
            0x1C => self.tan(first, d1),
            0x1E => self.atan(first, d1),
            0x20 => self.random(first),
            _ => first,
        }
    }

    // The logarithms: ln, log2, ln(1+x), log2(1+x).
    fn log(&mut self, op: u16, mut v: Extended, d1: Cls) -> Extended {
        let k = d1.k - 1;
        if k < 0 {
            return if d1.neg { self.nan(NAN_LOG) } else { x(INF) };
        }
        let general = if op & 4 == 0 {
            if k == 0 {
                self.raise(DIV_BY_ZERO);
                return x(MINUS_INF);
            }
            if d1.neg {
                return self.nan(NAN_LOG);
            }
            true
        } else {
            if k == 0 {
                return v;
            }
            let o = self.cmp(x(MINUS_ONE), v);
            if hi(o) {
                return self.nan(NAN_LOG);
            }
            if o != Order::Less {
                self.raise(DIV_BY_ZERO);
                return x(MINUS_INF);
            }
            let t = v;
            v = self.add(v, x(ONE));
            let near = !le(self.cmp(v, x(SQRT_HALF))) && !ls(self.cmp(x(SQRT2), v));
            if near {
                v = self.log2_1p(t);
            }
            !near
        };
        if general {
            // The exponent taken out, the rest in [sqrt(1/2), sqrt(2)].
            let mut t = logb(v, &mut self.env);
            t = neg(t);
            v = self.scale(v, t);
            t = neg(t);
            if !le(self.cmp(v, x(SQRT2))) {
                t = self.add(t, x(ONE));
                v = self.div(v, x(TWO));
            }
            v = self.sub(v, x(ONE));
            v = self.log2_1p(v);
            v = self.add(v, t);
        }
        if op & 2 == 0 {
            v = self.mul(v, x(LN2));
        }
        v
    }

    /// log2(1+x) near 0: s = x/(x+2), s P(s^2) / Q(s^2).
    fn log2_1p(&mut self, mut v: Extended) -> Extended {
        let c = class(v).unsigned_abs();
        if c == 4 {
            return v;
        }
        if c != 5 {
            self.raise(UNDERFLOW);
            v = self.div(v, x(LN2));
            self.raise(INEXACT);
            return v;
        }
        let mut s = v;
        v = self.add(v, x(TWO));
        s = self.div(s, v);
        let u = s;
        let z = self.mul(s, s);
        v = self.poly(&LOG2_P, z);
        v = self.mul(v, u);
        let q = self.poly(&LOG2_Q, z);
        self.clear(UNDERFLOW);
        v = self.div(v, q);
        self.raise(INEXACT);
        v
    }

    /// 2^x and e^x reduced: x less its nearest integer; e's by `rem` with
    /// ln 2, then in units of ln 2.
    fn reduce2(&mut self, v: Extended) -> (Extended, Extended) {
        let n = self.rint(v);
        self.clear(INEXACT);
        (self.sub(v, n), n)
    }
    fn reduce_e(&mut self, v: Extended) -> (Extended, Extended) {
        let mut n = v;
        let (mut r, _) = self.rem(v, x(LN2));
        n = self.sub(n, r);
        n = self.div(n, x(LN2));
        n = self.rint(n);
        r = self.div(r, x(LN2));
        self.clear(INEXACT);
        (r, n)
    }

    /// 2^x - 1 for |x| <= 1/2: A = x P(x^2), 2A / (Q(x^2) - A).
    fn exp2m1(&mut self, mut v: Extended) -> Extended {
        if self.cmp(v, x(ZERO)) == Order::Equal {
            return v;
        }
        let z = self.mul(v, v);
        let p = self.poly(&EXP2_P, z);
        v = self.mul(v, p);
        let mut q = self.poly(&EXP2_Q, z);
        q = self.sub(q, v);
        v = self.mul(v, x(TWO));
        v = self.div(v, q);
        self.raise(INEXACT);
        self.clear(UNDERFLOW);
        v
    }

    // e^x and 2^x.
    fn exp(&mut self, op: u16, v: Extended, d1: Cls) -> Extended {
        let k = d1.k - 1;
        if k == 0 {
            return x(ONE);
        }
        if k < 0 {
            return if d1.neg { x(ZERO) } else { v };
        }
        let (r, n) = if op & 2 != 0 {
            self.reduce2(v)
        } else {
            let rn = self.reduce_e(v);
            if self.test(OVERFLOW) {
                self.raise(INEXACT);
                if !d1.neg {
                    return x(INF);
                }
                self.clear(OVERFLOW);
                self.raise(UNDERFLOW);
                return x(ZERO);
            }
            rn
        };
        let mut v = self.exp2m1(r);
        v = self.add(v, x(ONE));
        self.scale(v, n)
    }

    // e^x - 1 and 2^x - 1.
    fn exp1(&mut self, op: u16, mut v: Extended, d1: Cls) -> Extended {
        let k = d1.k - 1;
        if k == 0 {
            return v;
        }
        if k < 0 {
            return if d1.neg { x(MINUS_ONE) } else { v };
        }
        let denormal = k - 1 != 0;
        let (r, n) = if op & 2 != 0 {
            if denormal {
                v = self.mul(v, x(LN2));
                self.raise(UNDERFLOW);
                self.raise(INEXACT);
                return v;
            }
            self.reduce2(v)
        } else {
            if denormal {
                self.raise(UNDERFLOW);
                self.raise(INEXACT);
                return v;
            }
            let rn = self.reduce_e(v);
            if self.test(OVERFLOW) {
                self.raise(INEXACT);
                if !d1.neg {
                    return x(INF);
                }
                self.clear(OVERFLOW);
                return x(MINUS_ONE);
            }
            rn
        };
        let mut v = self.exp2m1(r);
        if self.cmp(n, x(ZERO)) == Order::Equal {
            return v;
        }
        v = self.add(v, x(ONE));
        v = self.scale(v, n);
        v = self.sub(v, x(ONE));
        self.clear(UNDERFLOW);
        v
    }

    /// x to a power by squaring: the product of the squares the power's
    /// bits choose; and `x` squared as far as the bits go.
    fn power_loop(&mut self, mut v: Extended, mut n: u32) -> Extended {
        let mut r = x(ONE);
        loop {
            let bit = n & 1 != 0;
            n >>= 1;
            if bit {
                r = self.mul(r, v);
            }
            if n == 0 {
                return r;
            }
            v = self.mul(v, v);
        }
    }

    /// x^i for |i| <= 255: by squaring; a negative power 1 over it -- or,
    /// where that overflowed or underflowed, (1/x) to the power.
    fn int_power(&mut self, v: Extended, i: i16) -> Extended {
        let n = u32::from(i.unsigned_abs());
        let r = self.power_loop(v, n);
        if i >= 0 {
            return r;
        }
        if self.test(UNDERFLOW) || self.test(OVERFLOW) {
            self.clear(OVERFLOW);
            self.clear(UNDERFLOW);
            let inv = self.div(x(ONE), v);
            return self.power_loop(inv, n);
        }
        self.div(x(ONE), r)
    }

    /// x^y as 2^(y log2 x), each by the package again.
    fn general_power(&mut self, v: Extended, y: Extended) -> Extended {
        let mut t = self.unary(LOG2, v);
        t = self.mul(t, y);
        self.unary(EXP2, t)
    }

    fn xpwri(&mut self, mut v: Extended, i: i16, d1: Cls) -> Extended {
        if i == 0 {
            return x(ONE);
        }
        let k = d1.k - 1;
        if k <= 0 {
            if i & 1 == 0 {
                v = abs(v);
            }
            if i > 0 {
                return v;
            }
            if k < 0 {
                return if v.negative() { x(MINUS_ZERO) } else { x(ZERO) };
            }
            self.raise(DIV_BY_ZERO);
            return if v.negative() { x(MINUS_INF) } else { x(INF) };
        }
        if i.unsigned_abs() <= 255 {
            return self.int_power(v, i);
        }
        let negative = v.negative();
        v = abs(v);
        let y = self.extended_of(i);
        v = self.general_power(v, y);
        if negative && i & 1 != 0 {
            v.se |= 0x8000;
        }
        v
    }

    /// The NaN a power gives: inexact cleared first.
    fn power_nan(&mut self) -> Extended {
        self.clear(INEXACT);
        self.nan(NAN_POWER)
    }

    fn xpwry(&mut self, v: Extended, y: Extended, d1: Cls, d2: Cls) -> Extended {
        if !d1.neg {
            return self.positive_power(v, y, d1, d2);
        }
        // A negative x: y must be an integer; its oddness the sign.
        if d2.k == 0 {
            return self.power_nan();
        }
        let mut t = self.rint(y);
        if self.test(INEXACT) {
            return self.power_nan();
        }
        t = self.div(t, x(TWO));
        let _ = self.rint(t);
        let odd = self.test(INEXACT);
        self.clear(INEXACT);
        let r = self.positive_power(abs(v), y, d1, d2);
        if odd { neg(r) } else { r }
    }

    fn positive_power(&mut self, v: Extended, y: Extended, d1: Cls, d2: Cls) -> Extended {
        let k1 = d1.k - 1;
        let k2 = d2.k - 1;
        if k1 == 0 {
            if k2 == 0 {
                return self.power_nan();
            }
            if !d2.neg {
                return x(ZERO);
            }
            self.raise(DIV_BY_ZERO);
            return x(INF);
        }
        if k1 < 0 {
            if k2 == 0 {
                return self.power_nan();
            }
        } else if k2 < 0 && self.cmp(v, x(ONE)) == Order::Equal {
            return self.power_nan();
        }
        let i = self.int_of(y);
        let invalid = self.test(INVALID);
        self.clear(INVALID);
        let inexact = self.test(INEXACT);
        if !invalid && !inexact && i.unsigned_abs() <= 255 {
            return self.int_power(v, i);
        }
        self.clear(INEXACT);
        let r = self.general_power(v, y);
        if k2 < 0 {
            self.clear(INEXACT);
        }
        r
    }

    // compound(r, n) = (1 + r)^n.
    fn compound(&mut self, r: Extended, n: Extended, d1: Cls, d2: Cls) -> Extended {
        let o = self.cmp(r, x(MINUS_ONE));
        if lt(o) {
            return self.nan(NAN_FINANCIAL);
        }
        let k2 = d2.k - 1;
        if o == Order::Equal {
            if k2 == 0 {
                return x(ONE);
            }
            if n.negative() {
                self.raise(DIV_BY_ZERO);
                return x(INF);
            }
            return x(ZERO);
        }
        if k2 == 0 {
            return x(ONE);
        }
        if k2 < 0 {
            if d1.k - 1 == 0 {
                return self.nan(NAN_FINANCIAL);
            }
            return if d1.neg == d2.neg { x(INF) } else { x(ZERO) };
        }
        let mut t = r;
        let f = if t.se & 0x7FFF < 0x3F7F {
            t = self.mul(t, n);
            EXP
        } else {
            t = self.unary(LOG21, t);
            t = self.mul(t, n);
            EXP2
        };
        self.clear(UNDERFLOW);
        self.unary(f, t)
    }

    // annuity(r, n) = (1 - (1 + r)^-n) / r.
    fn annuity(&mut self, r: Extended, n: Extended, d1: Cls, d2: Cls) -> Extended {
        let o = self.cmp(r, x(MINUS_ONE));
        if lt(o) {
            return self.nan(NAN_FINANCIAL);
        }
        let k2 = d2.k - 1;
        if o == Order::Equal {
            if k2 == 0 {
                return x(ZERO);
            }
            if !d2.neg {
                self.raise(DIV_BY_ZERO);
                return x(INF);
            }
            return x(MINUS_ONE);
        }
        if k2 == 0 {
            return x(ZERO);
        }
        let k1 = d1.k - 1;
        if k1 == 0 {
            return n;
        }
        if k1 < 0 {
            if !d2.neg {
                return x(ZERO);
            }
            return match self.cmp(n, x(MINUS_ONE)) {
                Order::Equal => x(MINUS_ONE),
                Order::Greater => x(MINUS_ZERO),
                _ => x(MINUS_INF),
            };
        }
        if k2 < 0 {
            if d1.neg != d2.neg {
                return n;
            }
            return self.div(x(ONE), r);
        }
        let mut t = r;
        if t.se & 0x7FFF >= 0x3F7F {
            t = self.unary(LOG21, t);
            t = self.mul(t, n);
            t = neg(t);
            if t.se as i16 >= 0x4007 && r.se as i16 >= 0x407F {
                // A huge rate: -(r^-(n+1)), no division.
                let mut t = self.unary(LOG2, r);
                let u = self.add(n, x(ONE));
                t = self.mul(t, u);
                t = neg(t);
                t = self.unary(EXP2, t);
                t = neg(t);
                return self.annuity_flags(t);
            }
            t = self.unary(EXP21, t);
        } else {
            t = self.mul(t, n);
            t = neg(t);
            t = self.unary(EXP1, t);
        }
        t = neg(t);
        t = self.div(t, r);
        self.annuity_flags(t)
    }

    /// Overflow and underflow as the result says, not as computing it did.
    fn annuity_flags(&mut self, t: Extended) -> Extended {
        self.clear(UNDERFLOW);
        self.clear(OVERFLOW);
        match class(t).unsigned_abs() {
            3 => self.raise(OVERFLOW),
            5 => {}
            _ => self.raise(UNDERFLOW),
        }
        t
    }

    /// The trig functions' end: inexact; underflow only for a denormal.
    fn trig_exit(&mut self, v: Extended) -> Extended {
        self.clear(UNDERFLOW);
        self.raise(INEXACT);
        if class(v).unsigned_abs() == 6 {
            self.raise(UNDERFLOW);
        }
        v
    }

    /// The kernels' rational function of x^2: P2/P1, and x^2.
    fn rational(&mut self, p1: &[[u8; 10]], p2: &[[u8; 10]], v: Extended) -> (Extended, Extended) {
        let z = self.mul(v, v);
        let a = self.poly(p1, z);
        let b = self.poly(p2, z);
        (self.div(b, a), z)
    }

    fn sin_kernel(&mut self, v: Extended) -> Extended {
        let (mut r, mut z) = self.rational(&SIN_P1, &SIN_P2, v);
        z = self.mul(z, v);
        r = self.mul(r, z);
        self.sub(v, r)
    }

    fn cos_kernel(&mut self, mut v: Extended) -> Extended {
        let (mut r, mut z) = self.rational(&COS_P1, &COS_P2, v);
        r = self.mul(r, z);
        r = self.mul(r, z);
        if self.cmp(z, x(QUARTER)) != Order::Greater {
            z = self.mul(z, x(HALF));
            r = self.sub(r, z);
            return self.add(r, x(ONE));
        }
        v = abs(v);
        v = self.sub(v, x(HALF));
        let mut h = v;
        h = self.mul(h, x(HALF));
        v = self.mul(v, h);
        v = self.sub(v, r);
        v = self.add(v, h);
        v = neg(v);
        self.add(v, x(SEVEN_EIGHTHS))
    }

    fn sin_cos(&mut self, cos: bool, mut v: Extended, d1: Cls) -> Extended {
        let k = d1.k - 1;
        if k == 0 {
            return if cos { x(ONE) } else { v };
        }
        if k < 0 {
            return self.nan(NAN_TRIG);
        }
        let (r, q) = self.rem(v, x(HALF_PI));
        let quadrant = i16::from(cos).wrapping_add(q);
        v = if quadrant & 1 == 0 {
            self.sin_kernel(r)
        } else {
            self.cos_kernel(r)
        };
        if quadrant & 3 >= 2 {
            v = neg(v);
        }
        self.trig_exit(v)
    }

    fn tan_kernel(&mut self, v: Extended) -> Extended {
        let (mut r, mut z) = self.rational(&TAN_P1, &TAN_P2, v);
        r = self.mul(r, z);
        let mut u = self.mul(v, z);
        r = self.mul(r, u);
        if self.cmp(z, x(QUARTER)) == Order::Greater {
            let mut w = self.sub(v, x(THREE_QUARTERS));
            w = self.div(w, x(THREE));
            w = self.mul(w, z);
            w = self.add(w, r);
            z = self.mul(z, x(QUARTER));
            w = self.add(w, z);
            return self.add(v, w);
        }
        u = self.div(u, x(THREE));
        r = self.add(r, u);
        self.add(v, r)
    }

    fn tan(&mut self, v: Extended, d1: Cls) -> Extended {
        let k = d1.k - 1;
        if k < 0 {
            return self.nan(NAN_TRIG);
        }
        if k == 0 {
            return v;
        }
        let (r, q) = self.rem(v, x(HALF_PI));
        let mut v = self.tan_kernel(r);
        if q & 1 != 0 {
            let t = neg(v);
            v = self.div(x(ONE), t);
            if self.test(DIV_BY_ZERO) {
                v = neg(v);
            }
        }
        self.trig_exit(v)
    }

    fn atan(&mut self, v: Extended, d1: Cls) -> Extended {
        let k = d1.k - 1;
        if k < 0 {
            let mut r = x(HALF_PI);
            if d1.neg {
                r.se |= 0x8000;
            }
            return r;
        }
        if k == 0 {
            return v;
        }
        let mut r = self.atan_kernel(abs(v));
        if d1.neg {
            r.se |= 0x8000;
        }
        self.trig_exit(r)
    }

    fn atan_kernel(&mut self, mut v: Extended) -> Extended {
        let inverted = !ls(self.cmp(v, x(ONE)));
        if inverted {
            v = self.div(x(ONE), v);
        }
        let v0 = v;
        if self.cmp(v, x(TAN_PI_12)) == Order::Greater {
            // By atan x = pi/6 + atan((x - 1/sqrt3) / (1 + x/sqrt3)).
            let mut t = self.mul(v, x(RSQRT3));
            let mut u = self.div(x(ONE), t);
            u = self.add(u, x(ONE));
            t = self.add(t, x(ONE));
            v = self.sub(v, x(RSQRT3));
            let mut w = v;
            v = self.div(v, t);
            w = self.div(w, u);
            let (r, _) = self.rational(&ATAN_P1, &ATAN_P2, v);
            v = self.mul(v, r);
            v = self.add(v, x(ATAN_OFFSET));
            v = self.add(v, w);
        } else {
            let (r, _) = self.rational(&ATAN_P1, &ATAN_P2, v);
            v = self.mul(v, r);
        }
        v = self.sub(v, v0);
        if inverted {
            self.add(v, x(HALF_PI))
        } else {
            neg(v)
        }
    }

    /// The next of Park and Miller's sequence: x times 16807, `rem`
    /// 2^31 - 1, made positive.
    fn random(&mut self, mut v: Extended) -> Extended {
        v = self.mul(v, x(MULTIPLIER));
        let (mut r, _) = self.rem(v, x(MODULUS));
        if r.negative() {
            r = self.add(r, x(MODULUS));
        }
        r
    }
}
