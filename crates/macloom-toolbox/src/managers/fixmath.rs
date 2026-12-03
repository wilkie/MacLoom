//! The Toolbox's fixed-point conversions to and from SANE's extended, as
//! the Plus's ROM makes them [read out: the Plus ROM, `Fix2X` at
//! `$415B18`, `Frac2X` `$415B1E`, `X2Fix` `$415B4A`, `X2Frac` `$415B50`]
//! -- not run, but done the same here, step for step.
//!
//! An extended is ten bytes: the sign and a biased exponent (bias 16383) in
//! a word, then a 64-bit mantissa, its top bit the whole number's. Each is
//! passed by its address, and a word read or written at an odd address is
//! the 68000's address error, system error 2 -- as a program on a Plus
//! meets it when it calls Color QuickDraw's `NewCWindow` (`$AA45`) or
//! `GetNewCWindow` (`$AA46`), whose numbers wrap to `Frac2X` and `X2Frac`
//! (Kye, iPuzzle, Consecutive Four).

use crate::dispatch::{Answer, Args};
use crate::mac::{Mac, Stop};

/// The 68000's address error, a word or long at an odd address.
fn aligned(mac: &mut Mac, at: u32) -> Result<(), Stop> {
    if at & 1 == 0 {
        Ok(())
    } else {
        Err(mac.system_error(2))
    }
}

/// A long, 16.16 (`Fix2X`) or 2.30 (`Frac2X`), as an extended at `to`: the
/// exponent's bias `$4000` (`Frac2X`) or `$400E` (`Fix2X`), less a step for
/// each place the value is moved up until its top bit is set; nought, and
/// `$80000000` (moved no further), as they are.
fn to_extended(mac: &mut Mac, x: i32, to: u32, bias: u16) -> Result<(), Stop> {
    let mut exponent = bias;
    let mut mantissa = x as u32;
    if x == 0 {
        exponent = 0;
    } else {
        if x < 0 {
            exponent = exponent.wrapping_add(0x8000);
            mantissa = mantissa.wrapping_neg();
        }
        while mantissa & 0x8000_0000 == 0 {
            exponent = exponent.wrapping_sub(1);
            mantissa <<= 1;
        }
    }
    aligned(mac, to)?;
    mac.set_word(to, exponent);
    mac.set_long(to + 2, mantissa);
    mac.set_long(to + 6, 0);
    Ok(())
}

/// An extended at `from` as a long, 2.30 (bias `$4000`) or 16.16
/// (`$400E`): the mantissa's top 32 bits moved down by the bias less the
/// exponent, the last bit moved out rounding up; too large, the largest of
/// its sign (`$7FFFFFFF`, `$80000000`); too small, nought.
fn from_extended(mac: &mut Mac, from: u32, bias: u16) -> Result<u32, Stop> {
    aligned(mac, from)?;
    let sign_word = mac.word(from);
    let negative = sign_word & 0x8000 != 0;
    let shift = bias.wrapping_sub(sign_word & 0x7FFF) as i16;
    let overflow = if negative { 0x8000_0000 } else { 0x7FFF_FFFF };
    if shift < 0 {
        return Ok(overflow);
    }
    let high = mac.long(from + 2);
    let (mut value, round) = match shift {
        0 => (high, mac.word(from + 6) & 0x8000 != 0),
        32 => (0, mac.word(from + 2) & 0x8000 != 0),
        33.. => return Ok(0),
        s => (high >> s, (high >> (s - 1)) & 1 != 0),
    };
    if round {
        let Some(v) = value.checked_add(1) else {
            return Ok(overflow);
        };
        value = v;
    }
    if negative {
        let v = (value as i32).wrapping_neg();
        if v > 0 {
            return Ok(overflow);
        }
        Ok(v as u32)
    } else if value & 0x8000_0000 != 0 {
        Ok(overflow)
    } else {
        Ok(value)
    }
}

/// `Fix2X(x: Fixed): Extended` (`$A843`): the result's address left where
/// the result goes, the extended written there.
pub fn fix2x(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let x = args.long(mac) as i32;
    let to = mac.long(args.sp() + 4);
    to_extended(mac, x, to, 0x400E)?;
    Ok(Answer::Long(to))
}

/// `Frac2X(x: Fract): Extended` (`$A845`).
pub fn frac2x(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let x = args.long(mac) as i32;
    let to = mac.long(args.sp() + 4);
    to_extended(mac, x, to, 0x4000)?;
    Ok(Answer::Long(to))
}

/// `X2Fix(x: Extended): Fixed` (`$A844`), the extended by its address.
pub fn x2fix(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let from = args.long(mac);
    Ok(Answer::Long(from_extended(mac, from, 0x400E)?))
}

/// `X2Frac(x: Extended): Fract` (`$A846`).
pub fn x2frac(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let from = args.long(mac);
    Ok(Answer::Long(from_extended(mac, from, 0x4000)?))
}

/// Two longs' magnitudes, and whether their product or quotient is
/// negative -- the ROM's common prologue (`$41588C`): `$80000000`'s
/// magnitude is itself, taken unsigned.
fn magnitudes(a: i32, b: i32) -> (u32, u32, bool) {
    ((a.unsigned_abs()), (b.unsigned_abs()), (a < 0) != (b < 0))
}

/// The ROM's result, signed: past the long's positive range the largest of
/// the sign, `$80000000` or `$7FFFFFFF` (`$4158A4`).
fn signed(magnitude: Option<u32>, negative: bool) -> i32 {
    match magnitude {
        Some(m) if m & 0x8000_0000 == 0 => {
            if negative {
                -(m as i32)
            } else {
                m as i32
            }
        }
        _ => {
            if negative {
                i32::MIN
            } else {
                i32::MAX
            }
        }
    }
}

/// `FracMul(x, y: Fract): Fract` as the ROM makes it (`$4157DE`): the
/// magnitudes' 64-bit product moved up two places -- what goes past its top
/// lost, not overflow -- its high long rounded by the low's top bit.
pub(crate) fn frac_mul_value(x: i32, y: i32) -> i32 {
    let (mx, my, negative) = magnitudes(x, y);
    let product = u64::from(mx) * u64::from(my);
    let shifted = product << 2;
    let high = (shifted >> 32) as u32;
    let round = shifted & 0x8000_0000 != 0;
    let m = if round {
        high.checked_add(1)
    } else {
        Some(high)
    };
    signed(m, negative)
}

/// `FracDiv(x, y: Fract): Fract` as the ROM's own makes it (`$4158B0`,
/// which `FixATan2` calls; the System patches the trap): both magnitudes
/// moved up until their top bit is set, the places counted, then as many
/// steps of long division and the last bit rounding. By nought, the
/// largest of the sign; nought over anything, or a quotient under the
/// last place, nought.
fn frac_div_value(x: i32, y: i32) -> i32 {
    let (mut divisor, mut dividend, negative) = {
        let (d1, d2, n) = magnitudes(y, x);
        (d1, d2, n)
    };
    if divisor == 0 {
        return signed(None, negative);
    }
    let mut places: i32 = 31;
    while divisor & 0x8000_0000 == 0 {
        places += 1;
        divisor <<= 1;
    }
    if dividend == 0 {
        return 0;
    }
    while dividend & 0x8000_0000 == 0 {
        places -= 1;
        dividend <<= 1;
    }
    if places <= 0 {
        return 0;
    }
    if places > 31 {
        return signed(None, negative);
    }
    let mut quotient: u32 = 0;
    let mut first = true;
    for _ in 0..=places {
        if !first {
            quotient = quotient.wrapping_add(quotient);
            let carry = dividend & 0x8000_0000 != 0;
            dividend = dividend.wrapping_add(dividend);
            if carry {
                dividend = dividend.wrapping_sub(divisor);
                quotient = quotient.wrapping_add(1);
                continue;
            }
        }
        first = false;
        if dividend >= divisor {
            dividend -= divisor;
            quotient = quotient.wrapping_add(1);
        }
    }
    let round = quotient & 1 != 0;
    quotient >>= 1;
    let m = if round {
        quotient.checked_add(1)
    } else {
        Some(quotient)
    };
    signed(m, negative)
}

/// The ROM's arctangent's polynomial (`$415B00`), 2.30: Horner's from the
/// last.
const ATAN: [i32; 6] = [
    0x3FFF_A073,
    0xEAB6_4EBE_u32 as i32,
    0x0C62_F72C,
    0xF88C_77F2_u32 as i32,
    0x035E_92FE,
    0xFF3F_FE62_u32 as i32,
];

/// `FixATan2(x, y: LONGINT): Fixed` as the ROM makes it (`$415A56`): the
/// smaller magnitude over the larger (`$80000000`'s taken for
/// `$8000FFFF`, the ROM's word-sized step down, which compares as
/// negative), the odd polynomial in that, 2.30 to 16.16 rounded, then
/// the octant's: from pi/2 (`$19220`) where y is the larger, from pi where
/// x is negative, negated where y is.
pub(crate) fn fix_atan2_value(x: i32, y: i32) -> i32 {
    let mut octant = 0u8;
    let magnitude = |v: i32, bit: u8, octant: &mut u8| -> i32 {
        if v < 0 {
            *octant |= bit;
            // `$80000000` negated is itself, and the ROM's `subq.w #1`
            // takes only its low word down: `$8000FFFF`, still negative.
            v.checked_neg().unwrap_or(0x8000_FFFF_u32 as i32)
        } else {
            v
        }
    };
    let ax = magnitude(x, 2, &mut octant);
    let ay = magnitude(y, 1, &mut octant);
    let ratio = if ay > ax {
        octant |= 4;
        (ax != 0).then(|| frac_div_value(ax, ay))
    } else {
        (ay != 0).then(|| frac_div_value(ay, ax))
    };
    let mut angle = match ratio {
        None => 0,
        Some(ratio) => {
            let square = frac_mul_value(ratio, ratio);
            let mut acc = ATAN[5];
            for &coefficient in ATAN[..5].iter().rev() {
                acc = frac_mul_value(acc, square).wrapping_add(coefficient);
            }
            let frac = frac_mul_value(acc, ratio) as u32;
            ((frac >> 14) + ((frac >> 13) & 1)) as i32
        }
    };
    let half_pi = 0x0001_9220;
    if octant & 4 != 0 {
        angle = half_pi - angle;
    }
    if octant & 2 != 0 {
        angle = 2 * half_pi - angle;
    }
    if octant & 1 != 0 {
        angle = -angle;
    }
    angle
}

/// `FracDiv` and `FixDiv` as the System's patch makes them ($AE4C and
/// $AE56 on a Plus, for the ROM's): `x` over `y`, the magnitudes moved up
/// until their top bits are set, the places counted from `start` (31 for
/// a `Fract`, 17 for a `Fixed`), long division and the last bit rounding.
/// Unlike the ROM's, 32 places are taken where the dividend is the
/// smaller, its first step skipped [read out: the System's code, in RAM].
/// By nought, the largest of the sign; nought over anything, or a quotient
/// under the last place, nought.
fn system_div_value(x: i32, y: i32, start: i32) -> i32 {
    let (mut divisor, mut dividend, negative) = magnitudes(y, x);
    if divisor == 0 {
        return signed(None, negative);
    }
    let mut places = start;
    while divisor & 0x8000_0000 == 0 {
        places += 1;
        divisor <<= 1;
    }
    if dividend == 0 {
        return 0;
    }
    while dividend & 0x8000_0000 == 0 {
        places -= 1;
        dividend <<= 1;
    }
    if places <= 0 {
        return 0;
    }
    // The first step: a comparison, or none at 32 places.
    let mut compare = true;
    if places >= 32 {
        if places > 32 || dividend >= divisor {
            return signed(None, negative);
        }
        compare = false;
    }
    let mut quotient: u32 = 0;
    let mut subtract = false;
    loop {
        if subtract || (compare && dividend >= divisor) {
            dividend = dividend.wrapping_sub(divisor);
            quotient = quotient.wrapping_add(1);
        }
        places -= 1;
        if places < 0 {
            break;
        }
        quotient = quotient.wrapping_add(quotient);
        subtract = dividend & 0x8000_0000 != 0;
        dividend = dividend.wrapping_add(dividend);
        compare = true;
    }
    let round = quotient & 1 != 0;
    quotient >>= 1;
    if round {
        quotient = quotient.wrapping_add(1);
    }
    signed(Some(quotient), negative)
}

/// `FracDiv(x, y: Fract): Fract` (`$A84B`), as the System makes it.
pub fn frac_div(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let x = args.long(mac) as i32;
    let y = args.long(mac) as i32;
    Ok(Answer::Long(system_div_value(x, y, 31) as u32))
}

/// `FixDiv(x, y: Fixed): Fixed` (`$A84D`), as the System makes it.
pub fn fix_div(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let x = args.long(mac) as i32;
    let y = args.long(mac) as i32;
    Ok(Answer::Long(system_div_value(x, y, 17) as u32))
}

/// `FracMul(x, y: Fract): Fract` (`$A84A`).
pub fn frac_mul(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let x = args.long(mac) as i32;
    let y = args.long(mac) as i32;
    Ok(Answer::Long(frac_mul_value(x, y) as u32))
}

/// `FixATan2(x, y: LONGINT): Fixed` (`$A818`) -- what Color QuickDraw's
/// `GetCTable` ($AA18) is on a Plus.
pub fn fix_atan2(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let x = args.long(mac) as i32;
    let y = args.long(mac) as i32;
    Ok(Answer::Long(fix_atan2_value(x, y) as u32))
}

/// The ROM's tangent tables (`$40B821`, `$40B83C`) [read out: the Plus
/// ROM]: the whole part of tan for 64 to 90 degrees -- under 64 it is 0
/// below 45 and 1 from there -- 90's $FF the largest; and the fraction, in
/// 65536ths, for 0 to 90. Not tan computed: 14 entries differ from it by
/// the ROM's own rounding.
const TAN_WHOLE: [u8; 27] = [
    0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x03, 0x03, 0x03, 0x03, 0x04, 0x04, 0x04, 0x05,
    0x05, 0x06, 0x07, 0x08, 0x09, 0x0B, 0x0E, 0x13, 0x1C, 0x39, 0xFF,
];
const TAN_FRACTION: [u16; 91] = [
    0x0000, 0x0478, 0x08F1, 0x0D6B, 0x11E7, 0x1666, 0x1AE8, 0x1F6F, 0x23FA, 0x288C, 0x2D24, 0x31C3,
    0x366A, 0x3B1A, 0x3FD4, 0x4498, 0x4968, 0x4E44, 0x532E, 0x5826, 0x5D2D, 0x6245, 0x676E, 0x6CAA,
    0x71FB, 0x7760, 0x7CDC, 0x8270, 0x881E, 0x8DE7, 0x93CD, 0x99D2, 0x9FF7, 0xA640, 0xACAD, 0xB341,
    0xB9FF, 0xC0E9, 0xC802, 0xCF4E, 0xD6CF, 0xDE8A, 0xE681, 0xEEB9, 0xF737, 0x0000, 0x0919, 0x1287,
    0x1C51, 0x267F, 0x3117, 0x3C22, 0x47AA, 0x53B9, 0x605B, 0x6D9B, 0x7B89, 0x8A35, 0x99AF, 0xAA0E,
    0xBB68, 0xCDD6, 0xE177, 0xF66E, 0x0CE1, 0x24FE, 0x3EFC, 0x5B19, 0x799F, 0x9AE7, 0xBF5B, 0xE77A,
    0x13E3, 0x4556, 0x7CC7, 0xBB68, 0x02C2, 0x54DB, 0xB462, 0x2501, 0xABD9, 0x5051, 0x1D88, 0x24F3,
    0x83AD, 0x6E17, 0x4CF5, 0x14BD, 0xA2D7, 0x4A30, 0xFFFF,
];

/// A slope as the ROM makes one (`$40B7E6`): `angle` 0 to 180, `high` the
/// result's high word to begin from (`$8000`, the sign, from
/// `SlopeFromAngle`; nought from `AngleFromSlope`). Past 90 the sign is
/// cleared and the angle taken from 180; then the whole part from the
/// table, $FF as the largest; the sign, if left, negates.
fn slope_at(mut angle: i16, mut high: u16) -> i32 {
    if angle > 90 {
        high = 0;
        angle = 180 - angle;
    }
    let a = angle.clamp(0, 90) as usize;
    if a >= 45 {
        high = high.wrapping_add(1);
        if a >= 64 {
            let whole = TAN_WHOLE[a - 64];
            high = (high & 0xFF00) | u16::from(whole);
            if whole & 0x80 != 0 {
                high |= 0x7F00;
            }
        }
    }
    let mut v = (u32::from(high) << 16) | u32::from(TAN_FRACTION[a]);
    if v & 0x8000_0000 != 0 {
        v = (v & 0x7FFF_FFFF).wrapping_neg();
    }
    v as i32
}

/// `SlopeFromAngle(angle): Fixed` as the ROM makes it (`$40B7CE`): the
/// angle modulo 180, then its slope, negative to 90.
pub(crate) fn slope_from_angle_value(angle: i16) -> i32 {
    let mut a = angle % 180;
    if a < 0 {
        a += 180;
    }
    slope_at(a, 0x8000)
}

/// `AngleFromSlope(slope): INTEGER` as the ROM makes it (`$40B790`): the
/// slope's magnitude less 500, the first angle from 0 whose slope is at
/// least that; 180 less it for a slope not negative.
pub(crate) fn angle_from_slope_value(slope: i32) -> i16 {
    let target = slope.wrapping_abs().wrapping_sub(500);
    let mut a = 0;
    while a < 90 && target > slope_at(a, 0) {
        a += 1;
    }
    if slope < 0 { a } else { 180 - a }
}

/// `SlopeFromAngle(angle: INTEGER): Fixed` (`$A8BC`).
pub fn slope_from_angle(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let a = args.signed(mac);
    Ok(Answer::Long(slope_from_angle_value(a) as u32))
}

/// `AngleFromSlope(slope: Fixed): INTEGER` (`$A8C4`).
pub fn angle_from_slope(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let s = args.long(mac) as i32;
    Ok(Answer::Word(angle_from_slope_value(s) as u16))
}
