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
