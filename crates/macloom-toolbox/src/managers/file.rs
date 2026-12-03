//! The File Manager's low-level calls, on a volume held in memory: as much as
//! a probe needs to write its records (`probe.h`: `_Create`, `_Open`,
//! `_SetEOF`, `_Write`, `_Close`, `_FlushVol`), and `_Read`.
//!
//! One volume, its files by name in a single folder, the data fork alone; the
//! parameter block's other fields (version numbers, directory IDs, working
//! directories) are not read yet. The HFS volumes of `macloom-hfs` are to
//! come; the oracle's disk images are read by hfsutils meanwhile.

use std::collections::BTreeMap;

use macloom_hfs::Fork;

use crate::mac::{Mac, Stop};
use crate::managers::disk;

const NO_ERR: i16 = 0;
const EOF_ERR: i16 = -39;
const FNF_ERR: i16 = -43;
const DUP_FN_ERR: i16 = -48;
const RF_NUM_ERR: i16 = -51;

// Parameter block fields.
const IO_RESULT: u32 = 16;
const IO_NAME_PTR: u32 = 18;
const IO_REF_NUM: u32 = 24;
const IO_MISC: u32 = 28;
const IO_BUFFER: u32 = 32;
const IO_REQ_COUNT: u32 = 36;
const IO_ACT_COUNT: u32 = 40;
const IO_POS_MODE: u32 = 44;
const IO_POS_OFFSET: u32 = 46;

#[derive(Debug, Default)]
pub struct Volume {
    /// By name as given, compared without case as HFS compares them.
    pub files: BTreeMap<Vec<u8>, Vec<u8>>,
    open: BTreeMap<u16, (Vec<u8>, u32)>,
    next_ref: u16,
}

impl Volume {
    /// A file's data fork, by name.
    pub fn file(&self, name: &str) -> Option<&Vec<u8>> {
        self.files.get(&key(name.as_bytes()))
    }
}

fn key(name: &[u8]) -> Vec<u8> {
    name.to_ascii_lowercase()
}

/// Answers a call: its result in the parameter block and D0. A `Result`,
/// so each call ends with it as a trap's function ends.
#[allow(clippy::unnecessary_wraps)]
fn done(mac: &mut Mac, err: i16) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    mac.set_word(pb + IO_RESULT, err as u16);
    mac.cpu.registers.d[0] = i32::from(err) as u32;
    Ok(())
}

fn name(mac: &Mac) -> Vec<u8> {
    let pb = mac.cpu.registers.a[0];
    key(&mac.pstring(mac.long(pb + IO_NAME_PTR)))
}

/// `_Create` (`$A008`).
pub fn create(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    if mac.disk.is_some() {
        return disk::create(mac, flags);
    }
    let name = name(mac);
    if mac.volume.files.contains_key(&name) {
        return done(mac, DUP_FN_ERR);
    }
    mac.volume.files.insert(name, Vec::new());
    done(mac, NO_ERR)
}

/// `_Open` (`$A000`).
pub fn open(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    // A driver by its name: AppleTalk's (`managers::appletalk`).
    let pb = mac.cpu.registers.a[0];
    let name_ptr = mac.long(pb + 18);
    if name_ptr != 0 {
        let name = mac.pstring(name_ptr);
        let refnum = if crate::managers::appletalk::is_mpp(&name) {
            Some(mac.open_mpp()?)
        } else if crate::managers::device::is_sound(&name) {
            Some(crate::managers::device::SOUND_REFNUM)
        } else if let Some(r) = crate::managers::device::serial_refnum(&name) {
            crate::managers::device::open_serial(mac, r);
            Some(r)
        } else {
            None
        };
        if let Some(refnum) = refnum {
            mac.set_word(pb + IO_REF_NUM, refnum as u16);
            return done(mac, NO_ERR);
        }
    }
    if mac.disk.is_some() {
        return disk::open(mac, flags, Fork::Data);
    }
    let name = name(mac);
    if !mac.volume.files.contains_key(&name) {
        return done(mac, FNF_ERR);
    }
    mac.volume.next_ref += 2;
    let r = mac.volume.next_ref;
    mac.volume.open.insert(r, (name, 0));
    let pb = mac.cpu.registers.a[0];
    mac.set_word(pb + IO_REF_NUM, r);
    done(mac, NO_ERR)
}

/// `_Close` (`$A001`).
pub fn close(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let refnum = mac.word(mac.cpu.registers.a[0] + IO_REF_NUM) as i16;
    if let Some(err) = crate::managers::device::close_serial(mac, refnum) {
        return done(mac, err);
    }
    if mac.disk.is_some() {
        return disk::close(mac);
    }
    let pb = mac.cpu.registers.a[0];
    let r = mac.word(pb + IO_REF_NUM);
    let err = if mac.volume.open.remove(&r).is_some() {
        NO_ERR
    } else {
        RF_NUM_ERR
    };
    done(mac, err)
}

/// Where a read or write begins: `ioPosMode` and `ioPosOffset`.
fn position(mac: &Mac, mark: u32, eof: u32) -> u32 {
    let pb = mac.cpu.registers.a[0];
    let offset = mac.long(pb + IO_POS_OFFSET);
    match mac.word(pb + IO_POS_MODE) & 3 {
        1 => offset,
        2 => eof.wrapping_add(offset),
        3 => mark.wrapping_add(offset),
        _ => mark,
    }
}

/// `_Write` (`$A003`).
pub fn write(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let refnum = mac.word(pb + IO_REF_NUM) as i16;
    if let Some(err) = crate::managers::device::write_serial(mac, pb, refnum) {
        return done(mac, err?);
    }
    if mac.disk.is_some() {
        return disk::write(mac);
    }
    let pb = mac.cpu.registers.a[0];
    let r = mac.word(pb + IO_REF_NUM);
    let Some((name, mark)) = mac.volume.open.get(&r).cloned() else {
        return done(mac, RF_NUM_ERR);
    };
    let count = mac.long(pb + IO_REQ_COUNT);
    let bytes = mac.bytes(mac.long(pb + IO_BUFFER), count as usize);
    let eof = mac.volume.files[&name].len() as u32;
    let at = position(mac, mark, eof);
    let file = mac.volume.files.get_mut(&name).expect("an open file");
    let end = at as usize + bytes.len();
    if file.len() < end {
        file.resize(end, 0);
    }
    file[at as usize..end].copy_from_slice(&bytes);
    mac.volume.open.insert(r, (name, end as u32));
    mac.set_long(pb + IO_ACT_COUNT, count);
    mac.set_long(pb + IO_POS_OFFSET, end as u32);
    done(mac, NO_ERR)
}

/// `_Read` (`$A002`).
pub fn read(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let refnum = mac.word(mac.cpu.registers.a[0] + IO_REF_NUM) as i16;
    if let Some(stop) = crate::managers::device::read_serial(refnum) {
        return Err(stop);
    }
    if mac.disk.is_some() {
        return disk::read(mac);
    }
    let pb = mac.cpu.registers.a[0];
    let r = mac.word(pb + IO_REF_NUM);
    let Some((name, mark)) = mac.volume.open.get(&r).cloned() else {
        return done(mac, RF_NUM_ERR);
    };
    let file = mac.volume.files[&name].clone();
    let at = position(mac, mark, file.len() as u32) as usize;
    let want = mac.long(pb + IO_REQ_COUNT) as usize;
    let got = want.min(file.len().saturating_sub(at));
    let buffer = mac.long(pb + IO_BUFFER);
    mac.set_bytes(buffer, &file[at.min(file.len())..at.min(file.len()) + got]);
    mac.volume.open.insert(r, (name, (at + got) as u32));
    mac.set_long(pb + IO_ACT_COUNT, got as u32);
    mac.set_long(pb + IO_POS_OFFSET, (at + got) as u32);
    done(mac, if got < want { EOF_ERR } else { NO_ERR })
}

/// `_SetEOF` (`$A012`): `ioMisc` the new length.
pub fn set_eof(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    if mac.disk.is_some() {
        return disk::set_eof(mac);
    }
    let pb = mac.cpu.registers.a[0];
    let r = mac.word(pb + IO_REF_NUM);
    let length = mac.long(pb + IO_MISC) as usize;
    let Some((name, _)) = mac.volume.open.get(&r).cloned() else {
        return done(mac, RF_NUM_ERR);
    };
    mac.volume
        .files
        .get_mut(&name)
        .expect("an open file")
        .resize(length, 0);
    done(mac, NO_ERR)
}

/// `_MountVol` (`$A00F`): the volume in drive `ioVRefNum` mounted. MacLoom's
/// one volume is mounted already, in drive 1 (`volOnLinErr`), and there is
/// no drive past 2 (`nsDrvErr`) [documented: Inside Macintosh II-103];
/// drive 2 is empty, `offLinErr` [inferred: the disk driver's answer for
/// a drive without a disk, not yet probed].
pub fn mount_vol(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let err = match mac.word(pb + 22) as i16 {
        1 => -55, // volOnLinErr
        2 => -65, // offLinErr
        _ => -56, // nsDrvErr
    };
    done(mac, err)
}

/// `_FlushVol` (`$A013`): nothing held back to write -- but the time the
/// Mac takes writing what it held (`managers::disktime`).
pub fn flush_vol(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    mac.file_time(crate::managers::disktime::FileOp::Flush);
    done(mac, NO_ERR)
}

/// `_OpenRF` (`$A00A`): a resource fork, on the volume launched from.
pub fn open_rf(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    if mac.disk.is_some() {
        return disk::open(mac, flags, Fork::Resource);
    }
    done(mac, FNF_ERR)
}

/// `_GetEOF` (`$A011`).
pub fn get_eof(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    if mac.disk.is_some() {
        return disk::get_eof(mac);
    }
    let pb = mac.cpu.registers.a[0];
    let r = mac.word(pb + IO_REF_NUM);
    let Some((name, _)) = mac.volume.open.get(&r).cloned() else {
        return done(mac, RF_NUM_ERR);
    };
    let len = mac.volume.files[&name].len() as u32;
    mac.set_long(pb + IO_MISC, len);
    done(mac, NO_ERR)
}

/// `_SetFPos` (`$A044`).
pub fn set_fpos(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    if mac.disk.is_some() {
        return disk::set_fpos(mac);
    }
    done(mac, RF_NUM_ERR)
}

/// `_GetFPos` (`$A018`).
pub fn get_fpos(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    if mac.disk.is_some() {
        return disk::get_fpos(mac);
    }
    done(mac, RF_NUM_ERR)
}

/// `_GetVol` (`$A014`) and `_HGetVol` (`$A214`).
pub fn get_vol(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    if mac.disk.is_some() {
        return disk::get_vol(mac, flags);
    }
    done(mac, NO_ERR)
}

/// `_GetVolInfo` (`$A007`) and `_HGetVInfo` (`$A207`).
pub fn get_vol_info(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    if mac.disk.is_some() {
        return disk::h_get_v_info(mac, flags);
    }
    done(mac, NO_ERR)
}

/// `_HFSDispatch` (`$A260`).
pub fn hfs_dispatch(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    if mac.disk.is_some() {
        return disk::hfs_dispatch(mac, flags);
    }
    disk::unsupported(mac)
}

/// `_GetFileInfo` (`$A00C`) and `_HGetFileInfo` (`$A20C`).
pub fn get_file_info(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    if mac.disk.is_some() {
        return disk::get_file_info(mac, flags);
    }
    done(mac, FNF_ERR)
}

/// `_SetVol` (`$A015`) and `_HSetVol` (`$A215`).
pub fn set_vol(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    if mac.disk.is_some() {
        return disk::set_vol(mac, flags);
    }
    done(mac, NO_ERR)
}

/// `_Delete` (`$A009`) and `_HDelete` (`$A209`).
pub fn delete(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    if mac.disk.is_some() {
        return disk::delete(mac, flags);
    }
    let name = name(mac);
    let err = if mac.volume.files.remove(&name).is_some() {
        NO_ERR
    } else {
        FNF_ERR
    };
    done(mac, err)
}

/// `_Rename` (`$A00B`) and `_HRename` (`$A20B`).
pub fn rename(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    if mac.disk.is_some() {
        return disk::rename(mac, flags);
    }
    done(mac, FNF_ERR)
}

/// `_SetFileInfo` (`$A00D`) and `_HSetFileInfo` (`$A20D`).
pub fn set_file_info(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    if mac.disk.is_some() {
        return disk::set_file_info(mac, flags);
    }
    done(mac, NO_ERR)
}

/// `_FlushFile` (`$A045`): nothing held back to write.
pub fn flush_file(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    done(mac, NO_ERR)
}
