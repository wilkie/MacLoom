//! The Scrap Manager, as little as a program starting up needs: the scrap
//! kept in memory, empty until something is put in it.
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

/// `InfoScrap: PScrapStuff` (`$A9F9`): where the scrap's state is.
#[allow(clippy::unnecessary_wraps)]
pub fn info_scrap(_mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    Ok(Answer::Long(SCRAP_SIZE))
}

/// `ZeroScrap: LONGINT` (`$A9FC`): the scrap emptied, in memory, and its
/// count moved on, as a program does when it takes the scrap over.
pub fn zero_scrap(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let mut h = mac.long(SCRAP_HANDLE);
    if h == 0xFFFF_FFFF || h == 0 {
        h = mac
            .new_handle_of(0, true)
            .ok_or_else(|| Stop::Unsupported("ZeroScrap: no room".into()))?;
        mac.set_long(SCRAP_HANDLE, h);
    } else {
        mac.resize_handle(h, 0);
    }
    mac.set_long(SCRAP_SIZE, 0);
    let count = mac.word(SCRAP_COUNT).wrapping_add(1);
    mac.set_word(SCRAP_COUNT, count);
    mac.set_word(SCRAP_STATE, 1);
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

/// `LoadScrap` (`$A9FB`) and `UnloadScrap` (`$A9FA`): the scrap is in
/// memory already.
#[allow(clippy::unnecessary_wraps)]
pub fn load_scrap(_mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    Ok(Answer::Long(0))
}
