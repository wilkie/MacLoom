//! SANE, the Standard Apple Numerics Environment: IEEE 754 arithmetic in
//! the 80-bit extended format, as a Mac Plus's `FP68K` (`PACK 4`) computes
//! it [measured: the `sane` probe, every operation on a grid of values].
//!
//! Every result is rounded once, by `round`: to the precision the
//! environment asks (64, 53 or 24 bits, the exponent's range extended's
//! still), in its direction, with denormals and the flags IEEE 754 asks
//! for -- underflow where the result is tiny before rounding and inexact.
//! Invalid operations give a quiet NaN carrying SANE's code for what went
//! wrong (`NAN_DIV` ...) in its significand's second byte, signed as the
//! result would have been; of two NaNs the one with the larger code is
//! kept.
//!
//! SANE's extended format is not quite the 68881's or the 8087's: an
//! exponent field of 0 is worth 2^-16383, one less than a field of 1, and
//! is a normal exponent where the integer bit is set -- the least normal
//! number is 2^-16383, the least denormal 2^-16446 [measured: `sane`:
//! 1 / the largest is `0000 4000...`, without underflow; the least normal
//! and least denormal added are a tie].

// Arithmetic's own names: a, b, x, the exponent e, the significand m ...
#![allow(clippy::many_single_char_names)]

pub mod big;
pub mod decimal;
pub mod elems;

use big::Big;

/// The environment word's exception flags.
pub const INVALID: u16 = 0x0100;
pub const UNDERFLOW: u16 = 0x0200;
pub const OVERFLOW: u16 = 0x0400;
pub const DIV_BY_ZERO: u16 = 0x0800;
pub const INEXACT: u16 = 0x1000;
pub const FLAGS: u16 = 0x1F00;
/// Set where the last rounding went away from zero.
pub const LAST_ROUND: u16 = 0x0080;

/// SANE's NaN codes [documented: Apple Numerics Manual, "NaN codes"].
pub const NAN_SQRT: u8 = 1;
pub const NAN_ADD: u8 = 2;
pub const NAN_DIV: u8 = 4;
pub const NAN_MUL: u8 = 8;
pub const NAN_REM: u8 = 9;
pub const NAN_ASCBIN: u8 = 17;
pub const NAN_COMP: u8 = 20;
pub const NAN_ZERO: u8 = 21;

/// A rounding direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Round {
    Nearest,
    Up,
    Down,
    Zero,
}

/// The environment: rounding direction (bits 13-14), exception flags
/// (8-12), the last rounding (7), rounding precision (5-6), halts (0-4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Env(pub u16);

impl Env {
    pub fn round(self) -> Round {
        match self.0 >> 13 & 3 {
            0 => Round::Nearest,
            1 => Round::Up,
            2 => Round::Down,
            _ => Round::Zero,
        }
    }

    /// The significand's bits results are rounded to.
    pub fn precision(self) -> u32 {
        match self.0 >> 5 & 3 {
            1 => 53,
            2 => 24,
            _ => 64,
        }
    }

    pub fn raise(&mut self, flags: u16) {
        self.0 |= flags & FLAGS;
    }

    fn last_round(&mut self, up: bool) {
        if up {
            self.0 |= LAST_ROUND;
        } else {
            self.0 &= !LAST_ROUND;
        }
    }
}

/// An 80-bit extended number: sign and biased exponent, and the
/// significand with its integer bit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extended {
    pub se: u16,
    pub m: u64,
}

impl Extended {
    pub fn from_bytes(b: &[u8]) -> Self {
        Self {
            se: u16::from_be_bytes([b[0], b[1]]),
            m: u64::from_be_bytes(b[2..10].try_into().expect("ten bytes")),
        }
    }

    pub fn to_bytes(self) -> [u8; 10] {
        let mut out = [0; 10];
        out[..2].copy_from_slice(&self.se.to_be_bytes());
        out[2..].copy_from_slice(&self.m.to_be_bytes());
        out
    }

    pub fn negative(self) -> bool {
        self.se & 0x8000 != 0
    }

    fn with_sign(self, neg: bool) -> Self {
        Self {
            se: self.se & 0x7FFF | if neg { 0x8000 } else { 0 },
            m: self.m,
        }
    }

    pub(crate) fn nan(code: u8, neg: bool) -> Self {
        Self {
            se: 0x7FFF | if neg { 0x8000 } else { 0 },
            m: 0x4000_0000_0000_0000 | u64::from(code) << 48,
        }
    }

    fn inf(neg: bool) -> Self {
        Self { se: 0x7FFF, m: 0 }.with_sign(neg)
    }

    fn zero(neg: bool) -> Self {
        Self { se: 0, m: 0 }.with_sign(neg)
    }
}

/// A number taken apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    Zero(bool),
    Inf(bool),
    /// Its sign and its 63-bit fraction (bit 62 set where it is quiet).
    NaN(bool, u64),
    /// Sign, and `sig` x 2^`exp`, `sig`'s top bit set.
    Finite(bool, i32, u64),
}

const FRACTION: u64 = 0x7FFF_FFFF_FFFF_FFFF;
const QUIET: u64 = 0x4000_0000_0000_0000;

impl Value {
    pub fn of(x: Extended) -> Self {
        let neg = x.negative();
        let e = i32::from(x.se & 0x7FFF);
        if e == 0x7FFF {
            return if x.m & FRACTION == 0 {
                Self::Inf(neg)
            } else {
                Self::NaN(neg, x.m & FRACTION)
            };
        }
        if x.m == 0 {
            return Self::Zero(neg);
        }
        let shift = x.m.leading_zeros();
        Self::Finite(neg, e - 16383 - 63 - shift as i32, x.m << shift)
    }

    fn neg(self) -> bool {
        match self {
            Self::Zero(n) | Self::Inf(n) | Self::NaN(n, _) | Self::Finite(n, _, _) => n,
        }
    }
}

/// A destination format's significand and exponent range.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    /// Bits rounded to.
    pub p: u32,
    /// The least normal exponent and the greatest (of the leading bit).
    pub emin: i32,
    pub emax: i32,
    /// The least significant bit a denormal can have.
    pub lsb_min: i32,
}

pub const EXTENDED: Spec = Spec {
    p: 64,
    emin: -16383,
    emax: 16383,
    lsb_min: -16446,
};
pub const DOUBLE: Spec = Spec {
    p: 53,
    emin: -1022,
    emax: 1023,
    lsb_min: -1074,
};
pub const SINGLE: Spec = Spec {
    p: 24,
    emin: -126,
    emax: 127,
    lsb_min: -149,
};

/// A rounded result: zero, infinite, or `q` x 2^`lsb`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounded {
    Zero(bool),
    Inf(bool),
    Finite(bool, i32, u128),
}

fn bits(v: u128) -> u32 {
    128 - v.leading_zeros()
}

/// Whether to round a magnitude up, by direction: its last kept bit odd,
/// the next bit (`half`) and any below it (`rest`).
// IEEE 754's rounding, from its own inputs: four bits of the number.
#[allow(clippy::fn_params_excessive_bools)]
fn round_up(mode: Round, neg: bool, odd: bool, half: bool, rest: bool) -> bool {
    match mode {
        Round::Nearest => half && (rest || odd),
        Round::Up => !neg && (half || rest),
        Round::Down => neg && (half || rest),
        Round::Zero => false,
    }
}

/// `sig` x 2^`exp` cut at bit `lsb`: the part kept, the next bit, and
/// whether any below it were set.
fn cut(sig: u128, exp: i32, lsb: i32) -> (u128, bool, bool) {
    let shift = lsb - exp;
    if shift <= 0 {
        return (sig << (-shift) as u32, false, false);
    }
    let shift = shift as u32;
    if shift > 128 {
        return (0, false, sig != 0);
    }
    let half = sig >> (shift - 1) & 1 != 0;
    let rest = shift > 1 && (shift > 128 || sig & ((1u128 << (shift - 1)) - 1) != 0);
    let kept = if shift == 128 { 0 } else { sig >> shift };
    (kept, half, rest)
}

/// `sig` x 2^`exp` (with `sticky`: a little more than that) rounded to
/// `spec` by the environment, its flags raised.
pub fn round(neg: bool, exp: i32, sig: u128, sticky: bool, spec: Spec, env: &mut Env) -> Rounded {
    if sig == 0 {
        if sticky {
            // Below anything the format holds.
            return round(neg, spec.lsb_min - 2, 1, true, spec, env);
        }
        return Rounded::Zero(neg);
    }
    let lead = exp + bits(sig) as i32 - 1;
    let mut lsb = (lead - (spec.p as i32 - 1)).max(spec.lsb_min);
    let (mut q, half, rest) = cut(sig, exp, lsb);
    let rest = rest || sticky;
    let inexact = half || rest;
    let up = round_up(env.round(), neg, q & 1 != 0, half, rest);
    if up {
        q += 1;
        if bits(q) > spec.p {
            q >>= 1;
            lsb += 1;
        }
    }
    let tiny = lead < spec.emin;
    if inexact {
        env.raise(INEXACT);
        env.last_round(up);
        if tiny {
            env.raise(UNDERFLOW);
        }
    }
    if q == 0 {
        return Rounded::Zero(neg);
    }
    if lsb + bits(q) as i32 - 1 > spec.emax {
        // The last rounding's bit is the significand's, as it was.
        env.raise(OVERFLOW | INEXACT);
        let to_inf = match env.round() {
            Round::Nearest => true,
            Round::Zero => false,
            Round::Up => !neg,
            Round::Down => neg,
        };
        if to_inf {
            return Rounded::Inf(neg);
        }
        let max = (1u128 << spec.p) - 1;
        return Rounded::Finite(neg, spec.emax - (spec.p as i32 - 1), max);
    }
    Rounded::Finite(neg, lsb, q)
}

/// A rounded result in the extended format.
pub fn pack(r: Rounded) -> Extended {
    match r {
        Rounded::Zero(neg) => Extended::zero(neg),
        Rounded::Inf(neg) => Extended::inf(neg),
        Rounded::Finite(neg, lsb, q) => {
            let lead = lsb + bits(q) as i32 - 1;
            let biased = lead + 16383;
            if biased >= 0 {
                Extended {
                    se: biased as u16,
                    m: (q << (64 - bits(q))) as u64,
                }
                .with_sign(neg)
            } else {
                Extended {
                    se: 0,
                    m: (q << (lsb - EXTENDED.lsb_min) as u32) as u64,
                }
                .with_sign(neg)
            }
        }
    }
}

/// The environment's precision: the whole of a format -- its significand
/// and its exponent's range, denormals and all -- the result kept in the
/// extended format [measured: `sane` `round`: the largest added to itself
/// rounding down, in double precision, is the largest double; a tiny
/// product rounding up, double's least denormal, 2^-1074].
pub(crate) fn spec_of(env: Env) -> Spec {
    match env.precision() {
        53 => DOUBLE,
        24 => SINGLE,
        _ => EXTENDED,
    }
}

fn rounded(neg: bool, exp: i32, sig: u128, sticky: bool, env: &mut Env) -> Extended {
    pack(round(neg, exp, sig, sticky, spec_of(*env), env))
}

/// A NaN operand's result: quieted, invalid where it was signaling.
fn quieted(neg: bool, f: u64, env: &mut Env) -> Extended {
    if f & QUIET == 0 {
        env.raise(INVALID);
    }
    Extended {
        se: 0x7FFF,
        m: f | QUIET,
    }
    .with_sign(neg)
}

fn nan_code(f: u64) -> u8 {
    (f >> 48) as u8
}

/// The result where an operand is a NaN: the one with the larger code,
/// the destination's where they tie.
fn nans(dst: Value, src: Value, env: &mut Env) -> Option<Extended> {
    match (dst, src) {
        (Value::NaN(nd, fd), Value::NaN(ns, fs)) => {
            if fd & QUIET == 0 || fs & QUIET == 0 {
                env.raise(INVALID);
            }
            Some(if nan_code(fs) > nan_code(fd) {
                quieted(ns, fs | QUIET, env)
            } else {
                quieted(nd, fd | QUIET, env)
            })
        }
        (Value::NaN(n, f), _) | (_, Value::NaN(n, f)) => Some(quieted(n, f, env)),
        _ => None,
    }
}

fn invalid(code: u8, neg: bool, env: &mut Env) -> Extended {
    env.raise(INVALID);
    Extended::nan(code, neg)
}

/// The binary operations: `dst := dst op src`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

pub fn arith(op: Op, dst: Extended, src: Extended, env: &mut Env) -> Extended {
    let (a, mut b) = (Value::of(dst), Value::of(src));
    if let Some(n) = nans(a, b, env) {
        return n;
    }
    if op == Op::Sub {
        b = match b {
            Value::Zero(n) => Value::Zero(!n),
            Value::Inf(n) => Value::Inf(!n),
            Value::Finite(n, e, s) => Value::Finite(!n, e, s),
            v @ Value::NaN(..) => v,
        };
    }
    match op {
        Op::Add | Op::Sub => add(a, b, env),
        Op::Mul => mul(a, b, env),
        Op::Div => div(a, b, env),
    }
}

fn add(a: Value, b: Value, env: &mut Env) -> Extended {
    match (a, b) {
        (Value::Inf(x), Value::Inf(y)) if x != y => invalid(NAN_ADD, y, env),
        (Value::Inf(x), _) | (_, Value::Inf(x)) => Extended::inf(x),
        (Value::Zero(x), Value::Zero(y)) => Extended::zero(if x == y {
            x
        } else {
            env.round() == Round::Down
        }),
        (Value::Zero(_), Value::Finite(n, e, s)) | (Value::Finite(n, e, s), Value::Zero(_)) => {
            rounded(n, e, u128::from(s), false, env)
        }
        (Value::Finite(na, ea, ma), Value::Finite(nb, eb, mb)) => {
            let ((na, ea, ma), (nb, eb, mb)) = if ea >= eb {
                ((na, ea, ma), (nb, eb, mb))
            } else {
                ((nb, eb, mb), (na, ea, ma))
            };
            let sa = u128::from(ma) << 62;
            let d = (ea - eb) as u32;
            let (sb, sticky) = if d >= 126 {
                (0, true)
            } else {
                let full = u128::from(mb) << 62;
                (full >> d, d > 0 && full & ((1u128 << d) - 1) != 0)
            };
            let exp = ea - 62;
            if na == nb {
                return rounded(na, exp, sa + sb, sticky, env);
            }
            let (neg, sig) = if sa > sb || (sa == sb && sticky) {
                (na, sa - sb - u128::from(sticky))
            } else {
                (nb, sb - sa)
            };
            if sig == 0 && !sticky {
                return Extended::zero(env.round() == Round::Down);
            }
            rounded(neg, exp, sig, sticky, env)
        }
        _ => unreachable!("NaNs are taken first"),
    }
}

fn mul(a: Value, b: Value, env: &mut Env) -> Extended {
    let neg = a.neg() != b.neg();
    match (a, b) {
        (Value::Inf(_), Value::Zero(_)) | (Value::Zero(_), Value::Inf(_)) => {
            invalid(NAN_MUL, neg, env)
        }
        (Value::Inf(_), _) | (_, Value::Inf(_)) => Extended::inf(neg),
        (Value::Zero(_), _) | (_, Value::Zero(_)) => Extended::zero(neg),
        (Value::Finite(_, ea, ma), Value::Finite(_, eb, mb)) => {
            rounded(neg, ea + eb, u128::from(ma) * u128::from(mb), false, env)
        }
        _ => unreachable!("NaNs are taken first"),
    }
}

fn div(a: Value, b: Value, env: &mut Env) -> Extended {
    let neg = a.neg() != b.neg();
    match (a, b) {
        (Value::Inf(_), Value::Inf(_)) | (Value::Zero(_), Value::Zero(_)) => {
            invalid(NAN_DIV, neg, env)
        }
        (Value::Inf(_), _) => Extended::inf(neg),
        (_, Value::Inf(_)) | (Value::Zero(_), _) => Extended::zero(neg),
        (_, Value::Zero(_)) => {
            env.raise(DIV_BY_ZERO);
            Extended::inf(neg)
        }
        (Value::Finite(_, ea, ma), Value::Finite(_, eb, mb)) => {
            let (mb, mut r) = (u128::from(mb), u128::from(ma));
            let mut q = r / mb;
            r %= mb;
            for _ in 0..66 {
                r <<= 1;
                q <<= 1;
                if r >= mb {
                    r -= mb;
                    q |= 1;
                }
            }
            rounded(neg, ea - eb - 66, q, r != 0, env)
        }
        _ => unreachable!("NaNs are taken first"),
    }
}

/// `dst rem src`, IEEE's remainder, exact; and the low seven bits of the
/// quotient, signed, which SANE gives in D0.
///
/// `None` for the quotient where an operand was a NaN: D0 is left as it
/// was [measured: `sane` `bin:rem`].
pub fn rem(dst: Extended, src: Extended, env: &mut Env) -> (Extended, Option<i16>) {
    let (a, b) = (Value::of(dst), Value::of(src));
    if let Some(n) = nans(a, b, env) {
        return (n, None);
    }
    let (x, q) = match (a, b) {
        (Value::Inf(_), _) | (_, Value::Zero(_)) => (invalid(NAN_REM, a.neg(), env), 0),
        (Value::Zero(_), _) => (dst, 0),
        // Kept, but normalized [measured: an unnormal's remainder by
        // infinity].
        (Value::Finite(n, e, m), Value::Inf(_)) => (
            pack(round(n, e, u128::from(m), false, EXTENDED, &mut Env(0))),
            0,
        ),
        (Value::Finite(nx, ex, mx), Value::Finite(ny, ey, my)) => {
            let (x, y, base) = if ex >= ey {
                (
                    Big::from_u128(u128::from(mx)).shl((ex - ey) as u32),
                    Big::from_u128(u128::from(my)),
                    ey,
                )
            } else {
                (
                    Big::from_u128(u128::from(mx)),
                    Big::from_u128(u128::from(my)).shl((ey - ex) as u32),
                    ex,
                )
            };
            let (q, r) = x.divmod(&y);
            let mut quotient = (q.low_u128() & 0x7F) as i16;
            let twice = r.shl(1);
            let (r, neg) = if twice > y || (twice == y && q.bit(0)) {
                quotient = (quotient + 1) & 0x7F;
                (y.sub(&r), !nx)
            } else {
                (r, nx)
            };
            if nx != ny {
                quotient = -quotient;
            }
            if r.is_zero() {
                return (Extended::zero(nx), Some(quotient));
            }
            let shift = r.bits().saturating_sub(64);
            let (top, _) = r.shr(shift);
            (
                rounded(neg, base + shift as i32, top.low_u128(), false, env),
                quotient,
            )
        }
        _ => unreachable!("NaNs are taken first"),
    };
    (x, Some(q))
}

/// The square root.
pub fn sqrt(x: Extended, env: &mut Env) -> Extended {
    match Value::of(x) {
        Value::NaN(n, f) => quieted(n, f, env),
        Value::Zero(_) | Value::Inf(false) => x,
        Value::Inf(true) | Value::Finite(true, _, _) => invalid(NAN_SQRT, true, env),
        Value::Finite(false, e, m) => {
            let s = if (e - 70) % 2 == 0 { 70 } else { 71 };
            let (root, exact) = Big::from_u128(u128::from(m)).shl(s).isqrt();
            rounded(false, (e - s as i32) / 2, root.low_u128(), !exact, env)
        }
    }
}

/// Rounded to an integral value: by the environment's direction, or
/// toward zero (`truncate`).
pub fn integral(x: Extended, truncate: bool, env: &mut Env) -> Extended {
    match Value::of(x) {
        Value::NaN(n, f) => quieted(n, f, env),
        Value::Finite(neg, e, m) if e < 0 => {
            let mode = if truncate { Round::Zero } else { env.round() };
            let (q, half, rest) = cut(u128::from(m), e, 0);
            let up = round_up(mode, neg, q & 1 != 0, half, rest);
            if half || rest {
                env.raise(INEXACT);
                env.last_round(up);
            }
            let q = q + u128::from(up);
            if q == 0 {
                Extended::zero(neg)
            } else {
                pack(Rounded::Finite(neg, 0, q))
            }
        }
        _ => x,
    }
}

/// The binary exponent, as an integral value.
pub fn logb(x: Extended, env: &mut Env) -> Extended {
    match Value::of(x) {
        Value::NaN(n, f) => quieted(n, f, env),
        Value::Zero(_) => {
            env.raise(DIV_BY_ZERO);
            Extended::inf(true)
        }
        Value::Inf(_) => Extended::inf(false),
        Value::Finite(_, e, _) => {
            let lead = e + 63;
            if lead == 0 {
                Extended::zero(false)
            } else {
                pack(Rounded::Finite(
                    lead < 0,
                    0,
                    u128::from(lead.unsigned_abs()),
                ))
            }
        }
    }
}

/// `x` x 2^`n`.
pub fn scalb(x: Extended, n: i16, env: &mut Env) -> Extended {
    match Value::of(x) {
        Value::NaN(neg, f) => quieted(neg, f, env),
        Value::Finite(neg, e, m) => rounded(neg, e + i32::from(n), u128::from(m), false, env),
        _ => x,
    }
}

/// `x` moved one step toward `toward`, in the extended format.
pub fn next_after(x: Extended, toward: Extended, env: &mut Env) -> Extended {
    let (a, b) = (Value::of(x), Value::of(toward));
    if let Some(n) = nans(b, a, env) {
        return n;
    }
    let order = compare(x, toward);
    if order == Order::Equal {
        return x;
    }
    let up = order == Order::Less;
    let result = if let Value::Zero(_) = a {
        Extended { se: 0, m: 1 }.with_sign(!up)
    } else {
        let neg = x.negative();
        let away = up != neg;
        let (mut e, mut m) = (x.se & 0x7FFF, x.m);
        if e == 0x7FFF {
            // Infinity, toward the finite: the largest.
            e = 0x7FFE;
            m = u64::MAX;
        } else if away {
            if m == u64::MAX {
                m = 0x8000_0000_0000_0000;
                e += 1;
                if e == 0x7FFF {
                    m = 0;
                }
            } else {
                m += 1;
            }
        } else {
            // Down by one, and where the integer bit clears with an
            // exponent to spare, the exponent one less and the bit set
            // again: the step itself for a normal number, and for an
            // unnormal what SANE gives [measured: `4000 4000...` stepped
            // down is `3FFF BFFF...`].
            m -= 1;
            if m >> 63 == 0 && e > 0 {
                e -= 1;
                m |= 1 << 63;
            }
        }
        Extended { se: e, m }.with_sign(neg)
    };
    match Value::of(result) {
        Value::Inf(_) => env.raise(OVERFLOW | INEXACT),
        Value::Zero(_) => env.raise(UNDERFLOW | INEXACT),
        // Its integer bit clear, a denormal -- or an unnormal, stepped up
        // from one [measured].
        Value::Finite(..) if result.m >> 63 == 0 => env.raise(UNDERFLOW | INEXACT),
        _ => {}
    }
    result
}

/// How two numbers compare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Less,
    Equal,
    Greater,
    Unordered,
}

pub fn compare(a: Extended, b: Extended) -> Order {
    let key = |v: Value| -> Option<(i32, i64, u64)> {
        // Sign, then exponent and significand, as one ordering.
        match v {
            Value::NaN(..) => None,
            Value::Zero(_) => Some((0, 0, 0)),
            Value::Inf(n) => Some((if n { -1 } else { 1 }, i64::MAX, u64::MAX)),
            Value::Finite(n, e, m) => Some((if n { -1 } else { 1 }, i64::from(e) + 64, m)),
        }
    };
    let (Some(x), Some(y)) = (key(Value::of(a)), key(Value::of(b))) else {
        return Order::Unordered;
    };
    let ord = x.0.cmp(&y.0).then_with(|| {
        let mag = (x.1, x.2).cmp(&(y.1, y.2));
        if x.0 < 0 { mag.reverse() } else { mag }
    });
    match ord {
        std::cmp::Ordering::Less => Order::Less,
        std::cmp::Ordering::Equal => Order::Equal,
        std::cmp::Ordering::Greater => Order::Greater,
    }
}

/// `FOCLASS`: 1 signaling NaN, 2 quiet NaN, 3 infinite, 4 zero, 5 normal,
/// 6 denormal; negative for a negative number.
pub fn class(x: Extended) -> i16 {
    let c = match Value::of(x) {
        Value::NaN(_, f) if f & QUIET == 0 => 1,
        Value::NaN(..) => 2,
        Value::Inf(_) => 3,
        Value::Zero(_) => 4,
        Value::Finite(..) if x.m >> 63 == 0 => 6,
        Value::Finite(..) => 5,
    };
    if x.negative() { -c } else { c }
}

/// The other formats a number is converted to and from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Extended,
    Double,
    Single,
    Int,
    Long,
    Comp,
}

impl Format {
    /// By the opcode's format bits (11 to 13).
    pub fn of_opcode(op: u16) -> Option<Self> {
        Some(match op >> 11 & 7 {
            0 => Self::Extended,
            1 => Self::Double,
            2 => Self::Single,
            4 => Self::Int,
            5 => Self::Long,
            6 => Self::Comp,
            _ => return None,
        })
    }

    pub fn size(self) -> usize {
        match self {
            Self::Extended => 10,
            Self::Double | Self::Comp => 8,
            Self::Single | Self::Long => 4,
            Self::Int => 2,
        }
    }
}

/// A number in another format made extended: exactly, but for the
/// environment's precision; a signaling NaN quieted.
pub fn to_extended(format: Format, b: &[u8], env: &mut Env) -> Extended {
    let float = |bits: u64, fbits: u32, ebits: u32, env: &mut Env| -> Extended {
        let neg = bits >> (fbits + ebits) & 1 != 0;
        let emax_field = (1u64 << ebits) - 1;
        let e = (bits >> fbits & emax_field) as i32;
        let f = bits & ((1u64 << fbits) - 1);
        let bias = (1i32 << (ebits - 1)) - 1;
        if e as u64 == emax_field {
            if f == 0 {
                return Extended::inf(neg);
            }
            // A NaN with no code of its own is given `NAN_ZERO`'s.
            let f = f << (63 - fbits);
            if f & !QUIET == 0 {
                return Extended::nan(NAN_ZERO, neg);
            }
            return quieted(neg, f, env);
        }
        if e == 0 {
            if f == 0 {
                return Extended::zero(neg);
            }
            return rounded(neg, 1 - bias - fbits as i32, u128::from(f), false, env);
        }
        rounded(
            neg,
            e - bias - fbits as i32,
            u128::from(f | 1 << fbits),
            false,
            env,
        )
    };
    let int = |v: i64, env: &mut Env| -> Extended {
        if v == 0 {
            Extended::zero(false)
        } else {
            rounded(v < 0, 0, u128::from(v.unsigned_abs()), false, env)
        }
    };
    match format {
        Format::Extended => Extended::from_bytes(b),
        Format::Double => float(
            u64::from_be_bytes(b[..8].try_into().expect("8")),
            52,
            11,
            env,
        ),
        Format::Single => float(
            u64::from(u32::from_be_bytes(b[..4].try_into().expect("4"))),
            23,
            8,
            env,
        ),
        Format::Int => int(i64::from(i16::from_be_bytes([b[0], b[1]])), env),
        Format::Long => int(
            i64::from(i32::from_be_bytes(b[..4].try_into().expect("4"))),
            env,
        ),
        Format::Comp => {
            let v = i64::from_be_bytes(b[..8].try_into().expect("8"));
            if v == i64::MIN {
                Extended::nan(NAN_COMP, false)
            } else {
                int(v, env)
            }
        }
    }
}

/// An extended number converted to another format, rounded by the
/// environment's direction; out of an integer format's range, invalid and
/// its least value (comp's NaN).
pub fn from_extended(format: Format, x: Extended, env: &mut Env) -> Vec<u8> {
    let float = |spec: Spec, fbits: u32, ebits: u32, env: &mut Env| -> u64 {
        let bias = (1i32 << (ebits - 1)) - 1;
        let sign = |neg: bool| u64::from(neg) << (fbits + ebits);
        let inf = (1u64 << ebits) - 1;
        match Value::of(x) {
            Value::Zero(n) => sign(n),
            Value::Inf(n) => sign(n) | inf << fbits,
            Value::NaN(n, f) => {
                if f & QUIET == 0 {
                    env.raise(INVALID);
                }
                let frac = (f | QUIET) >> (63 - fbits);
                sign(n) | inf << fbits | frac
            }
            Value::Finite(n, e, m) => match round(n, e, u128::from(m), false, spec, env) {
                Rounded::Zero(n) => sign(n),
                Rounded::Inf(n) => sign(n) | inf << fbits,
                Rounded::Finite(n, lsb, q) => {
                    let lead = lsb + bits(q) as i32 - 1;
                    let biased = lead + bias;
                    if biased >= 1 {
                        let frac = (q << (fbits + 1 - bits(q))) as u64 & ((1 << fbits) - 1);
                        sign(n) | (biased as u64) << fbits | frac
                    } else {
                        sign(n) | (q << (lsb - spec.lsb_min) as u32) as u64
                    }
                }
            },
        }
    };
    let int = |bits_wide: u32, env: &mut Env| -> i64 {
        let least = i64::MIN >> (64 - bits_wide);
        match Value::of(x) {
            Value::Zero(_) => 0,
            // Comp's own NaN: quietly, from a quiet NaN [measured].
            Value::NaN(_, f) if bits_wide == 64 && f & QUIET != 0 => least,
            Value::Inf(_) | Value::NaN(..) => {
                env.raise(INVALID);
                least
            }
            Value::Finite(neg, e, m) => {
                // Far past any integer format: nothing to shift.
                if e > 64 {
                    env.raise(INVALID);
                    return least;
                }
                let (q, half, rest) = cut(u128::from(m), e, 0);
                let up = round_up(env.round(), neg, q & 1 != 0, half, rest);
                let q = q + u128::from(up);
                let limit = if neg {
                    1u128 << (bits_wide - 1)
                } else {
                    (1u128 << (bits_wide - 1)) - 1
                };
                if q > limit {
                    env.raise(INVALID);
                    return least;
                }
                if half || rest {
                    env.raise(INEXACT);
                    env.last_round(up);
                }
                if neg { -(q as i128) as i64 } else { q as i64 }
            }
        }
    };
    match format {
        Format::Extended => x.to_bytes().to_vec(),
        Format::Double => float(DOUBLE, 52, 11, env).to_be_bytes().to_vec(),
        Format::Single => (float(SINGLE, 23, 8, env) as u32).to_be_bytes().to_vec(),
        Format::Int => (int(16, env) as i16).to_be_bytes().to_vec(),
        Format::Long => (int(32, env) as i32).to_be_bytes().to_vec(),
        Format::Comp => int(64, env).to_be_bytes().to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn x(se: u16, m: u64) -> Extended {
        Extended { se, m }
    }

    #[test]
    fn a_third() {
        let mut env = Env(0);
        let r = arith(
            Op::Div,
            x(0x3FFF, 1 << 63),
            x(0x4000, 0xC000_0000_0000_0000),
            &mut env,
        );
        assert_eq!(r, x(0x3FFD, 0xAAAA_AAAA_AAAA_AAAB));
        assert_eq!(env.0, INEXACT | LAST_ROUND);
    }

    #[test]
    fn nans_by_code() {
        let mut env = Env(0);
        let r = arith(Op::Div, x(0, 0), x(0, 0), &mut env);
        assert_eq!(r, x(0x7FFF, 0x4004_0000_0000_0000));
        assert_eq!(env.0, INVALID);
    }
}
