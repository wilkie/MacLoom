//! The Script Manager's `_ScriptUtil` (`$A8B5`), as a Plus with Roman alone
//! answers it: the selector (a long, last pushed) says how many bytes of
//! parameters lie under it (its second byte) and how many of result (its
//! first, less $80) [documented: Inside Macintosh V, "The Script
//! Manager"]. Every script is Roman (0), every character one byte.
//!
//! `Char2Pixel` and `Pixel2Char` measure in the port's font [measured:
//! `charpix`]; `direction` is passed over, as Roman's.
//!
//! `InitDateCache` fills its record as the Mac's does, as far as it is
//! not the Script Manager's own [measured: `scriptsel`].
//!
//! Not yet: the other selectors that measure and draw text (`DrawJust`,
//! `PortionText` ...), `CharType`, `Transliterate`, `FindWord`
//! -- each stops MacLoom by name until a program asks for it.

use crate::dispatch::{Answer, Args};
use crate::mac::{Mac, Stop};

/// `GetEnvirons(verb)`'s answers, verbs 0 to 34 by twos, on the Plus
/// under System 6.0.8 [measured: `scriptvars` `env`]: `smVersion` $0230,
/// `smMunged` 2, `smEnabled` 1, `smFontForce` and `smIntlForce` $FF,
/// `smSysRef` the System Folder's working directory, `smCharPortion` $199.
/// `smPrint` (16) and `smKeySwap` (28) are addresses in the Mac's memory
/// -- a routine and a handle MacLoom has not got -- answered 0 (a known
/// gap).
const ENVIRONS: [u32; 18] = [
    0x0230, 2, 1, 0, 0xFF, 0xFF, 0, 0, 0, 0, 0, 0, 0x8023, 0, 0, 0, 0, 0x199,
];

/// `GetScript(smRoman, verb)`'s answers, verbs 0 to 40 by twos [measured:
/// `scriptvars` `get`]: its version $0101, `smScriptMunged` 1, enabled $FF,
/// the application font 3, flags 7, its creator 'ZSYS'. `smScriptPrint`
/// (36) and `smScriptTrap` (38) are the Mac's addresses, answered 0 (a
/// known gap).
const ROMAN: [u32; 21] = [
    0x0101,
    1,
    0xFF,
    0,
    0,
    0,
    0,
    3,
    0,
    0,
    0,
    7,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0x5A53_5953,
];

/// `smBadVerb` and `smScriptNotInstalled`... as the Plus answers them
/// [measured: `scriptvars` `setenv`, past verb 34, and `set` of script 1].
const BAD_VERB: i16 = -1;
const NOT_INSTALLED: i16 = -2;

/// A variable as a program finds it: what it set, else the table's; past
/// the table, nought.
fn variable(mac: &Mac, script: i16, verb: u16) -> u32 {
    if let Some(&v) = mac.script_vars.get(&(script, verb)) {
        return v;
    }
    let table: &[u32] = match script {
        -1 => &ENVIRONS,
        0 => &ROMAN,
        _ => &[],
    };
    table.get(usize::from(verb / 2)).copied().unwrap_or(0)
}

/// The text's character edges in the port's font: 0, then each
/// character's right edge, `slop` pixels spread over its spaces
/// [measured: `charpix`, one space taking all 7; spread evenly over more,
/// the remainder to the first, inferred].
fn edges(mac: &mut Mac, text: u32, len: i16, slop: i16) -> Result<Vec<i32>, Stop> {
    let bytes = mac.bytes(text, usize::try_from(len.max(0)).unwrap_or(0));
    let spaces = bytes.iter().fold(0, |n, &c| n + i32::from(c == b' '));
    let mut extra = i32::from(slop);
    let mut seen = 0;
    let mut x = 0;
    let mut out = vec![0];
    for &c in &bytes {
        x += i32::from(mac.text_width(&[c])?);
        if c == b' ' && spaces > 0 {
            seen += 1;
            let share = extra / (spaces - seen + 1);
            x += share;
            extra -= share;
        }
        out.push(x);
    }
    Ok(out)
}

/// `Pixel2Char`'s offset and `leftSide` for a pixel [measured: `charpix`
/// `p2c`]: at or before the start, offset 0 and false; within a character
/// (its left edge excluded, its right included), the edge nearer, the left
/// on a tie -- with `leftSide` true where it is the left; past the end, the
/// end and true.
fn pixel_to_char(edges: &[i32], pixel: i32) -> (usize, bool) {
    if pixel <= 0 {
        return (0, false);
    }
    for c in 0..edges.len() - 1 {
        let (l, r) = (edges[c], edges[c + 1]);
        if pixel > l && pixel <= r {
            return if pixel - l <= r - pixel {
                (c, true)
            } else {
                (c + 1, false)
            };
        }
    }
    (edges.len() - 1, true)
}

pub fn script_util(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let selector = args.long(mac);
    let sp = mac.cpu.registers.sp();
    let params = (selector >> 16) & 0xFF;
    let result = (selector >> 24) & 0x7F;
    let routine = selector as u16;
    // The parameters, in the order pushed: the first deepest, `back` bytes
    // from the last's end.
    let word_at = |mac: &Mac, back: u32| mac.word(sp + 4 + params - back);
    let long_at = |mac: &Mac, back: u32| mac.long(sp + 4 + params - back);
    let value: u32 = match routine {
        // GetEnvirons(verb).
        0x0008 => variable(mac, -1, word_at(mac, 2)),
        // SetEnvirons(verb, param): kept, for the verbs there are.
        0x000A => {
            let (verb, param) = (word_at(mac, 2), long_at(mac, 6));
            if verb <= 34 && verb % 2 == 0 {
                mac.script_vars.insert((-1, verb), param);
                0
            } else {
                u32::from(BAD_VERB as u16)
            }
        }
        // GetScript(script, verb): Roman's; another script's nought.
        0x000C => variable(mac, word_at(mac, 2) as i16, word_at(mac, 4)),
        // SetScript(script, verb, param): kept for Roman; another script
        // not installed.
        0x000E => {
            let (script, verb, param) = (word_at(mac, 2) as i16, word_at(mac, 4), long_at(mac, 8));
            if script == 0 {
                mac.script_vars.insert((0, verb), param);
                0
            } else {
                u32::from(NOT_INSTALLED as u16)
            }
        }
        // Char2Pixel(textBuf, textLen, slop, offset, direction).
        0x0016 => {
            let text = long_at(mac, 4);
            let len = word_at(mac, 6) as i16;
            let (slop, offset) = (word_at(mac, 8) as i16, word_at(mac, 10) as i16);
            let edges = edges(mac, text, len, slop)?;
            let i = usize::try_from(offset.max(0))
                .unwrap_or(0)
                .min(edges.len() - 1);
            u32::from(edges[i] as u16)
        }
        // Pixel2Char(textBuf, textLen, slop, pixelWidth, VAR leftSide).
        0x0014 => {
            let text = long_at(mac, 4);
            let len = word_at(mac, 6) as i16;
            let (slop, pixel) = (word_at(mac, 8) as i16, word_at(mac, 10) as i16);
            let left_at = long_at(mac, 14);
            let edges = edges(mac, text, len, slop)?;
            let (offset, left) = pixel_to_char(&edges, i32::from(pixel));
            mac.set_byte(left_at, u8::from(left));
            offset as u32
        }
        // InitDateCache(theCache).
        0xFFF8 => {
            init_date_cache(mac, long_at(mac, 4));
            0
        }
        // FontScript, IntlScript, KeyScript, Font2Script: Roman; CharByte:
        // a one-byte character. TruncString ($FFE0), which this System's
        // Script Manager has not: the string left whole, the answer
        // nought, the parameters popped [measured: `truncstr`; observed:
        // the BBEdit updaters' "Select" button].
        0x0000 | 0x0002 | 0x0004 | 0x0006 | 0x0010 | 0xFFE0 => 0,
        _ => {
            return Err(Stop::Unsupported(format!(
                "_ScriptUtil selector ${selector:08X}"
            )));
        }
    };
    let at = sp + 4 + params;
    match result {
        2 => mac.set_word(at, value as u16),
        4 => mac.set_long(at, value),
        _ => {}
    }
    mac.cpu.registers.set_sp(at);
    Ok(Answer::Nothing)
}

/// `InitDateCache(theCache)`: the record, 512 bytes, filled for
/// `String2Date` and `String2Time` -- the clock's date as a `LongDateRec`
/// at 2 (its last reserved word left), 1 January 1904 as one at 30, then
/// from 58 the days' and months' names from the System's `INTL` 1 in
/// capitals and its `INTL` 0's evening and morning strings, each a string
/// in 16 bytes, the rest of each left [measured: `scriptsel`, the record
/// read out by hand; the answer noErr, the record written]. What follows,
/// the Script Manager's own, is not.
fn init_date_cache(mac: &mut Mac, at: u32) {
    long_date(mac, at + 2, mac.long(crate::devices::TIME));
    long_date(mac, at + 30, 0);
    let system = crate::managers::disk::SYSTEM_REFNUM;
    let resource = |mac: &Mac, id: i16| {
        mac.fork_of(system)
            .and_then(|f| f.get(macloom_rsrc::OsType(*b"INTL"), id))
            .map(|r| r.data.clone())
            .unwrap_or_default()
    };
    let (intl0, intl1) = (resource(mac, 0), resource(mac, 1));
    let mut names: Vec<Vec<u8>> = (0..19)
        .map(|i| {
            let s = intl1.get(i * 16..i * 16 + 16).unwrap_or(&[0; 16]);
            let n = usize::from(s[0].min(15));
            s[1..=n].to_vec()
        })
        .collect();
    // mornStr at 12, eveStr at 16: four characters, " AM" and a nought
    // in this System's; spaces and noughts left off either end.
    for from in [16, 12] {
        let s = intl0.get(from..from + 4).unwrap_or(&[0; 4]);
        let blank = |c: &&u8| **c == b' ' || **c == 0;
        let mut name: Vec<u8> = s.iter().skip_while(blank).copied().collect();
        while name.last().is_some_and(|c| *c == b' ' || *c == 0) {
            name.pop();
        }
        names.push(name);
    }
    for (i, name) in names.iter().enumerate() {
        let to = at + 58 + 16 * i as u32;
        mac.set_byte(to, name.len() as u8);
        let upper: Vec<u8> = name.iter().map(u8::to_ascii_uppercase).collect();
        mac.set_bytes(to + 1, &upper);
    }
}

/// A `LongDateRec` for `secs`, all but its last reserved word: era,
/// year, month, day, hour, minute, second, day of the week, day of the
/// year, week of the year (the week 1 January is in the first), pm.
fn long_date(mac: &mut Mac, at: u32, secs: u32) {
    let [year, month, day, hour, minute, second, weekday] = crate::devices::date_of(secs);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let before = [0u16, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let yday = before[usize::from(month - 1)] + day + u16::from(leap && month > 2);
    let jan1 = (weekday + 7 * 53 - (yday - 1) - 1) % 7 + 1;
    let week = (yday - 1 + jan1 - 1) / 7 + 1;
    let words = [
        0,
        year,
        month,
        day,
        hour,
        minute,
        second,
        weekday,
        yday,
        week,
        u16::from(hour >= 12),
        0,
        0,
    ];
    for (i, w) in words.iter().enumerate() {
        mac.set_word(at + 2 * i as u32, *w);
    }
}
