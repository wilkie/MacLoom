//! The Printing Manager, as far as a program starting up goes: `PrGlue`,
//! its one trap, taking each routine by its selector, and no printer.
//!
//! A routine's selector is pushed last, after its arguments; its second
//! byte from the bottom is how many bytes they are [documented: Inside
//! Macintosh II, "The Printing Manager", and the selectors' values]. With
//! no printer driver chosen -- the oracle's startup disk has none --
//! `PrOpen` fails, and every routine after it does too, as `PrError` says.
//! Not yet: a printer, a print record's defaults, the dialogs.

use crate::dispatch::{Answer, Args};
use crate::mac::{Mac, Stop};

/// `PrintErr`, the Printing Manager's last error.
const PRINT_ERR: u32 = 0x944;
/// `fnfErr`: no printer resource file.
const FNF_ERR: i16 = -43;

/// `PrGlue` (`$A8FD`): the routine `selector` names.
#[allow(clippy::unnecessary_wraps)]
pub fn pr_glue(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let sp = mac.cpu.registers.sp();
    let selector = mac.long(sp);
    let params = (selector >> 8) & 0xFF;
    let routine = selector >> 24;
    let result_at = sp + 4 + params;
    let err = mac.word(PRINT_ERR) as i16;
    match routine {
        // PrOpen, PrDrvrOpen: no driver to open [inferred: none on the disk].
        0xC8 | 0x80 => mac.set_word(PRINT_ERR, FNF_ERR as u16),
        // PrError: the last error.
        0xBA => mac.set_word(result_at, err as u16),
        // PrSetError(iErr).
        0xC0 => {
            let e = mac.word(sp + 4);
            mac.set_word(PRINT_ERR, e);
        }
        // PrValidate, PrStlDialog, PrJobDialog: a Boolean, false.
        0x52 | 0x2A | 0x32 => mac.set_word(result_at, 0),
        // PrOpenDoc: no port.
        0x04 => mac.set_long(result_at, 0),
        // PrClose, PrintDefault, and the rest: nothing to do.
        _ => {}
    }
    mac.cpu.registers.set_sp(result_at);
    Ok(Answer::Nothing)
}
