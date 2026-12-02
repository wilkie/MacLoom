//! The Binary-Decimal Conversion Package (`_Pack7`, `$A9EE`), which a Mac
//! Plus keeps in its ROM: MacLoom's own, where no `PACK 7` is loaded. The
//! selector is the word on top of the stack.
//!
//! * 0 `NumToString`: D0's long as decimal, a minus sign if it is
//!   negative, into the string A0 points at.
//! * 1 `StringToNum`: the string A0 points at, an optional sign then
//!   digits, into D0. Like the ROM's, it does not check the digits: each
//!   character adds `c - '0'` to ten times the number so far [documented:
//!   Inside Macintosh I-490].
//!
//! * 2 `PStr2Dec`, 4 `CStr2Dec`: a Pascal string from a 1-based index, a
//!   C string from a 0-based one, scanned for a number into a decimal
//!   record (`str_to_dec`) [measured: `decstr` `str2dec`, `cstr2dec`].
//! * 3 `Dec2Str`: a decimal record as text, floating or fixed
//!   (`dec_to_str`) [measured: `decstr` `dec2str`].
//!
//! Each of 2 to 4 takes its parameters' addresses, as SANE's interface
//! passes them, and pops them.

use crate::mac::{Mac, Stop};

/// `_Pack7`, entered from the Package Manager: the selector on top of the
/// stack; `after` the caller's return, where the call was not auto-pop.
pub fn pack7(mac: &mut Mac, after: u32, auto_pop: bool) -> Result<(), Stop> {
    let ret = if auto_pop { mac.pop_long() } else { after };
    let sp = mac.cpu.registers.sp();
    let selector = mac.word(sp);
    match selector {
        0 => {
            let n = mac.cpu.registers.d[0] as i32;
            let at = mac.cpu.registers.a[0];
            let s = n.to_string().into_bytes();
            mac.set_byte(at, s.len() as u8);
            mac.set_bytes(at + 1, &s);
        }
        1 => {
            let s = mac.pstring(mac.cpu.registers.a[0]);
            mac.cpu.registers.d[0] = string_to_num(&s) as u32;
        }
        2 | 4 => {
            let valid_at = mac.long(sp + 2);
            let d = mac.long(sp + 6);
            let index_at = mac.long(sp + 10);
            let s_at = mac.long(sp + 14);
            let index = mac.word(index_at) as i16;
            let (text, start) = if selector == 2 {
                (mac.pstring(s_at), i32::from(index) - 1)
            } else {
                let mut t = Vec::new();
                while t.len() < 0x7FFF && mac.byte(s_at + t.len() as u32) != 0 {
                    t.push(mac.byte(s_at + t.len() as u32));
                }
                (t, i32::from(index))
            };
            let scan = str_to_dec(&text, start.max(0) as usize);
            mac.set_byte(d, u8::from(scan.neg));
            mac.set_byte(d + 1, 0);
            mac.set_word(d + 2, scan.exp as u16);
            // The significand begins as SANE's NaN of a bad string, and
            // the digits are written over it: a short one leaves the rest
            // [measured: "123" leaves `03 31 32 33 31 31`].
            mac.set_bytes(d + 4, b"\x05N0011");
            if let Some(sig) = &scan.sig {
                mac.set_bytes(d + 5, &scan.written);
                mac.set_byte(d + 4, sig.len() as u8);
            }
            if let Some(end) = scan.end {
                let base = i32::from(selector == 2);
                mac.set_word(index_at, (end as i32 + base) as u16);
            }
            mac.set_byte(valid_at, u8::from(scan.valid));
            mac.cpu.registers.set_sp(sp + 18);
            mac.cpu.registers.pc = ret;
            return Ok(());
        }
        3 => {
            let s_at = mac.long(sp + 2);
            let d = mac.long(sp + 6);
            let f = mac.long(sp + 10);
            let style = mac.byte(f);
            let digits = mac.word(f + 2) as i16;
            let neg = mac.byte(d) != 0;
            let exp = mac.word(d + 2) as i16;
            let n = mac.byte(d + 4);
            let sig = mac.bytes(d + 5, usize::from(n.min(20)));
            let out = dec_to_str(style != 0, digits, neg, exp, &sig);
            mac.set_byte(s_at, out.len() as u8);
            mac.set_bytes(s_at + 1, &out);
            mac.cpu.registers.set_sp(sp + 14);
            mac.cpu.registers.pc = ret;
            return Ok(());
        }
        s => {
            return Err(Stop::Unsupported(format!("_Pack7 selector {s}")));
        }
    }
    mac.cpu.registers.set_sp(sp + 2);
    mac.cpu.registers.pc = ret;
    Ok(())
}

/// What `str_to_dec` found: where the number ends (none, if there is no
/// number), whether the whole rest of the string could begin one, the
/// sign, the exponent, the significand (none: the bad string's NaN), and
/// the characters written where it goes -- trailing zeros too, which its
/// length leaves out.
#[derive(Debug, PartialEq)]
struct Scan {
    end: Option<usize>,
    valid: bool,
    neg: bool,
    exp: i16,
    sig: Option<Vec<u8>>,
    written: Vec<u8>,
}

/// The longest number at `start` in `text`, as SANE scans one
/// [measured: `decstr` `str2dec`]:
///
/// - spaces and tabs (no other blanks) passed over, then a sign;
/// - `INF`, or `NAN` and an optional `(code)` (its code's low byte, the
///   significand `N40` and it in hex), in either case; or
/// - digits with at most one point, at least one digit, then an optional
///   exponent: `e` or `E`, a sign, digits -- its value no more than 8192;
/// - the significand without leading or trailing zeros (`0` for zero, its
///   exponent 0), each fraction digit one off the exponent; past 19
///   digits, each further digit -- point or not -- one more on it and `OR`ed
///   into a 20th character; zeros held back until a later digit is not one;
/// - `valid` where scanning ran to the end of the string -- the rest could
///   begin a number.
// One scan, read top to bottom: its lines allowed.
#[allow(clippy::too_many_lines)]
fn str_to_dec(text: &[u8], start: usize) -> Scan {
    let len = text.len();
    let at = |i: usize| text.get(i).copied();
    let mut i = start.min(len);
    while matches!(at(i), Some(b' ' | b'\t')) {
        i += 1;
    }
    let mut neg = false;
    if let Some(c @ (b'+' | b'-')) = at(i) {
        neg = c == b'-';
        i += 1;
    }
    let none = |valid| Scan {
        end: None,
        valid,
        neg,
        exp: 0,
        sig: None,
        written: Vec::new(),
    };
    // A word: how much of it is there, case aside.
    let word = |i: usize, w: &[u8]| {
        w.iter()
            .enumerate()
            .take_while(|&(k, c)| at(i + k).is_some_and(|x| x.to_ascii_uppercase() == *c))
            .count()
    };
    match at(i).map(|c| c.to_ascii_uppercase()) {
        Some(b'I') => {
            let k = word(i, b"INF");
            if k < 3 {
                return none(i + k == len);
            }
            let end = i + 3;
            return Scan {
                end: Some(end),
                valid: end == len,
                neg,
                exp: 0,
                sig: Some(b"I".to_vec()),
                written: b"I".to_vec(),
            };
        }
        Some(b'N') => {
            let k = word(i, b"NAN");
            if k < 3 {
                return none(i + k == len);
            }
            let mut end = i + 3;
            let mut code = 0u32;
            let mut valid = end == len;
            if at(end) == Some(b'(') {
                let mut j = end + 1;
                let mut n = 0u32;
                while let Some(c @ b'0'..=b'9') = at(j) {
                    n = (n * 10 + u32::from(c - b'0')).min(0xFFFF);
                    j += 1;
                }
                if at(j) == Some(b')') && j > end + 1 {
                    code = n & 0xFF;
                    end = j + 1;
                    valid = end == len;
                } else {
                    valid = j == len;
                }
            }
            let sig = format!("N40{code:02X}").into_bytes();
            return Scan {
                end: Some(end),
                valid,
                neg,
                exp: 0,
                written: sig.clone(),
                sig: Some(sig),
            };
        }
        _ => {}
    }
    // The significand.
    let mut sig: Vec<u8> = Vec::new();
    let mut written: Vec<u8> = Vec::new();
    let mut exp: i32 = 0;
    let mut pending = 0;
    let mut point = false;
    let mut digits = 0;
    let emit = |sig: &mut Vec<u8>, exp: &mut i32, c: u8| {
        if sig.len() < 19 {
            sig.push(c);
        } else {
            if sig.len() == 19 {
                sig.push(c);
            } else {
                sig[19] |= c;
            }
            *exp += 1;
        }
    };
    loop {
        match at(i) {
            Some(c @ b'0'..=b'9') => {
                digits += 1;
                if point {
                    exp -= 1;
                }
                if c == b'0' {
                    if !sig.is_empty() {
                        pending += 1;
                        // Written as read, left out of the length later
                        // [measured: "000123.4500" leaves `00` after].
                        let k = sig.len() + pending as usize - 1;
                        if k < 20 && written.len() <= k {
                            written.resize(k, b'0');
                            written.push(b'0');
                        }
                    }
                } else {
                    for _ in 0..pending {
                        emit(&mut sig, &mut exp, b'0');
                    }
                    pending = 0;
                    emit(&mut sig, &mut exp, c);
                    let n = sig.len();
                    if written.len() < n {
                        written.resize(n, 0);
                    }
                    written[..n].copy_from_slice(&sig);
                }
            }
            Some(b'.') if !point => point = true,
            _ => break,
        }
        i += 1;
    }
    if digits == 0 {
        return none(i == len);
    }
    exp += pending;
    let mut end = i;
    let mut valid = i == len;
    if let Some(b'e' | b'E') = at(i) {
        let mut j = i + 1;
        let mut eneg = false;
        if let Some(c @ (b'+' | b'-')) = at(j) {
            eneg = c == b'-';
            j += 1;
        }
        let mut e = 0i32;
        let first = j;
        while let Some(c @ b'0'..=b'9') = at(j) {
            e = (e * 10 + i32::from(c - b'0')).min(8192);
            j += 1;
        }
        if j > first {
            end = j;
            valid = j == len;
            exp += if eneg { -e } else { e };
        } else {
            valid = j == len;
        }
    }
    if sig.is_empty() {
        sig.push(b'0');
        written.clone_from(&sig);
        exp = 0;
    }
    Scan {
        end: Some(end),
        valid,
        neg,
        exp: exp.clamp(-32768, 32767) as i16,
        sig: Some(sig),
        written,
    }
}

/// A decimal record as text [measured: `decstr` `dec2str`]:
///
/// - no significand: `?`; `I`, infinity: `INF`; `N`, a NaN: `NAN(ddd)`,
///   its code the low byte of the hex digits after the `N`; a first digit
///   `0`, zero, whatever follows;
/// - floating: a space or a minus, the first digit, a point and the rest
///   padded with zeros to `digits` in all, `e`, the exponent's sign and it;
/// - fixed: a minus or nothing, the integer part (`0` for none), a point and
///   the fraction padded with zeros to `digits` -- none where there is
///   neither;
/// - the digits are not checked; anything over 80 characters is `?`.
fn dec_to_str(fixed: bool, digits: i16, neg: bool, exp: i16, sig: &[u8]) -> Vec<u8> {
    let Some(&first) = sig.first() else {
        return b"?".to_vec();
    };
    let mut out = Vec::new();
    if neg {
        out.push(b'-');
    } else if !fixed {
        out.push(b' ');
    }
    let digits = usize::try_from(digits).unwrap_or(0);
    match first {
        b'I' => out.extend_from_slice(b"INF"),
        b'N' => {
            let code = sig[1..]
                .iter()
                .take(4)
                .map_while(|&c| (c as char).to_digit(16))
                .fold(0u32, |a, d| a * 16 + d)
                & 0xFF;
            out.extend_from_slice(format!("NAN({code:03})").as_bytes());
        }
        _ => {
            let zero = first == b'0';
            let (sig, exp) = if zero {
                (&b"0"[..], 0)
            } else {
                (sig, i32::from(exp))
            };
            if fixed {
                let n = sig.len() as i32;
                if exp >= 0 {
                    out.extend_from_slice(sig);
                    out.extend(std::iter::repeat_n(b'0', exp as usize));
                    if digits > 0 {
                        out.push(b'.');
                        out.extend(std::iter::repeat_n(b'0', digits));
                    }
                } else {
                    let p = n + exp;
                    let mut frac = Vec::new();
                    if p > 0 {
                        out.extend_from_slice(&sig[..p as usize]);
                        frac.extend_from_slice(&sig[p as usize..]);
                    } else {
                        out.push(b'0');
                        frac.extend(std::iter::repeat_n(b'0', (-p) as usize));
                        frac.extend_from_slice(sig);
                    }
                    let want = digits.max(frac.len());
                    frac.resize(want, b'0');
                    out.push(b'.');
                    out.extend_from_slice(&frac);
                }
            } else {
                out.push(sig[0]);
                let mut rest = sig[1..].to_vec();
                rest.resize(rest.len().max(digits.saturating_sub(1)), b'0');
                if !rest.is_empty() {
                    out.push(b'.');
                    out.extend_from_slice(&rest);
                }
                let e = exp + sig.len() as i32 - 1;
                out.extend_from_slice(
                    format!("e{}{}", if e < 0 { '-' } else { '+' }, e.abs()).as_bytes(),
                );
            }
        }
    }
    if out.len() > 80 {
        return b"?".to_vec();
    }
    out
}

/// `StringToNum`'s arithmetic.
fn string_to_num(s: &[u8]) -> i32 {
    let (neg, digits) = match s.first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let v = digits.iter().fold(0i32, |v, &c| {
        v.wrapping_mul(10).wrapping_add(i32::from(c) - 0x30)
    });
    if neg { v.wrapping_neg() } else { v }
}

#[cfg(test)]
mod tests {
    use super::string_to_num;

    #[test]
    fn strings() {
        assert_eq!(string_to_num(b"123"), 123);
        assert_eq!(string_to_num(b"-45"), -45);
        assert_eq!(string_to_num(b"+7"), 7);
        assert_eq!(string_to_num(b""), 0);
    }
}
