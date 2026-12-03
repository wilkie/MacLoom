//! The Scrap Manager: the scrap kept in memory, its states as the ROM's
//! (`kb/topics/scrap.md`).
//!
//! Its state is low memory's (`ScrapSize`, `ScrapHandle`, `ScrapCount`,
//! `ScrapState`, `ScrapName`, from $960) [documented]; before any program
//! touches it, -1 throughout and the name "Clipboard File" [measured:
//! `lowmem`]. Not yet: the scrap file on disk, `PutScrap`'s data read
//! back, desk accessories sharing it.

use crate::dispatch::{Answer, Args};
use crate::mac::{Mac, Stop};

const SCRAP_SIZE: u32 = 0x960;
const SCRAP_HANDLE: u32 = 0x964;
const SCRAP_COUNT: u32 = 0x968;
const SCRAP_STATE: u32 = 0x96A;
const SCRAP_NAME: u32 = 0x96C;

/// `noScrapErr` and `noTypeErr`.
const NO_SCRAP: i32 = -100;
const NO_TYPE: i32 = -102;

/// Low memory as the Plus has it before any program's scrap.
pub fn init(mac: &mut Mac) {
    mac.set_bytes(SCRAP_SIZE, &[0xFF; 12]);
    mac.set_long(SCRAP_NAME, 0x970);
    let name = b"\x0EClipboard File";
    mac.set_bytes(0x970, name);
}

/// `InfoScrap: PScrapStuff` (`$A9F9`): where the scrap's state is; a scrap
/// no program has had yet (`ScrapState` negative) zeroed first, as the ROM
/// does ($416DAC) [measured: `scrapinit`].
pub fn info_scrap(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    if (mac.word(SCRAP_STATE) as i16) < 0 {
        zero(mac)?;
    }
    Ok(Answer::Long(SCRAP_SIZE))
}

/// `ZeroScrap: LONGINT` (`$A9FC`).
pub fn zero_scrap(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    zero(mac)?;
    Ok(Answer::Long(0))
}

/// `ZeroScrap`'s work, as the ROM's ($416E8E): the size nought, the count
/// moved on by 8 -- from -1, 7 -- and kept positive; a scrap never had (its
/// state negative) given an empty handle, one in memory emptied, the state
/// then the count. One on the disk (state nought) stays there, emptied:
/// MacLoom keeps none, so nothing to empty [measured: `scrapinit`].
fn zero(mac: &mut Mac) -> Result<(), Stop> {
    mac.set_long(SCRAP_SIZE, 0);
    let mut count = (mac.word(SCRAP_COUNT) as i16).wrapping_add(8);
    if count < 0 {
        count = count.wrapping_neg();
    }
    mac.set_word(SCRAP_COUNT, count as u16);
    let state = mac.word(SCRAP_STATE) as i16;
    if state != 0 {
        if state < 0 {
            let h = mac
                .new_handle_of(0, true)
                .ok_or_else(|| Stop::Unsupported("ZeroScrap: no room".into()))?;
            mac.set_long(SCRAP_HANDLE, h);
        } else {
            let h = mac.long(SCRAP_HANDLE);
            mac.resize_handle(h, 0);
        }
        mac.set_word(SCRAP_STATE, count as u16);
    }
    Ok(())
}

/// `UnloadScrap: LONGINT` (`$A9FA`): a scrap in memory (state positive)
/// written to the disk and its handle disposed of, the handle, count and
/// state nought ($416E26) [measured: `scrapinit`]. MacLoom writes no
/// scrap file: the scrap's contents go.
pub fn unload_scrap(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    if (mac.word(SCRAP_STATE) as i16) > 0 {
        let h = mac.long(SCRAP_HANDLE);
        if h != 0 {
            let p = mac.deref(h);
            mac.heap.blocks.remove(&p);
            mac.set_long(h, 0);
        }
        mac.set_long(SCRAP_HANDLE, 0);
        mac.set_long(SCRAP_COUNT, 0);
    }
    Ok(Answer::Long(0))
}

/// `LoadScrap: LONGINT` (`$A9FB`): a scrap on the disk (state nought) read
/// into a new handle of its size, the state then 1 ($416E5A); else
/// nothing. MacLoom's disk scrap is empty.
pub fn load_scrap(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    if mac.word(SCRAP_STATE) == 0 {
        let size = mac.long(SCRAP_SIZE);
        let h = mac
            .new_handle_of(size, true)
            .ok_or_else(|| Stop::Unsupported("LoadScrap: no room".into()))?;
        mac.set_long(SCRAP_HANDLE, h);
        mac.set_word(SCRAP_STATE, 1);
    }
    Ok(Answer::Long(0))
}

/// `GetScrap(hDest, theType, VAR offset): LONGINT` (`$A9FD`): no scrap
/// yet, or nothing of the type in it.
pub fn get_scrap(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (_dest, _kind, _offset) = (args.long(mac), args.long(mac), args.long(mac));
    let none = if mac.long(SCRAP_HANDLE) == 0xFFFF_FFFF {
        NO_SCRAP
    } else {
        NO_TYPE
    };
    Ok(Answer::Long(none as u32))
}
