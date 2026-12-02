//! The Script Manager's `_ScriptUtil` (`$A8B5`), as a Plus with Roman alone
//! answers it: the selector (a long, last pushed) says how many bytes of
//! parameters lie under it (its second byte) and how many of result (its
//! first, less $80) [documented: Inside Macintosh V, "The Script
//! Manager"]. Every script is Roman (0), every character one byte.
//!
//! Not yet: the selectors that measure and draw text (`Pixel2Char`,
//! `Char2Pixel`, `DrawJust` ...), `CharType`, `Transliterate`, `FindWord`
//! -- each stops MacLoom by name until a program asks for it.

use crate::dispatch::{Answer, Args};
use crate::mac::{Mac, Stop};

/// `GetEnvirons`' verbs answered otherwise than 0: `smEnabled`, one
/// script; `smVersion` [inferred: System 6.0.x's Script Manager 2.0].
const SM_VERSION: u16 = 0;
const SM_ENABLED: u16 = 4;

pub fn script_util(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let selector = args.long(mac);
    let sp = mac.cpu.registers.sp();
    let params = (selector >> 16) & 0xFF;
    let result = (selector >> 24) & 0x7F;
    let routine = selector as u16;
    // The parameters, in the order pushed: the first deepest.
    let param = |mac: &Mac, from_top: u32| mac.word(sp + 4 + from_top);
    let value: u32 = match routine {
        // GetEnvirons(verb).
        0x0008 => match param(mac, 0) {
            SM_VERSION => 0x0200,
            SM_ENABLED => 1,
            _ => 0,
        },
        // FontScript, IntlScript, KeyScript, Font2Script: Roman; GetScript
        // (script, verb): nothing kept for Roman here; CharByte: a one-byte
        // character.
        0x0000 | 0x0002 | 0x0004 | 0x0006 | 0x000C | 0x0010 => 0,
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
