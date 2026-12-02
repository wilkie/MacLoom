//! `_FP68K` (`_Pack4`, `$A9EB`): SANE, which a Mac Plus keeps in its ROM,
//! answered natively over `macloom-sane` [measured: the `sane` probe].
//!
//! The caller pushes its operands' addresses -- the source's first, the
//! destination's on top -- and then the opcode: the operation in its low
//! five bits, the source's format (a conversion from extended or from
//! decimal: the destination's) in bits 11 to 13. Each operation pops what
//! it was given and returns. The environment word is kept in `FPState`
//! ($A4A), the halt vector after it.
//!
//! Registers are kept, but for `rem`'s quotient in D0 and the condition
//! codes, which each operation leaves as the Plus's does: a comparison its
//! answer (less X N C, equal Z, unordered V), the others a value of their
//! own -- 00 for most, `neg` Z, `abs` N V, `cpysgn` X N Z V, reading the
//! environment X Z [measured: `sane`, the same for every operand].
//!
//! Not yet: halts (an exception's halt enabled calls the vector), the
//! 96-bit extended format, `PACK 5`'s elementary functions.

use macloom_sane::{Env, Extended, Format, Op, Order, decimal};

use crate::mac::{Mac, Stop};

/// `FPState`: the environment word, then the halt vector.
const FP_STATE: u32 = 0xA4A;

/// Condition codes.
const X: u8 = 0x10;
const N: u8 = 0x08;
const Z: u8 = 0x04;
const V: u8 = 0x02;
const C: u8 = 0x01;

impl Mac {
    fn extended_at(&self, at: u32) -> Extended {
        Extended::from_bytes(&self.bytes(at, 10))
    }

    fn set_extended(&mut self, at: u32, x: Extended) {
        self.set_bytes(at, &x.to_bytes());
    }
}

/// `_FP68K`, entered from the Package Manager: the opcode on top of the
/// stack, the operands' addresses under it; `after` the caller's return,
/// where the call was not auto-pop.
// One dispatch, by opcode, each operation a few lines: read in one place.
#[allow(clippy::too_many_lines)]
pub fn fp68k(mac: &mut Mac, after: u32, auto_pop: bool) -> Result<(), Stop> {
    let ret = if auto_pop { mac.pop_long() } else { after };
    let sp = mac.cpu.registers.sp();
    let opcode = mac.word(sp);
    let operation = opcode & 0x1F;
    let format = Format::of_opcode(opcode);
    if opcode & 0x0020 != 0 {
        return Err(Stop::Unsupported(format!(
            "_FP68K opcode ${opcode:04X}: 96-bit extended"
        )));
    }
    let arg = |i: u32| mac.long(sp + 2 + 4 * i);
    let mut env = Env(mac.word(FP_STATE));
    let count;
    let mut ccr = 0u8;
    let fmt = || format.ok_or_else(|| Stop::Unsupported(format!("_FP68K opcode ${opcode:04X}")));
    match operation {
        // Two operands, the destination extended: add, sub, mul, div.
        0x00 | 0x02 | 0x04 | 0x06 => {
            count = 2;
            let (dst, src) = (arg(0), arg(1));
            let mut tmp = env;
            let s = macloom_sane::to_extended(fmt()?, &mac.bytes(src, fmt()?.size()), &mut tmp);
            env = tmp;
            let op = [Op::Add, Op::Sub, Op::Mul, Op::Div][usize::from(operation / 2)];
            let r = macloom_sane::arith(op, mac.extended_at(dst), s, &mut env);
            mac.set_extended(dst, r);
        }
        // Compare, and compare signaling unordered.
        0x08 | 0x0A => {
            count = 2;
            let (dst, src) = (arg(0), arg(1));
            let s = macloom_sane::to_extended(fmt()?, &mac.bytes(src, fmt()?.size()), &mut env);
            let d = mac.extended_at(dst);
            let order = macloom_sane::compare(d, s);
            let signaling = |x: Extended| {
                x.se & 0x7FFF == 0x7FFF
                    && x.m & 0x7FFF_FFFF_FFFF_FFFF != 0
                    && x.m & 0x4000_0000_0000_0000 == 0
            };
            if order == Order::Unordered && (operation == 0x0A || signaling(d) || signaling(s)) {
                env.raise(macloom_sane::INVALID);
            }
            ccr = match order {
                Order::Less => X | N | C,
                Order::Equal => Z,
                Order::Greater => 0,
                Order::Unordered => V,
            };
        }
        // Remainder: the quotient's low bits in D0.
        0x0C => {
            count = 2;
            let (dst, src) = (arg(0), arg(1));
            let s = macloom_sane::to_extended(fmt()?, &mac.bytes(src, fmt()?.size()), &mut env);
            let (r, q) = macloom_sane::rem(mac.extended_at(dst), s, &mut env);
            mac.set_extended(dst, r);
            if let Some(q) = q {
                let d0 = mac.cpu.registers.d[0];
                mac.cpu.registers.d[0] = d0 & 0xFFFF_0000 | u32::from(q as u16);
            }
        }
        // To extended, from extended.
        0x0E => {
            count = 2;
            let (dst, src) = (arg(0), arg(1));
            let r = macloom_sane::to_extended(fmt()?, &mac.bytes(src, fmt()?.size()), &mut env);
            mac.set_extended(dst, r);
        }
        0x10 => {
            count = 2;
            let (dst, src) = (arg(0), arg(1));
            let out = macloom_sane::from_extended(fmt()?, mac.extended_at(src), &mut env);
            mac.set_bytes(dst, &out);
        }
        // One operand: sqrt, round and truncate to integral, logb.
        0x12 | 0x14 | 0x16 | 0x1A => {
            count = 1;
            let dst = arg(0);
            let x = mac.extended_at(dst);
            let r = match operation {
                0x12 => macloom_sane::sqrt(x, &mut env),
                0x14 => macloom_sane::integral(x, false, &mut env),
                0x16 => macloom_sane::integral(x, true, &mut env),
                _ => macloom_sane::logb(x, &mut env),
            };
            mac.set_extended(dst, r);
        }
        // Scale by an integer source.
        0x18 => {
            count = 2;
            let (dst, src) = (arg(0), arg(1));
            let n = mac.word(src) as i16;
            let r = macloom_sane::scalb(mac.extended_at(dst), n, &mut env);
            mac.set_extended(dst, r);
        }
        // Classify the source, into the integer destination.
        0x1C => {
            count = 2;
            let (dst, src) = (arg(0), arg(1));
            let x = macloom_sane::to_extended(fmt()?, &mac.bytes(src, fmt()?.size()), &mut Env(0));
            let f = fmt()?;
            let c = if f == Format::Extended {
                macloom_sane::class(x)
            } else {
                class_of(f, &mac.bytes(src, f.size()), x)
            };
            mac.set_word(dst, c as u16);
        }
        // The environment, and the halt vector.
        0x01 => {
            count = 1;
            env = Env(mac.word(arg(0)));
        }
        0x03 => {
            count = 1;
            let at = arg(0);
            mac.set_word(at, env.0);
            ccr = X | Z;
        }
        0x05 => {
            count = 1;
            let v = mac.long(arg(0));
            mac.set_long(FP_STATE + 2, v);
        }
        0x07 => {
            count = 1;
            let at = arg(0);
            let v = mac.long(FP_STATE + 2);
            mac.set_long(at, v);
        }
        // Decimal to binary, binary to decimal.
        0x09 => {
            count = 2;
            let (dst, src) = (arg(0), arg(1));
            let d = decimal::Decimal::from_bytes(&mac.bytes(src, decimal::SIZE));
            let x = decimal::to_binary(&d, &mut env);
            let f = fmt()?;
            let out = if f == Format::Extended {
                x.to_bytes().to_vec()
            } else {
                decimal::to_format(&d, f, &mut env)
            };
            mac.set_bytes(dst, &out);
        }
        0x0B => {
            count = 3;
            let (dst, src, form) = (arg(0), arg(1), arg(2));
            let f = fmt()?;
            let x = macloom_sane::to_extended(f, &mac.bytes(src, f.size()), &mut Env(0));
            let style = mac.byte(form);
            let digits = mac.word(form + 2) as i16;
            let mut out = mac.bytes(dst, decimal::SIZE);
            decimal::to_decimal(x, style != 0, digits, &mut env).write(&mut out);
            mac.set_bytes(dst, &out);
        }
        // Sign: negate, absolute value, copy the destination's sign to the
        // source.
        0x0D => {
            count = 1;
            let at = arg(0);
            let s = mac.byte(at) ^ 0x80;
            mac.set_byte(at, s);
            ccr = Z;
        }
        0x0F => {
            count = 1;
            let at = arg(0);
            let s = mac.byte(at) & 0x7F;
            mac.set_byte(at, s);
            ccr = N | V;
        }
        0x11 => {
            count = 2;
            let (dst, src) = (arg(0), arg(1));
            let s = mac.byte(src) & 0x7F | mac.byte(dst) & 0x80;
            mac.set_byte(src, s);
            ccr = X | N | Z | V;
        }
        // Next-after: the source stepped toward the destination.
        0x13 => {
            count = 2;
            let (dst, src) = (arg(0), arg(1));
            let r = macloom_sane::next_after(mac.extended_at(src), mac.extended_at(dst), &mut env);
            mac.set_extended(src, r);
        }
        // Raise an exception, by its index.
        0x15 => {
            count = 1;
            let i = mac.word(arg(0));
            env.raise(1 << (8 + (i & 7)));
        }
        // Procedure entry and exit: the environment saved and made the
        // default; restored, the exceptions since kept.
        0x17 => {
            count = 1;
            let at = arg(0);
            mac.set_word(at, env.0);
            env = Env(0);
        }
        0x19 => {
            count = 1;
            let flags = env.0 & macloom_sane::FLAGS;
            env = Env(mac.word(arg(0)));
            env.raise(flags);
        }
        // Test an exception, by its index: the word made a Boolean.
        0x1B => {
            count = 1;
            let at = arg(0);
            let i = mac.word(at);
            let set = env.0 & 1 << (8 + (i & 7)) != 0;
            mac.set_word(at, if set { 0x0100 } else { 0 });
        }
        _ => {
            return Err(Stop::Unsupported(format!("_FP68K opcode ${opcode:04X}")));
        }
    }
    mac.set_word(FP_STATE, env.0);
    mac.cpu.registers.set_sp(sp + 2 + 4 * count);
    mac.cpu.registers.sr = mac.cpu.registers.sr & !0x1F | u16::from(ccr);
    mac.cpu.registers.pc = ret;
    Ok(())
}

/// A number's class in its own format: a double's or single's NaN, or
/// comp's.
fn class_of(format: Format, bytes: &[u8], x: Extended) -> i16 {
    match format {
        Format::Comp if bytes == [0x80, 0, 0, 0, 0, 0, 0, 0] => 2,
        Format::Double | Format::Single => {
            let (expo, frac, quiet) = if format == Format::Double {
                let v = u64::from_be_bytes(bytes[..8].try_into().expect("8"));
                (v >> 52 & 0x7FF == 0x7FF, v & ((1 << 52) - 1), v >> 51 & 1)
            } else {
                let v = u64::from(u32::from_be_bytes(bytes[..4].try_into().expect("4")));
                (v >> 23 & 0xFF == 0xFF, v & ((1 << 23) - 1), v >> 22 & 1)
            };
            let neg = bytes[0] & 0x80 != 0;
            let c = if expo && frac != 0 {
                if quiet == 0 { 1 } else { 2 }
            } else {
                macloom_sane::class(x).abs()
            };
            if neg { -c } else { c }
        }
        _ => macloom_sane::class(x),
    }
}

/// `_Elems68K` (`_Pack5`), entered from the Package Manager: the opcode on
/// top of the stack, then the destination's address; for two operands the
/// source's (an integer's for `x^i`), for three the periods' and the
/// rate's (`macloom_sane::elems`).
pub fn elems68k(mac: &mut Mac, after: u32, auto_pop: bool) -> Result<(), Stop> {
    use macloom_sane::elems::{self, Operands};
    let ret = if auto_pop { mac.pop_long() } else { after };
    let sp = mac.cpu.registers.sp();
    let opcode = mac.word(sp);
    let arg = |i: u32| mac.long(sp + 2 + 4 * i);
    let dst = arg(0);
    let x = mac.extended_at(dst);
    let (operands, count) = if opcode & 0x8000 == 0 {
        (Operands::One(x), 1)
    } else if opcode & 0x4000 == 0 {
        let src = arg(1);
        if opcode == elems::XPWRI {
            (Operands::Int(x, mac.word(src) as i16), 2)
        } else {
            (Operands::Two(x, mac.extended_at(src)), 2)
        }
    } else {
        let (periods, rate) = (mac.extended_at(arg(1)), mac.extended_at(arg(2)));
        (Operands::Three { rate, periods }, 3)
    };
    let mut env = Env(mac.word(FP_STATE));
    let r = elems::elems(opcode, operands, &mut env);
    mac.set_extended(dst, r);
    mac.set_word(FP_STATE, env.0);
    mac.cpu.registers.set_sp(sp + 2 + 4 * count);
    mac.cpu.registers.pc = ret;
    Ok(())
}
