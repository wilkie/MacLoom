//! The Toolbox Utilities' arithmetic on bits and words [documented: Inside
//! Macintosh I, "Toolbox Utilities"]. Bits are numbered as the 68000's
//! memory has them for `BitTst`, `BitSet` and `BitClr`: bit 0 the high bit
//! of the byte at the address.

use crate::dispatch::{Answer, Args};
use crate::mac::{Mac, Stop};

fn two(mac: &mut Mac, args: &mut Args) -> (u32, u32) {
    (args.long(mac), args.long(mac))
}

/// `BitAnd(value1, value2): LONGINT` (`$A858`).
#[allow(clippy::unnecessary_wraps)]
pub fn bit_and(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (a, b) = two(mac, args);
    Ok(Answer::Long(a & b))
}

/// `BitXor` (`$A859`).
#[allow(clippy::unnecessary_wraps)]
pub fn bit_xor(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (a, b) = two(mac, args);
    Ok(Answer::Long(a ^ b))
}

/// `BitNot(value): LONGINT` (`$A85A`).
#[allow(clippy::unnecessary_wraps)]
pub fn bit_not(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let a = args.long(mac);
    Ok(Answer::Long(!a))
}

/// `BitOr` (`$A85B`).
#[allow(clippy::unnecessary_wraps)]
pub fn bit_or(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (a, b) = two(mac, args);
    Ok(Answer::Long(a | b))
}

/// `BitShift(value, count): LONGINT` (`$A85C`): left for a positive count,
/// right for a negative, by the count mod 32.
#[allow(clippy::unnecessary_wraps)]
pub fn bit_shift(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let a = args.long(mac);
    let count = args.signed(mac);
    let n = u32::from(count.unsigned_abs() & 31);
    Ok(Answer::Long(if count >= 0 { a << n } else { a >> n }))
}

fn bit_at(mac: &mut Mac, args: &mut Args) -> (u32, u8) {
    let at = args.long(mac);
    let n = args.long(mac);
    (at + n / 8, 0x80 >> (n & 7))
}

/// `BitTst(bytePtr, bitNum): Boolean` (`$A85D`).
#[allow(clippy::unnecessary_wraps)]
pub fn bit_tst(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (at, bit) = bit_at(mac, args);
    Ok(Answer::Boolean(mac.byte(at) & bit != 0))
}

/// `BitSet(bytePtr, bitNum)` (`$A85E`).
#[allow(clippy::unnecessary_wraps)]
pub fn bit_set(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (at, bit) = bit_at(mac, args);
    let b = mac.byte(at) | bit;
    mac.set_byte(at, b);
    Ok(Answer::Nothing)
}

/// `BitClr(bytePtr, bitNum)` (`$A85F`).
#[allow(clippy::unnecessary_wraps)]
pub fn bit_clr(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (at, bit) = bit_at(mac, args);
    let b = mac.byte(at) & !bit;
    mac.set_byte(at, b);
    Ok(Answer::Nothing)
}

/// `HiWord(x): INTEGER` (`$A86A`).
#[allow(clippy::unnecessary_wraps)]
pub fn hi_word(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let a = args.long(mac);
    Ok(Answer::Word((a >> 16) as u16))
}

/// `LoWord(x): INTEGER` (`$A86B`).
#[allow(clippy::unnecessary_wraps)]
pub fn lo_word(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let a = args.long(mac);
    Ok(Answer::Word(a as u16))
}

// The Toolbox Utilities' handle copying: register-based, the result in D0
// [documented: Inside Macintosh I, "The Operating System Utilities"].

const MEM_FULL: i32 = -108;

/// A new handle holding `bytes`, or `memFullErr`.
fn handle_of(mac: &mut Mac, bytes: &[u8]) -> Option<u32> {
    let h = mac.new_handle_of(bytes.len() as u32, false)?;
    let block = mac.deref(h);
    mac.set_bytes(block, bytes);
    Some(h)
}

#[allow(clippy::unnecessary_wraps)]
fn answer(mac: &mut Mac, err: i32) -> Result<Answer, Stop> {
    mac.cpu.registers.d[0] = err as u32;
    Ok(Answer::Nothing)
}

/// `HandToHand` (`$A9E1`): A0 a handle; a copy of it in A0.
pub fn hand_to_hand(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let h = mac.cpu.registers.a[0];
    let size = mac.handle_size(h).unwrap_or(0);
    let bytes = mac.bytes(mac.deref(h), size as usize);
    match handle_of(mac, &bytes) {
        Some(new) => {
            mac.cpu.registers.a[0] = new;
            answer(mac, 0)
        }
        None => answer(mac, MEM_FULL),
    }
}

/// `PtrToXHand` (`$A9E2`): A0 the bytes, A1 an existing handle, D0 how
/// many; the handle made a copy of them.
pub fn ptr_to_x_hand(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let (src, h, size) = (
        mac.cpu.registers.a[0],
        mac.cpu.registers.a[1],
        mac.cpu.registers.d[0],
    );
    let bytes = mac.bytes(src, size as usize);
    if mac.resize_handle(h, size) != 0 {
        return answer(mac, MEM_FULL);
    }
    let block = mac.deref(h);
    mac.set_bytes(block, &bytes);
    mac.cpu.registers.a[0] = h;
    answer(mac, 0)
}

/// `PtrToHand` (`$A9E3`): A0 the bytes, D0 how many; a new handle of them
/// in A0.
pub fn ptr_to_hand(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let (src, size) = (mac.cpu.registers.a[0], mac.cpu.registers.d[0]);
    let bytes = mac.bytes(src, size as usize);
    match handle_of(mac, &bytes) {
        Some(new) => {
            mac.cpu.registers.a[0] = new;
            answer(mac, 0)
        }
        None => answer(mac, MEM_FULL),
    }
}

/// Bytes put at a handle's end.
fn append(mac: &mut Mac, h: u32, bytes: &[u8]) -> Result<Answer, Stop> {
    let size = mac.handle_size(h).unwrap_or(0);
    if mac.resize_handle(h, size + bytes.len() as u32) != 0 {
        return answer(mac, MEM_FULL);
    }
    let block = mac.deref(h);
    mac.set_bytes(block + size, bytes);
    mac.cpu.registers.a[0] = h;
    answer(mac, 0)
}

/// `HandAndHand` (`$A9E4`): A0's handle's bytes put at the end of A1's.
pub fn hand_and_hand(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let (from, to) = (mac.cpu.registers.a[0], mac.cpu.registers.a[1]);
    let size = mac.handle_size(from).unwrap_or(0);
    let bytes = mac.bytes(mac.deref(from), size as usize);
    append(mac, to, &bytes)
}

/// `PtrAndHand` (`$A9EF`): D0 bytes at A0 put at the end of A1's handle.
pub fn ptr_and_hand(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let (src, to, size) = (
        mac.cpu.registers.a[0],
        mac.cpu.registers.a[1],
        mac.cpu.registers.d[0],
    );
    let bytes = mac.bytes(src, size as usize);
    append(mac, to, &bytes)
}

/// `FixRatio(numer, denom: INTEGER): Fixed` (`$A869`): the quotient, 16.16;
/// by nought, the largest of its sign [documented: Inside Macintosh I-467].
pub fn fix_ratio(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let numer = i64::from(args.signed(mac));
    let denom = i64::from(args.signed(mac));
    let q = if denom == 0 {
        if numer < 0 {
            i64::from(i32::MIN) + 1
        } else {
            i64::from(i32::MAX)
        }
    } else {
        (numer << 16) / denom
    };
    Ok(Answer::Long(
        q.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32 as u32,
    ))
}

/// `FixMul(a, b: Fixed): Fixed` (`$A868`): the product, 16.16, its
/// fraction rounded.
pub fn fix_mul(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let a = i64::from(args.long(mac) as i32);
    let b = i64::from(args.long(mac) as i32);
    let p = (a * b + 0x8000) >> 16;
    Ok(Answer::Long(
        p.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32 as u32,
    ))
}

/// `FixRound(x: Fixed): INTEGER` (`$A86C`): to the nearest integer, a half
/// up.
pub fn fix_round(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let x = args.long(mac) as i32;
    Ok(Answer::Word(((x.wrapping_add(0x8000)) >> 16) as u16))
}

/// `StuffHex(thingPtr, s)` (`$A866`): the string's hex digits, two to a
/// byte, written from `thingPtr`; an odd last digit is the high half of a
/// byte [documented: Inside Macintosh I-195].
pub fn stuff_hex(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let at = args.long(mac);
    let s = mac.pstring(args.long(mac));
    let digit = |c: u8| (c as char).to_digit(16).unwrap_or(0) as u8;
    for (i, pair) in s.chunks(2).enumerate() {
        let hi = digit(pair[0]);
        let lo = pair.get(1).map_or(0, |&c| digit(c));
        mac.set_byte(at + i as u32, hi << 4 | lo);
    }
    Ok(Answer::Nothing)
}

/// `Munger(h, offset, ptr1, len1, ptr2, len2)` (`$A9E0`): a handle's bytes
/// searched, from `offset`, for `len1` bytes at `ptr1`, and the first found
/// replaced by `len2` at `ptr2`; the offset just past the replacement, or a
/// negative one where nothing is found [documented: Inside Macintosh
/// I-468]:
///
/// - `ptr1` nil: the `len1` bytes at `offset` replaced, found or not -- the
///   rest of the handle where `len1` is negative;
/// - `len1` 0: `ptr2`'s bytes put in at `offset`;
/// - `ptr2` nil: nothing replaced; the offset where the target was found.
pub fn munger(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let offset = args.long(mac) as i32;
    let ptr1 = args.long(mac);
    let len1 = args.long(mac) as i32;
    let ptr2 = args.long(mac);
    let len2 = args.long(mac) as i32;
    let size = mac.handle_size(h).unwrap_or(0) as usize;
    let data = mac.bytes(mac.deref(h), size);
    let Ok(start) = usize::try_from(offset) else {
        return Ok(Answer::Long(-1i32 as u32));
    };
    if start > size {
        return Ok(Answer::Long(-1i32 as u32));
    }
    let (at, len) = if ptr1 == 0 {
        let len = if len1 < 0 {
            size - start
        } else {
            (len1 as usize).min(size - start)
        };
        (start, len)
    } else {
        let target = mac.bytes(ptr1, len1.max(0) as usize);
        if target.is_empty() {
            (start, 0)
        } else {
            match data[start..]
                .windows(target.len())
                .position(|w| w == target.as_slice())
            {
                Some(p) => (start + p, target.len()),
                None => return Ok(Answer::Long(-1i32 as u32)),
            }
        }
    };
    if ptr2 == 0 {
        return Ok(Answer::Long(at as u32));
    }
    let with = mac.bytes(ptr2, len2.max(0) as usize);
    let mut out = data[..at].to_vec();
    out.extend_from_slice(&with);
    out.extend_from_slice(&data[at + len..]);
    if mac.resize_handle(h, out.len() as u32) != 0 {
        return Ok(Answer::Long(-1i32 as u32));
    }
    let p = mac.deref(h);
    mac.set_bytes(p, &out);
    Ok(Answer::Long((at + with.len()) as u32))
}

/// A Mac Roman character without its marks, for `CmpString`'s `,MARKS`:
/// the accented letters as their plain ones.
fn unmarked(c: u8) -> u8 {
    const FROM: &[u8] = b"\x80\x81\x82\x83\x84\x85\x86\x87\x88\x89\x8A\x8B\x8C\x8D\x8E\x8F\x90\x91\x92\x93\x94\x95\x96\x97\x98\x99\x9A\x9B\x9C\x9D\x9E\x9F\xCB\xCC\xCD";
    const TO: &[u8] = b"AACENOUaaaaaaceeeeiiiinooooouuuuAAO";
    FROM.iter().position(|&x| x == c).map_or(c, |i| TO[i])
}

/// `CmpString` (`$A03C`, `EqualString`): A0's string, D0's high word long,
/// against A1's, D0's low word long; D0 nought where they are equal, 1
/// where not. Case is ignored unless the trap's `,CASE` bit (10) is set;
/// marks are not, unless its `,MARKS` bit (9) is [documented: Inside
/// Macintosh II-377]. Not yet probed: case folds ASCII only.
pub fn cmp_string(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let d0 = mac.cpu.registers.d[0];
    let a = mac.bytes(mac.cpu.registers.a[0], (d0 >> 16) as usize);
    let b = mac.bytes(mac.cpu.registers.a[1], (d0 & 0xFFFF) as usize);
    let fold = |c: u8| {
        let c = if flags & 1 != 0 { unmarked(c) } else { c };
        if flags & 2 != 0 {
            c
        } else {
            c.to_ascii_uppercase()
        }
    };
    let equal = a.len() == b.len() && a.iter().zip(&b).all(|(&x, &y)| fold(x) == fold(y));
    mac.cpu.registers.d[0] = u32::from(!equal);
    Ok(())
}

/// `UprString` (`$A054`): A0's D0 characters made capitals, in place; with
/// `,MARKS` (bit 9) their marks taken away too [documented: Inside
/// Macintosh II-377]. Not yet probed: ASCII letters only.
pub fn upr_string(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let at = mac.cpu.registers.a[0];
    let len = (mac.cpu.registers.d[0] & 0xFFFF) as usize;
    let mut s = mac.bytes(at, len);
    for c in &mut s {
        if flags & 1 != 0 {
            *c = unmarked(*c);
        }
        *c = c.to_ascii_uppercase();
    }
    mac.set_bytes(at, &s);
    Ok(())
}

/// `RelString` (`$A050`): A0's string, D0's high word long, against A1's,
/// D0's low word long, ordered: D0 -1, 0 or 1 as the first sorts before,
/// with or after the second; case and marks as `CmpString` takes them
/// [documented: Inside Macintosh IV-79]. Not yet probed: ASCII order.
pub fn rel_string(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let d0 = mac.cpu.registers.d[0];
    let a = mac.bytes(mac.cpu.registers.a[0], (d0 >> 16) as usize);
    let b = mac.bytes(mac.cpu.registers.a[1], (d0 & 0xFFFF) as usize);
    let fold = |c: u8| {
        let c = if flags & 1 != 0 { unmarked(c) } else { c };
        if flags & 2 != 0 {
            c
        } else {
            c.to_ascii_uppercase()
        }
    };
    let order = a.iter().map(|&c| fold(c)).cmp(b.iter().map(|&c| fold(c)));
    mac.cpu.registers.d[0] = order as i32 as u32;
    Ok(())
}

/// `NewString(theString): StringHandle` (`$A906`): a handle holding a copy
/// of the string [documented: Inside Macintosh I-468].
pub fn new_string(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let s = mac.pstring(args.long(mac));
    let Some(h) = mac.new_handle_of(s.len() as u32 + 1, false) else {
        return Ok(Answer::Long(0));
    };
    let p = mac.deref(h);
    mac.set_byte(p, s.len() as u8);
    mac.set_bytes(p + 1, &s);
    Ok(Answer::Long(h))
}

/// `SetString(h, theString)` (`$A907`): the handle made to hold the string,
/// sized to it [documented: Inside Macintosh I-468].
pub fn set_string(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let s = mac.pstring(args.long(mac));
    if mac.resize_handle(h, s.len() as u32 + 1) == 0 {
        let p = mac.deref(h);
        mac.set_byte(p, s.len() as u8);
        mac.set_bytes(p + 1, &s);
    }
    Ok(Answer::Nothing)
}
