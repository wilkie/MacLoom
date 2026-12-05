//! The File Manager on an HFS volume (`macloom-hfs`): the disk a program
//! was launched from, as the Mac Plus's File Manager shows it [measured:
//! `files`, the oracle's own boot disk].
//!
//! The volume is reference -1, on drive 1, its driver -5. Files are opened
//! into file control blocks numbered as the Mac numbers them -- 94 bytes
//! apart from 2 -- and, as a booted Plus has them, the System file's
//! resource fork is 2, the volume's extents and catalog files hold $60 and
//! $BE, and the program launched is next, $11C. The default directory is a
//! working directory, $8023, on the program's folder, its owner 'ERIK' --
//! the Finder's, which opens it as it launches a program.
//!
//! Writing [measured: `writes`]: files created, written, grown and cut,
//! renamed, deleted, folders made -- the catalog and the volume's counts in
//! memory changed as the Mac changes them, the forks' bytes kept aside
//! (`macloom_hfs::Volume::set_fork`); the disk image itself is not written
//! back. Not yet: more volumes, `SetCatInfo`, `CatMove`, `Allocate`, a
//! second path open to write (`opWrErr`).

use macloom_hfs::{Fork, Id, Kind, ROOT, Volume};

use crate::mac::{Mac, Stop};
use crate::managers::disktime::FileOp;

// Results.
const NO_ERR: i16 = 0;
const NSV_ERR: i16 = -35;
const EOF_ERR: i16 = -39;
const FNF_ERR: i16 = -43;
const RF_NUM_ERR: i16 = -51;
const PARAM_ERR: i16 = -50;
const DIR_NF_ERR: i16 = -120;
pub(crate) const BD_NAM_ERR: i16 = -37;
const F_BSY_ERR: i16 = -47;
const DUP_FN_ERR: i16 = -48;
const WR_PERM_ERR: i16 = -61;

// Parameter block fields.
const IO_RESULT: u32 = 16;
const IO_NAME_PTR: u32 = 18;
const IO_VREF_NUM: u32 = 22;
const IO_REF_NUM: u32 = 24;
const IO_MISC: u32 = 28;
const IO_BUFFER: u32 = 32;
const IO_REQ_COUNT: u32 = 36;
const IO_ACT_COUNT: u32 = 40;
const IO_POS_MODE: u32 = 44;
const IO_POS_OFFSET: u32 = 46;
const IO_DIR_ID: u32 = 48;

/// `Time`: the clock, in seconds since 1904.
const TIME: u32 = 0x20C;

/// The volume's reference number, its drive and its driver's.
pub const VREF: i16 = -1;
/// `_Read` to the volume's driver: its blocks as the image holds them
/// (the volume as it was read, not what MacLoom has written to it since)
/// but for the master directory block's mount.
/// A count not a whole number of blocks is `paramErr`, nothing read; the
/// position counts from the start, taken to its block, and `ioPosOffset`
/// is left as it was given. A read past the end is `paramErr`; one that
/// crosses it, `paramErr` too, the Sony driver's having read the blocks
/// there are, the SCSI disk's none [measured: `drvread`, `drvreadhd`].
fn driver_read(mac: &mut Mac, pb: u32) -> Result<(), Stop> {
    const PARAM_ERR: i16 = -50;
    let count = mac.long(pb + IO_REQ_COUNT) as usize;
    let at = (mac.long(pb + IO_POS_OFFSET) as usize) & !511;
    let (len, hard) = {
        let d = mac.disk_mut();
        (d.volume.image_len(), d.is_hard_disk())
    };
    if !count.is_multiple_of(512) {
        mac.set_long(pb + IO_ACT_COUNT, 0);
        return done(mac, PARAM_ERR);
    }
    let there = count.min(len.saturating_sub(at));
    let got = if there < count && hard { 0 } else { there };
    let mut bytes = mac.disk_mut().volume.image_bytes(at, got);
    // The master directory block as the mount wrote it: `drAtrb`'s
    // "unmounted" bit ($0100) cleared, `drAllocPtr` nought, `drWrCnt` one
    // more [measured: `drvread` `mdb`, `drvreadhd` `mdb`].
    if let Some(mdb) = (1024usize)
        .checked_sub(at)
        .and_then(|o| bytes.get_mut(o..o + 512))
    {
        mdb[10] &= !0x01;
        mdb[16..18].fill(0);
        let count = u32::from_be_bytes(mdb[70..74].try_into().expect("four")).wrapping_add(1);
        mdb[70..74].copy_from_slice(&count.to_be_bytes());
    }
    mac.set_bytes(mac.long(pb + IO_BUFFER), &bytes);
    mac.set_long(pb + IO_ACT_COUNT, got as u32);
    // The floppy driver's tags, twelve bytes a block: nought, as the
    // oracle's images have none -- in `BufTgFNum` ($2FC) for each read,
    // and in the tag buffer, a block's after another, where one is set
    // [measured: `sonytags`; Animation Toolkit's copy protection reads
    // them].
    if !hard {
        mac.set_bytes(0x2FC, &[0; 12]);
        let tags = mac.disk_mut().tag_buffer;
        if tags != 0 {
            mac.set_bytes(tags, &vec![0; 12 * (got / 512)]);
        }
    }
    mac.disk_read_time((at / 512) as u32, (there / 512) as u32);
    done(mac, if there < count { PARAM_ERR } else { NO_ERR })
}

/// The drive a volume is in, and its driver's reference number: a
/// floppy's (1440K or less) the internal drive, 1, and the Sony driver,
/// -5; a larger volume the oracle's SCSI hard disk, drive 8 and the SCSI
/// driver of ID 6, -39 -- the two floppy drives then empty, and the
/// hard disk's element not ejectable (byte 1 of its flags $08)
/// [measured: `fsdata`, from the floppy and again from the hard disk].
pub(crate) fn drive_of(volume: &Volume) -> (i16, i16) {
    if volume.image_len() > 1440 * 1024 {
        (8, -39)
    } else {
        (1, -5)
    }
}

/// A file control block's size: refnums are 2 and on by it.
const FCB_SIZE: u16 = 94;
/// The FCBs a booted Plus has in use: the System's resource fork, the
/// volume's extents and catalog files; the program launched is next.
pub const SYSTEM_REFNUM: u16 = 2;
pub const APP_REFNUM: u16 = 2 + 3 * FCB_SIZE;

/// The default directory as the Finder leaves it: working directory $8023,
/// owned by 'ERIK' [measured: `files` `getvol`, `wdinfo`].
pub const BOOT_WD: i16 = -32733;
const FINDER_PROC: u32 = 0x4552_494B;

/// An open fork.
#[derive(Debug, Clone)]
struct Fcb {
    file: Id,
    fork: Fork,
    data: Vec<u8>,
    mark: u32,
    /// Opened for writing: any permission but `fsRdPerm`.
    writable: bool,
    /// Its last write ended partway through a block, which the File
    /// Manager holds until the fork is closed (`managers::disktime`).
    pending: bool,
    /// Allocation blocks held while it is open: its length's, rounded up to
    /// the volume's clump, and not given back until it is closed
    /// [measured: `writes`: 100 bytes take 4 blocks, 3000 take 8, and
    /// shrunk to 40 still 8; closed, 1].
    reserved: u32,
}

/// A working directory: a folder, given a volume reference of its own.
#[derive(Debug, Clone)]
struct Wd {
    refnum: i16,
    dir: Id,
    proc: u32,
}

/// The volume mounted, and what is open on it.
#[derive(Debug)]
pub struct Disk {
    pub volume: Volume,
    fcbs: Vec<(u16, Fcb)>,
    wds: Vec<Wd>,
    default: i16,
    /// The VCB in memory (`Mac::lay_out_file_system`).
    vcb: u32,
    /// The drive it is in, and its driver (`drive_of`).
    pub(crate) drive: i16,
    driver: i16,
    /// Its head, and what its driver keeps (`managers::disktime`).
    pub clock: crate::managers::disktime::DiskClock,
    /// Where the floppy driver puts each block's tags as it reads, if
    /// anywhere (`Control` csCode 8, `device::sony_control`).
    pub tag_buffer: u32,
}

impl Disk {
    /// Whether it is the SCSI hard disk (drive 8), not a floppy.
    pub fn is_hard_disk(&self) -> bool {
        self.drive == 8
    }

    /// The volume mounted as a booted Plus has it, the program at `app`
    /// launched: its resource fork and the System's open, the default
    /// directory its folder's.
    pub fn mount(volume: Volume, app: Id, system: Option<Id>) -> Self {
        let parent = volume.by_id(app).map_or(ROOT, |e| e.parent);
        // The three a boot leaves on the System Folder: $8003 (owner
        // $1528), $8013 (none), $8023 the Finder's -- the default [measured:
        // `fsdata` `wdcbs`].
        let wd = |refnum, proc| Wd {
            refnum,
            dir: parent,
            proc,
        };
        let (drive, driver) = drive_of(&volume);
        let mut disk = Disk {
            volume,
            drive,
            driver,
            fcbs: Vec::new(),
            wds: vec![wd(-32765, 0x1528), wd(-32749, 0), wd(BOOT_WD, FINDER_PROC)],
            default: BOOT_WD,
            vcb: 0,
            clock: crate::managers::disktime::DiskClock::default(),
            tag_buffer: 0,
        };
        if let Some(system) = system {
            disk.open_fork(system, Fork::Resource, Some(SYSTEM_REFNUM));
        }
        disk.open_fork(app, Fork::Resource, Some(APP_REFNUM));
        disk
    }

    /// A fork opened: into `at`, or the first free FCB past those a boot
    /// holds.
    fn open_fork(&mut self, file: Id, fork: Fork, at: Option<u16>) -> Option<u16> {
        let entry = self.volume.by_id(file)?;
        let Kind::File(f) = &entry.kind else {
            return None;
        };
        let data = self.volume.fork(f, fork).ok()?;
        let refnum = at.unwrap_or_else(|| {
            let mut r = APP_REFNUM + FCB_SIZE;
            while self.fcbs.iter().any(|(n, _)| *n == r) {
                r += FCB_SIZE;
            }
            r
        });
        self.fcbs.push((
            refnum,
            Fcb {
                file,
                fork,
                data,
                mark: 0,
                writable: false,
                pending: false,
                reserved: 0,
            },
        ));
        Some(refnum)
    }

    /// The file and fork a path open names.
    pub fn fork_at(&self, refnum: u16) -> Option<(Id, Fork)> {
        self.fcbs
            .iter()
            .find(|(n, _)| *n == refnum)
            .map(|(_, f)| (f.file, f.fork))
    }

    fn fcb(&mut self, refnum: u16) -> Option<&mut Fcb> {
        self.fcbs
            .iter_mut()
            .find(|(n, _)| *n == refnum)
            .map(|(_, f)| f)
    }

    /// The folder a volume reference names, by itself: the volume's root, a
    /// working directory's folder, or the default's; `None` for no volume.
    fn folder_of(&self, vref: i16) -> Option<Id> {
        match vref {
            0 => self.folder_of(self.default),
            VREF => Some(ROOT),
            r if r == self.drive => Some(ROOT),
            r => self.wds.iter().find(|w| w.refnum == r).map(|w| w.dir),
        }
    }

    /// What a volume reference, a folder ID and a name -- a name, or a
    /// path, full (from the volume's name) or partial (from a colon) --
    /// come to: the folder the name is in and its last part, or the folder
    /// itself where there is no name.
    fn resolve(&self, vref: i16, dir: Id, name: &[u8]) -> Result<(Id, Vec<u8>), i16> {
        let mut name = name;
        let vol = &self.volume.info.name;
        // A full path: the volume's name, then a colon -- its own volume,
        // whatever the reference says [documented: Inside Macintosh IV-99;
        // observed: Mechanical Anarchy's, its reference left unset].
        let mut folder = if let Some(i) = name.iter().position(|&c| c == b':')
            && i > 0
        {
            if !macloom_hfs::same_name(&name[..i], vol) {
                return Err(NSV_ERR);
            }
            name = &name[i..];
            ROOT
        } else if dir != 0 {
            dir
        } else {
            self.folder_of(vref).ok_or(NSV_ERR)?
        };
        let parts: Vec<&[u8]> = name.split(|&c| c == b':').collect();
        let (last, path) = parts.split_last().expect("one part at least");
        for part in path.iter().filter(|p| !p.is_empty()) {
            let e = self.volume.lookup(folder, part).ok_or(DIR_NF_ERR)?;
            let Kind::Folder(d) = &e.kind else {
                return Err(DIR_NF_ERR);
            };
            folder = d.id;
        }
        Ok((folder, last.to_vec()))
    }

    /// A file's resource fork opened, by name in the default folder: its
    /// FCB and its bytes.
    pub fn open_resource_fork(&mut self, name: &[u8], vref: i16) -> Result<(u16, Vec<u8>), i16> {
        let (parent, last) = self.resolve(vref, 0, name)?;
        let id = match self.volume.lookup(parent, &last) {
            Some(e) if matches!(e.kind, Kind::File(_)) => e.id(),
            _ => return Err(FNF_ERR),
        };
        let refnum = self.open_fork(id, Fork::Resource, None).ok_or(FNF_ERR)?;
        let bytes = self.fcb(refnum).map(|f| f.data.clone()).unwrap_or_default();
        Ok((refnum, bytes))
    }

    /// `CreateResFile`'s work: the file made where it is not, and given an
    /// empty resource map where its resource fork is empty; `dupFNErr`
    /// where it has one already.
    pub fn create_res_file(&mut self, name: &[u8], date: u32) -> Result<(), i16> {
        let (parent, last) = self.resolve(0, 0, name)?;
        if last.is_empty() {
            return Err(BD_NAM_ERR);
        }
        let id = match self.volume.lookup(parent, &last) {
            Some(e) => match &e.kind {
                Kind::File(f) if f.resource.length > 0 => return Err(DUP_FN_ERR),
                Kind::File(_) => e.id(),
                Kind::Folder(_) => return Err(DUP_FN_ERR),
            },
            None => self.volume.create_file(parent, &last, date),
        };
        self.volume
            .set_fork(id, Fork::Resource, empty_resource_fork());
        Ok(())
    }

    /// An FCB let go.
    pub fn close_refnum(&mut self, refnum: u16) {
        self.fcbs.retain(|(n, _)| *n != refnum);
    }

    /// The first open fork of a file, and which: what `GetCatInfo` tells of
    /// it.
    fn open_refnum(&self, file: Id) -> Option<(u16, Fork)> {
        self.fcbs
            .iter()
            .filter(|(_, f)| f.file == file)
            .min_by_key(|(n, _)| *n)
            .map(|(n, f)| (*n, f.fork))
    }

    /// The volume's free blocks, less what open forks hold past their
    /// lengths.
    fn free_blocks(&self) -> u16 {
        let held: u32 = self
            .fcbs
            .iter()
            .map(|(_, f)| {
                f.reserved
                    .saturating_sub(self.volume.blocks_for(f.data.len() as u32))
            })
            .sum();
        u32::from(self.volume.info.free_blocks).saturating_sub(held) as u16
    }

    /// An open fork's bytes made the volume's, and every path's open on it;
    /// the blocks it holds grown to its length's clump.
    fn commit(&mut self, refnum: u16) {
        let Some(fcb) = self.fcb(refnum).cloned() else {
            return;
        };
        let info = &self.volume.info;
        let clump = (info.clump_size / info.block_size.max(1)).max(1);
        let blocks = self.volume.blocks_for(fcb.data.len() as u32);
        let reserved = fcb.reserved.max(blocks.div_ceil(clump) * clump);
        for (n, f) in &mut self.fcbs {
            if f.file == fcb.file && f.fork == fcb.fork {
                f.data.clone_from(&fcb.data);
                if *n == refnum {
                    f.reserved = reserved;
                }
            }
        }
        self.volume.set_fork(fcb.file, fcb.fork, fcb.data);
    }

    /// How many files a folder holds.
    fn files_in(&self, dir: Id) -> usize {
        self.volume
            .children(dir)
            .filter(|e| matches!(e.kind, Kind::File(_)))
            .count()
    }
}

/// A resource fork with no resources: its header (data and map both at
/// 256, the data empty, the map 30 bytes), the 240 bytes after it nought,
/// and the map -- its header's copy, handle, file and attributes nought,
/// the type list at 28 and the names at 30, no types (-1) [documented:
/// Inside Macintosh I-128].
fn empty_resource_fork() -> Vec<u8> {
    let mut fork = vec![0u8; 256 + 30];
    for (at, v) in [(0usize, 256u32), (4, 256), (8, 0), (12, 30)] {
        fork[at..at + 4].copy_from_slice(&v.to_be_bytes());
    }
    let header: [u8; 16] = fork[..16].try_into().expect("sixteen");
    fork[256..272].copy_from_slice(&header);
    fork[256 + 24..256 + 26].copy_from_slice(&28u16.to_be_bytes());
    fork[256 + 26..256 + 28].copy_from_slice(&30u16.to_be_bytes());
    fork[256 + 28..256 + 30].copy_from_slice(&0xFFFFu16.to_be_bytes());
    fork
}

/// A call's result, in the block and D0; a `Result`, as each call ends.
#[allow(clippy::unnecessary_wraps)]
fn done(mac: &mut Mac, err: i16) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    mac.set_word(pb + IO_RESULT, err as u16);
    mac.cpu.registers.d[0] = i32::from(err) as u32;
    Ok(())
}

fn name_at(mac: &Mac, pb: u32) -> Vec<u8> {
    let at = mac.long(pb + IO_NAME_PTR);
    if at == 0 { Vec::new() } else { mac.pstring(at) }
}

fn put_name(mac: &mut Mac, pb: u32, name: &[u8]) {
    let at = mac.long(pb + IO_NAME_PTR);
    if at != 0 {
        mac.set_byte(at, name.len() as u8);
        mac.set_bytes(at + 1, name);
    }
}

impl Mac {
    fn disk(&self) -> &Disk {
        self.disk.as_ref().expect("a disk mounted")
    }

    fn disk_mut(&mut self) -> &mut Disk {
        self.disk.as_mut().expect("a disk mounted")
    }
}

/// `PBGetVol` (`$A014`), and `PBHGetVol` (`$A214`): the default volume's
/// name and reference -- the working directory -- and, by HFS, its folder.
pub fn get_vol(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let default = mac.disk().default;
    let name = mac.disk().volume.info.name.clone();
    put_name(mac, pb, &name);
    mac.set_word(pb + IO_VREF_NUM, default as u16);
    if flags & 1 != 0 {
        let dir = mac.disk().folder_of(default).unwrap_or(ROOT);
        mac.set_long(pb + 28, FINDER_PROC);
        mac.set_word(pb + 32, VREF as u16);
        mac.set_long(pb + IO_DIR_ID, dir);
    }
    done(mac, NO_ERR)
}

/// `PBHGetVInfo` (`$A207`): the volume, by index or reference, described
/// [measured: `files` `vinfo`]: its name and reference -1; its dates,
/// counts and sizes from its master directory block; `ioVNmFls` the files
/// of the folder the reference names (a working directory's, the root's);
/// drive 1, driver -5; the allocation pointer 0. Not as the Mac: the
/// attributes, the allocation blocks and the write count, which a booted
/// Mac holds otherwise than its disk does (a known gap, `files:vinfo`).
///
/// `GetVolInfo` (`$A007`), the call before HFS, is the same as far as its
/// block goes: 64 bytes, to `ioVFrBlk`, and nothing past it -- a program
/// keeps just that on its stack [measured: the Scrapbook's return address
/// written over, `teachtext-da-scrapbook`].
/// The most blocks `GetVolInfo` tells of.
const PINNED_BLOCKS: u16 = 31744;

pub fn h_get_v_info(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let index = mac.word(pb + 28) as i16;
    let vref = mac.word(pb + IO_VREF_NUM) as i16;
    // With no index, a name that is a path names its volume, before the
    // reference [documented: Inside Macintosh IV-104].
    let name = name_at(mac, pb);
    let named = name.iter().position(|&c| c == b':').filter(|&i| i > 0);
    let folder = if index > 0 {
        if index != 1 {
            return done(mac, NSV_ERR);
        }
        Some(ROOT)
    } else if let Some(i) = named {
        if !macloom_hfs::same_name(&name[..i], &mac.disk().volume.info.name) {
            return done(mac, NSV_ERR);
        }
        Some(ROOT)
    } else {
        mac.disk().folder_of(vref)
    };
    let Some(folder) = folder else {
        return done(mac, NSV_ERR);
    };
    let info = mac.disk().volume.info.clone();
    let files = mac.disk().files_in(folder) as u16;
    put_name(mac, pb, &info.name);
    mac.set_word(pb + IO_VREF_NUM, VREF as u16);
    mac.set_long(pb + 30, info.created);
    mac.set_long(pb + 34, info.modified);
    mac.set_word(pb + 38, info.attributes);
    mac.set_word(pb + 40, files);
    mac.set_word(pb + 42, 3);
    mac.set_word(pb + 44, 0);
    // The call before HFS pins the counts to 31744 ($7C00), the block size
    // as it is, so that a program reading them as signed words is not
    // misled [measured: the `vinfohd` probe on the hard disk -- 31744 by
    // `GetVolInfo`, 38342 and 37117 by `HGetVInfo`]. Mechanical Anarchy
    // multiplies the free count so, to see whether its file fits.
    let pin = |n: u16| {
        if flags & 1 == 0 {
            n.min(PINNED_BLOCKS)
        } else {
            n
        }
    };
    mac.set_word(pb + 46, pin(info.allocation_blocks));
    mac.set_long(pb + 48, info.block_size);
    mac.set_long(pb + 52, info.clump_size);
    mac.set_word(pb + 56, info.first_block);
    mac.set_long(pb + 58, info.next_id);
    let free = mac.disk().free_blocks();
    mac.set_word(pb + 62, pin(free));
    if flags & 1 == 0 {
        return done(mac, NO_ERR);
    }
    mac.set_word(pb + 64, 0x4244);
    mac.set_word(pb + 66, mac.disk().drive as u16);
    mac.set_word(pb + 68, mac.disk().driver as u16);
    mac.set_word(pb + 70, 0);
    mac.set_long(pb + 72, info.backed_up);
    mac.set_word(pb + 76, info.sequence);
    mac.set_long(pb + 78, info.write_count);
    mac.set_long(pb + 82, info.file_count);
    mac.set_long(pb + 86, info.folder_count);
    for (i, v) in info.finder_info.iter().enumerate() {
        mac.set_long(pb + 90 + 4 * i as u32, *v);
    }
    done(mac, NO_ERR)
}

/// `_HFSDispatch` (`$A260`): the HFS calls, by D0's selector.
pub fn hfs_dispatch(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    match mac.cpu.registers.d[0] & 0xFFFF {
        1 => open_wd(mac),
        6 => dir_create(mac),
        7 => get_wd_info(mac),
        8 => get_fcb_info(mac),
        9 => get_cat_info(mac),
        10 => set_cat_info(mac),
        // System 7's selectors -- `PBHGetVolParms` (48), `PBHOpenDF` (26),
        // `PBHOpenRF` (27), the file IDs' (20 on) -- which System 6.0.8
        // does not have: `paramErr`, the block untouched [measured:
        // `volparms`, 20, 26, 27, 48 and 63].
        18.. => done(mac, PARAM_ERR),
        s => Err(Stop::Unsupported(format!("_HFSDispatch selector {s}"))),
    }
}

/// `PBOpenWD` (selector 1): a working directory on a folder, for a
/// program; one already open for the same folder and program is given
/// again. A new one is numbered 16 on from the last [inferred: a working
/// directory control block is 16 bytes].
fn open_wd(mac: &mut Mac) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let vref = mac.word(pb + IO_VREF_NUM) as i16;
    let dir = mac.long(pb + IO_DIR_ID);
    let proc = mac.long(pb + 28);
    let name = name_at(mac, pb);
    let folder = match mac.disk().resolve(vref, dir, &name) {
        Ok((parent, last)) if last.is_empty() => parent,
        Ok((parent, last)) => match mac
            .disk()
            .volume
            .lookup(parent, &last)
            .map(|e| e.kind.clone())
        {
            Some(Kind::Folder(d)) => d.id,
            _ => return done(mac, DIR_NF_ERR),
        },
        Err(e) => return done(mac, e),
    };
    if folder == ROOT {
        mac.set_word(pb + IO_VREF_NUM, VREF as u16);
        return done(mac, NO_ERR);
    }
    let disk = mac.disk_mut();
    let refnum = if let Some(w) = disk.wds.iter().find(|w| w.dir == folder && w.proc == proc) {
        w.refnum
    } else {
        let refnum = disk.wds.iter().map(|w| w.refnum).max().unwrap_or(BOOT_WD) + 16;
        disk.wds.push(Wd {
            refnum,
            dir: folder,
            proc,
        });
        refnum
    };
    mac.set_word(pb + IO_VREF_NUM, refnum as u16);
    done(mac, NO_ERR)
}

/// `PBGetWDInfo` (selector 7): a working directory's folder, volume and
/// owner, and the volume's name [measured: `files` `wdinfo`].
fn get_wd_info(mac: &mut Mac) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let index = mac.word(pb + 26) as i16;
    let vref = mac.word(pb + IO_VREF_NUM) as i16;
    let disk = mac.disk();
    let wd = if index > 0 {
        disk.wds.get(index as usize - 1).cloned()
    } else {
        let r = if vref == 0 { disk.default } else { vref };
        disk.wds
            .iter()
            .find(|w| w.refnum == r)
            .cloned()
            .or_else(|| {
                (r == VREF || r == disk.drive).then_some(Wd {
                    refnum: VREF,
                    dir: ROOT,
                    proc: 0,
                })
            })
    };
    let Some(wd) = wd else {
        return done(mac, NSV_ERR);
    };
    let name = mac.disk().volume.info.name.clone();
    put_name(mac, pb, &name);
    mac.set_word(pb + IO_VREF_NUM, wd.refnum as u16);
    mac.set_long(pb + 28, wd.proc);
    mac.set_word(pb + 32, VREF as u16);
    mac.set_long(pb + IO_DIR_ID, wd.dir);
    done(mac, NO_ERR)
}

/// `PBGetCatInfo` (selector 9): a file's or folder's catalog record, by
/// index in a folder (`ioFDirIndex` over 0), by name (0), or the folder
/// itself (under 0) [measured: `files` `cat`]. Laid out as a `CInfoPBRec`:
/// `ioFRefNum` and the open bits of `ioFlAttrib` (7 open, 3 its data fork,
/// 2 its resource fork) from its open forks; its name given back but where
/// it was asked for by name.
fn get_cat_info(mac: &mut Mac) -> Result<(), Stop> {
    cat_info(mac, false, true)
}

/// `PBSetCatInfo` (selector 10): by name and `ioDirID` alone,
/// `ioFDirIndex` passed over; an empty name, the folder itself. A file's
/// Finder info, dates and extended Finder info are set, a folder's the
/// same fields; nothing else is read and the block is left as it was
/// [measured: `setcat`].
fn set_cat_info(mac: &mut Mac) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let vref = mac.word(pb + IO_VREF_NUM) as i16;
    let dir = mac.long(pb + IO_DIR_ID);
    let name = name_at(mac, pb);
    let disk = mac.disk();
    let id = match disk.resolve(vref, dir, &name) {
        Ok((parent, last)) if last.is_empty() => {
            disk.volume.by_id(parent).map(macloom_hfs::Entry::id)
        }
        Ok((parent, last)) => disk
            .volume
            .lookup(parent, &last)
            .map(macloom_hfs::Entry::id),
        Err(e) => return done(mac, e),
    };
    let Some(id) = id else {
        return done(mac, FNF_ERR);
    };
    let user: [u8; 16] = mac.bytes(pb + 32, 16).try_into().expect("sixteen");
    let finder: [u8; 16] = mac.bytes(pb + 84, 16).try_into().expect("sixteen");
    let dates = [mac.long(pb + 72), mac.long(pb + 76), mac.long(pb + 80)];
    mac.disk_mut().volume.set_cat_info(id, user, dates, finder);
    done(mac, NO_ERR)
}

/// `GetCatInfo`'s work, or `GetFileInfo`'s (`files_only`: by index, files
/// alone are counted; by name, a folder is not found); `hfs`, whether
/// `ioDirID` is read.
fn cat_info(mac: &mut Mac, files_only: bool, hfs: bool) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    // `GetFileInfo` looks up by name at any index not above 0, and finds
    // files alone: a folder's name, or none, is not found [measured:
    // `finfoneg`; observed: Apple Personal Diagnostics' Director demo].
    let index = (mac.word(pb + 28) as i16).max(if files_only { 0 } else { -1 });
    let vref = mac.word(pb + IO_VREF_NUM) as i16;
    let dir = if hfs { mac.long(pb + IO_DIR_ID) } else { 0 };
    let name = name_at(mac, pb);
    let disk = mac.disk();
    let is_file = |e: &&macloom_hfs::Entry| !files_only || matches!(e.kind, Kind::File(_));
    let entry = match index.cmp(&0) {
        std::cmp::Ordering::Greater => {
            let folder = if dir != 0 {
                Some(dir)
            } else {
                disk.folder_of(vref)
            };
            let Some(folder) = folder else {
                return done(mac, NSV_ERR);
            };
            // `GetFileInfo` counts the files alone, the folders between
            // them passed over [measured: `finfoindex`; observed: Jam
            // Session, whose 80-byte block a folder's record overran].
            disk.volume
                .children(folder)
                .filter(is_file)
                .nth(index as usize - 1)
                .cloned()
        }
        std::cmp::Ordering::Less => {
            let folder = if dir != 0 {
                Some(dir)
            } else {
                disk.folder_of(vref)
            };
            folder.and_then(|f| disk.volume.by_id(f).cloned())
        }
        std::cmp::Ordering::Equal => match disk.resolve(vref, dir, &name) {
            Ok((parent, last)) if last.is_empty() => {
                disk.volume.by_id(parent).filter(is_file).cloned()
            }
            Ok((parent, last)) => disk.volume.lookup(parent, &last).filter(is_file).cloned(),
            Err(e) => return done(mac, e),
        },
    };
    let Some(entry) = entry else {
        return done(mac, FNF_ERR);
    };
    let open = mac.disk().open_refnum(entry.id());
    let files_in = mac.disk().files_in(entry.id()) as u16;
    if index != 0 {
        put_name(mac, pb, &entry.name);
    }
    mac.set_byte(pb + 26, 0);
    mac.set_byte(pb + 27, 0);
    mac.set_byte(pb + 31, 0);
    match &entry.kind {
        Kind::Folder(d) => {
            mac.set_word(pb + IO_REF_NUM, 0);
            mac.set_byte(pb + 30, 0x10);
            mac.set_bytes(pb + 32, &d.user_info);
            mac.set_long(pb + 48, d.id);
            mac.set_word(pb + 52, files_in.max(d.valence));
            mac.set_bytes(pb + 54, &[0; 18]);
            mac.set_long(pb + 72, d.created);
            mac.set_long(pb + 76, d.modified);
            mac.set_long(pb + 80, d.backed_up);
            mac.set_bytes(pb + 84, &d.finder_info);
            // A `DirInfo` ends here, at 104: nothing past it is written,
            // and a program may keep just that on its stack [measured:
            // `setcat` `tail`; observed: Ballade, its frame below].
            mac.set_long(pb + 100, entry.parent);
        }
        Kind::File(f) => {
            let (refnum, attrib) = match open {
                Some((r, fork)) => {
                    let forks = mac.disk().fcbs.iter().filter(|(_, x)| x.file == f.id);
                    let bits = forks.fold(0x80u8, |b, (_, x)| {
                        b | if x.fork == Fork::Data { 0x08 } else { 0x04 }
                    });
                    let _ = fork;
                    (r, bits)
                }
                None => (0, 0),
            };
            mac.set_word(pb + IO_REF_NUM, refnum);
            mac.set_byte(pb + 30, attrib | (f.flags & 1));
            mac.set_bytes(pb + 32, &f.user_words);
            mac.set_long(pb + 48, f.id);
            mac.set_word(pb + 52, f.data.extents[0].0);
            mac.set_long(pb + 54, f.data.length);
            mac.set_long(pb + 58, f.data.physical);
            mac.set_word(pb + 62, f.resource.extents[0].0);
            mac.set_long(pb + 64, f.resource.length);
            mac.set_long(pb + 68, f.resource.physical);
            mac.set_long(pb + 72, f.created);
            mac.set_long(pb + 76, f.modified);
            // `GetFileInfo`'s block, a `FileParam`, ends here: 80 bytes. A
            // program's glue keeps just that on its stack, and what came
            // after it was the glue's frame [measured: `teachtext-notes`,
            // TeachText's return address written over].
            if files_only {
                return done(mac, NO_ERR);
            }
            mac.set_long(pb + 80, f.backed_up);
            mac.set_bytes(pb + 84, &f.finder_info);
            mac.set_long(pb + 100, entry.parent);
            mac.set_long(pb + 104, 0);
        }
    }
    done(mac, NO_ERR)
}

/// `PBOpen` (`$A000`), `PBHOpen` (`$A200`), `PBOpenRF` (`$A00A`) and
/// `PBHOpenRF` (`$A20A`): a fork opened into an FCB [measured: `files`
/// `read`]; for writing, unless `ioPermssn` is `fsRdPerm` [measured:
/// `writes` `writereadonly`].
pub fn open(mac: &mut Mac, flags: u8, fork: Fork) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let vref = mac.word(pb + IO_VREF_NUM) as i16;
    let dir = if flags & 1 != 0 {
        mac.long(pb + IO_DIR_ID)
    } else {
        0
    };
    let name = name_at(mac, pb);
    let file = match mac.disk().resolve(vref, dir, &name) {
        Ok((parent, last)) => mac
            .disk()
            .volume
            .lookup(parent, &last)
            .map(|e| (e.id(), e.kind.clone())),
        Err(e) => return done(mac, e),
    };
    let Some((id, Kind::File(_))) = file else {
        return done(mac, FNF_ERR);
    };
    let Some(refnum) = mac.disk_mut().open_fork(id, fork, None) else {
        return done(mac, FNF_ERR);
    };
    let writable = mac.byte(pb + 27) != 1;
    mac.disk_mut().fcb(refnum).expect("open").writable = writable;
    mac.set_word(pb + IO_REF_NUM, refnum);
    mac.write_file_tables();
    mac.file_time(FileOp::Open);
    done(mac, NO_ERR)
}

/// Where a read begins: `ioPosMode` and `ioPosOffset` -- at the mark, from
/// the start, from the end, from the mark.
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

/// `PBRead` (`$A002`): what there is of the count, the mark after it; past
/// the end, `eofErr` and the bytes that were there [measured: `files`
/// `read` `pastend`].
pub fn read(mac: &mut Mac) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let refnum = mac.word(pb + IO_REF_NUM);
    if refnum as i16 == mac.disk_mut().driver {
        return driver_read(mac, pb);
    }
    let Some(fcb) = mac.disk_mut().fcb(refnum).cloned() else {
        return done(mac, RF_NUM_ERR);
    };
    let eof = fcb.data.len() as u32;
    let at = position(mac, fcb.mark, eof).min(eof) as usize;
    let want = mac.long(pb + IO_REQ_COUNT) as usize;
    let got = want.min(fcb.data.len() - at);
    let buffer = mac.long(pb + IO_BUFFER);
    mac.set_bytes(buffer, &fcb.data[at..at + got]);
    mac.fork_read_time(fcb.file, fcb.fork, at as u32, got as u32);
    let mark = (at + got) as u32;
    mac.disk_mut().fcb(refnum).expect("open").mark = mark;
    mac.set_long(pb + IO_ACT_COUNT, got as u32);
    mac.set_long(pb + IO_POS_OFFSET, mark);
    done(mac, if got < want { EOF_ERR } else { NO_ERR })
}

/// The fork a write is to: its refnum and FCB; or the result for a path
/// not open, or open to read alone [measured: `writes` `writereadonly`].
fn writable(mac: &mut Mac) -> Result<(u16, Fcb), i16> {
    let pb = mac.cpu.registers.a[0];
    let refnum = mac.word(pb + IO_REF_NUM);
    match mac.disk_mut().fcb(refnum).cloned() {
        None => Err(RF_NUM_ERR),
        Some(f) if !f.writable => Err(WR_PERM_ERR),
        Some(f) => Ok((refnum, f)),
    }
}

/// `PBWrite` (`$A003`): the bytes put at the place `ioPosMode` names, the
/// fork grown to hold them, the mark after them in `ioPosOffset`
/// [measured: `writes`].
pub fn write(mac: &mut Mac) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let (refnum, fcb) = match writable(mac) {
        Ok(x) => x,
        Err(e) => return done(mac, e),
    };
    let count = mac.long(pb + IO_REQ_COUNT);
    let bytes = mac.bytes(mac.long(pb + IO_BUFFER), count as usize);
    let at = position(mac, fcb.mark, fcb.data.len() as u32) as usize;
    let end = at + bytes.len();
    let disk = mac.disk_mut();
    let f = disk.fcb(refnum).expect("open");
    if f.data.len() < end {
        f.data.resize(end, 0);
    }
    f.data[at..end].copy_from_slice(&bytes);
    f.mark = end as u32;
    f.pending = !end.is_multiple_of(512);
    disk.commit(refnum);
    mac.write_file_tables();
    mac.set_long(pb + IO_ACT_COUNT, count);
    mac.set_long(pb + IO_POS_OFFSET, end as u32);
    mac.file_time(FileOp::Write {
        at: at as u32,
        end: end as u32,
    });
    done(mac, NO_ERR)
}

/// `PBSetEOF` (`$A012`): the fork's length made `ioMisc`, grown with
/// noughts or cut, the mark no further than its end [measured: `writes`
/// `grown`, `shrunk`].
pub fn set_eof(mac: &mut Mac) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let (refnum, _) = match writable(mac) {
        Ok(x) => x,
        Err(e) => return done(mac, e),
    };
    let length = mac.long(pb + IO_MISC);
    let disk = mac.disk_mut();
    let f = disk.fcb(refnum).expect("open");
    f.data.resize(length as usize, 0);
    f.mark = f.mark.min(length);
    disk.commit(refnum);
    mac.write_file_tables();
    done(mac, NO_ERR)
}

/// The file or folder a call names (`ioNamePtr`, `ioVRefNum`, and
/// `ioDirID` for an H call): the folder it is in, its name, and it, if it
/// is there.
fn named(mac: &Mac, flags: u8) -> Result<(Id, Vec<u8>, Option<macloom_hfs::Entry>), i16> {
    let pb = mac.cpu.registers.a[0];
    let vref = mac.word(pb + IO_VREF_NUM) as i16;
    let dir = if flags & 1 != 0 {
        mac.long(pb + IO_DIR_ID)
    } else {
        0
    };
    let name = name_at(mac, pb);
    let (parent, last) = mac.disk().resolve(vref, dir, &name)?;
    if last.is_empty() {
        return Err(BD_NAM_ERR);
    }
    let entry = mac.disk().volume.lookup(parent, &last).cloned();
    Ok((parent, last, entry))
}

/// `PBCreate` (`$A008`) and `PBHCreate` (`$A208`): a new file, empty, no
/// type or creator; `dupFNErr` where the name is taken [measured: `writes`
/// `create`, `createagain`, `created`].
pub fn create(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let (parent, name, entry) = match named(mac, flags) {
        Ok(x) => x,
        Err(e) => return done(mac, e),
    };
    if entry.is_some() {
        return done(mac, DUP_FN_ERR);
    }
    let now = mac.long(TIME);
    mac.disk_mut().volume.create_file(parent, &name, now);
    mac.file_time(FileOp::Create);
    done(mac, NO_ERR)
}

/// `GetFCBInfo` (`_HFSDispatch` 8): an open fork, by `ioFCBIndx` (the
/// n-th open, counting from 1) or else `ioRefNum`: its file's name (where
/// `ioNamePtr` is not nil), ID, folder and volume, its flags (`$0100`
/// written to, `$0200` the resource fork), its lengths and mark
/// [documented: Inside Macintosh IV-179; the flags inferred].
fn get_fcb_info(mac: &mut Mac) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let index = mac.word(pb + 28) as i16;
    let refnum = if index > 0 {
        let mut open: Vec<u16> = mac.disk().fcbs.iter().map(|(n, _)| *n).collect();
        open.sort_unstable();
        match open.get(index as usize - 1) {
            Some(&r) => r,
            None => return done(mac, FNF_ERR),
        }
    } else {
        mac.word(pb + IO_REF_NUM)
    };
    let Some(fcb) = mac.disk_mut().fcb(refnum).cloned() else {
        return done(mac, RF_NUM_ERR);
    };
    let entry = mac.disk().volume.by_id(fcb.file).cloned();
    let (name, parent) = entry.map_or((Vec::new(), ROOT), |e| (e.name.clone(), e.parent));
    put_name(mac, pb, &name);
    let block = mac.disk().volume.info.block_size.max(1);
    let len = fcb.data.len() as u32;
    let flags = (if fcb.writable { 0x0100 } else { 0 })
        | (if fcb.fork == Fork::Resource {
            0x0200
        } else {
            0
        });
    mac.set_word(pb + IO_VREF_NUM, VREF as u16);
    mac.set_word(pb + IO_REF_NUM, refnum);
    mac.set_long(pb + 32, fcb.file);
    mac.set_word(pb + 36, flags);
    mac.set_word(pb + 38, 0);
    mac.set_long(pb + 40, len);
    mac.set_long(pb + 44, len.div_ceil(block) * block);
    mac.set_long(pb + 48, fcb.mark);
    mac.set_word(pb + 52, VREF as u16);
    mac.set_long(pb + 54, mac.disk().volume.info.clump_size);
    mac.set_long(pb + 58, parent);
    done(mac, NO_ERR)
}

/// `DirCreate` (`_HFSDispatch` 6): a new folder, its ID in `ioDirID`
/// [measured: `writes` `dircreate`: the volume's next ID].
fn dir_create(mac: &mut Mac) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let (parent, name, entry) = match named(mac, 1) {
        Ok(x) => x,
        Err(e) => return done(mac, e),
    };
    if entry.is_some() {
        return done(mac, DUP_FN_ERR);
    }
    let now = mac.long(TIME);
    let id = mac.disk_mut().volume.create_folder(parent, &name, now);
    mac.set_long(pb + IO_DIR_ID, id);
    done(mac, NO_ERR)
}

/// `PBDelete` (`$A009`) and `PBHDelete` (`$A209`): a file or an empty
/// folder gone; `fBsyErr` for a file open or a folder that holds anything
/// [measured: `writes` `deleteopen`, `delete`, `deleteagain`].
pub fn delete(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let entry = match named(mac, flags) {
        Ok((_, _, Some(e))) => e,
        Ok(_) => return done(mac, FNF_ERR),
        Err(e) => return done(mac, e),
    };
    let id = entry.id();
    let disk = mac.disk_mut();
    let busy =
        disk.fcbs.iter().any(|(_, f)| f.file == id) || disk.volume.children(id).next().is_some();
    if busy {
        return done(mac, F_BSY_ERR);
    }
    disk.volume.delete(id);
    mac.file_time(FileOp::Delete);
    done(mac, NO_ERR)
}

/// `PBRename` (`$A00B`) and `PBHRename` (`$A20B`): the new name in
/// `ioMisc`; `dupFNErr` where it is taken [measured: `writes` `rename`].
pub fn rename(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let (parent, _, entry) = match named(mac, flags) {
        Ok(x) => x,
        Err(e) => return done(mac, e),
    };
    let Some(entry) = entry else {
        return done(mac, FNF_ERR);
    };
    let new = mac.pstring(mac.long(pb + IO_MISC));
    if new.is_empty() || new.contains(&b':') {
        return done(mac, BD_NAM_ERR);
    }
    let disk = mac.disk_mut();
    if disk
        .volume
        .lookup(parent, &new)
        .is_some_and(|e| e.id() != entry.id())
    {
        return done(mac, DUP_FN_ERR);
    }
    disk.volume.rename(entry.id(), &new);
    done(mac, NO_ERR)
}

/// `PBSetFInfo` (`$A00D`) and `PBHSetFInfo` (`$A20D`): a file's Finder
/// information (`ioFlFndrInfo`) and its dates [inferred: Inside Macintosh
/// IV-150's fields; not yet measured].
pub fn set_file_info(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let entry = match named(mac, flags) {
        Ok((_, _, Some(e))) if matches!(e.kind, Kind::File(_)) => e,
        Ok(_) => return done(mac, FNF_ERR),
        Err(e) => return done(mac, e),
    };
    let finfo: [u8; 16] = mac.bytes(pb + 32, 16).try_into().expect("sixteen");
    let created = mac.long(pb + 72);
    let modified = mac.long(pb + 76);
    mac.disk_mut()
        .volume
        .set_file_info(entry.id(), finfo, created, modified);
    mac.file_time(FileOp::SetInfo);
    done(mac, NO_ERR)
}

/// `PBClose` (`$A001`).
pub fn close(mac: &mut Mac) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let refnum = mac.word(pb + IO_REF_NUM);
    let disk = mac.disk_mut();
    let before = disk.fcbs.len();
    let pending = disk.fcb(refnum).is_some_and(|f| f.pending);
    disk.fcbs.retain(|(n, _)| *n != refnum);
    let err = if disk.fcbs.len() < before {
        NO_ERR
    } else {
        RF_NUM_ERR
    };
    mac.write_file_tables();
    if pending {
        mac.file_time(FileOp::Close);
    }
    done(mac, err)
}

/// `PBGetEOF` (`$A011`): the fork's length, in `ioMisc`.
pub fn get_eof(mac: &mut Mac) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let refnum = mac.word(pb + IO_REF_NUM);
    let Some(len) = mac.disk_mut().fcb(refnum).map(|f| f.data.len() as u32) else {
        return done(mac, RF_NUM_ERR);
    };
    mac.set_long(pb + IO_MISC, len);
    done(mac, NO_ERR)
}

/// `PBSetFPos` (`$A044`): the mark moved; past the end, `eofErr` and the
/// mark at the end [measured: `files` `read` `setpastend`].
pub fn set_fpos(mac: &mut Mac) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let refnum = mac.word(pb + IO_REF_NUM);
    let Some(fcb) = mac.disk_mut().fcb(refnum).cloned() else {
        return done(mac, RF_NUM_ERR);
    };
    let eof = fcb.data.len() as u32;
    let want = position(mac, fcb.mark, eof);
    let mark = want.min(eof);
    mac.disk_mut().fcb(refnum).expect("open").mark = mark;
    mac.set_long(pb + IO_POS_OFFSET, mark);
    done(mac, if want > eof { EOF_ERR } else { NO_ERR })
}

/// `PBGetFPos` (`$A018`): the mark.
pub fn get_fpos(mac: &mut Mac) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let refnum = mac.word(pb + IO_REF_NUM);
    let Some(mark) = mac.disk_mut().fcb(refnum).map(|f| f.mark) else {
        return done(mac, RF_NUM_ERR);
    };
    mac.set_long(pb + IO_POS_OFFSET, mark);
    done(mac, NO_ERR)
}

/// A result for what is asked of a volume that cannot give it.
pub fn unsupported(mac: &mut Mac) -> Result<(), Stop> {
    done(mac, PARAM_ERR)
}

// Low memory: the File Manager's queues and tables.
const DRV_Q_HDR: u32 = 0x308;
const FCBS_PTR: u32 = 0x34E;
const DEF_VCB_PTR: u32 = 0x352;
const VCB_Q_HDR: u32 = 0x356;
const WDCBS_PTR: u32 = 0x372;
const SF_SAVE_DISK: u32 = 0x214;
const BOOT_DRIVE: u32 = 0x210;
const CUR_DIR_STORE: u32 = 0x398;

/// The FCB buffer's and the WDCB table's sizes, as a booted Plus has them:
/// 40 of each [measured: `fsdata` `fcbs`, `wdcbs`].
const FCB_TABLE: u16 = 2 + 40 * FCB_SIZE;
const WDCB_TABLE: u16 = 2 + 40 * 16;

/// The volume's extents and catalog files' IDs, and their FCBs.
const XT_REFNUM: u16 = 2 + FCB_SIZE;
const CT_REFNUM: u16 = 2 + 2 * FCB_SIZE;

/// Where the boot leaves the File Manager's structures: in the System
/// heap, below the application's zone, whose free space they do not take
/// [measured: `fsdata`, `fsdatahd` -- their low-memory pointers]. The
/// drive queue's elements, in the Sony driver's variables and the SCSI
/// disk's; the FCB buffer, the WDCB table and the VCB, from a floppy and
/// from the hard disk. The volume's three buffers the probes do not see:
/// put past the VCB, in the System heap still [inferred].
const DRIVE_ELEMENTS: [u32; 3] = [0x1822, 0x1864, 0x316A];
const SYSTEM_TABLES_FLOPPY: SystemTables = SystemTables {
    fcbs: 0x1DC4,
    wdcbs: 0x2C88,
    vcb: 0x5CCA,
    buffers: 0x6000,
};
const SYSTEM_TABLES_HD: SystemTables = SystemTables {
    fcbs: 0x350E,
    wdcbs: 0x43D2,
    vcb: 0x7414,
    buffers: 0x7800,
};

struct SystemTables {
    fcbs: u32,
    wdcbs: u32,
    vcb: u32,
    buffers: u32,
}

impl Mac {
    /// The drive queue, as the boot leaves it: the floppy drives, and the
    /// hard disk where the volume is on it (`drive_of`).
    fn lay_out_drive_queue(&mut self) {
        let (drive, driver) = (self.disk().drive, self.disk().driver);
        // The drive queue: each element after four flag bytes -- the
        // internal drive's byte 1 2 with a disk in it, 0 empty; the hard
        // disk's $08, not ejectable, its size in blocks (qType 1).
        let mut elements = vec![
            (
                if drive == 1 {
                    [0x00, 0x02, 0x01, 0xFF]
                } else {
                    [0x00, 0x00, 0x01, 0xFF]
                },
                0u16,
                1u16,
                -5i16,
                if drive == 1 { 0xFFFFu16 } else { 0x00FF },
            ),
            ([0x00, 0x00, 0x01, 0xFF], 0, 2, -5, 0x00FF),
        ];
        if drive != 1 {
            let blocks = (self.disk().volume.image_len() / 512) as u16;
            elements.push(([0x00, 0x08, 0x01, 0x00], 1, drive as u16, driver, blocks));
        }
        let mut addresses = Vec::new();
        for ((flags, q_type, number, refnum, size), el) in elements.into_iter().zip(DRIVE_ELEMENTS)
        {
            self.set_bytes(el - 4, &[0; 20]);
            self.set_bytes(el - 4, &flags);
            self.set_long(el, 0);
            self.set_word(el + 4, q_type);
            self.set_word(el + 6, number);
            self.set_word(el + 8, refnum as u16);
            self.set_word(el + 10, 0);
            self.set_word(el + 12, size);
            self.set_word(el + 14, 0);
            if let Some(&last) = addresses.last() {
                self.set_long(last, el);
            }
            addresses.push(el);
        }
        self.set_word(DRV_Q_HDR, 0);
        self.set_long(DRV_Q_HDR + 2, addresses[0]);
        self.set_long(DRV_Q_HDR + 6, *addresses.last().unwrap());
    }

    /// The File Manager's structures laid out in memory, as a booted Plus
    /// has them [measured: `fsdata`], for programs that read them --
    /// Standard File among them: the volume control block, on the volume
    /// queue and the default; the drive queue, the internal drive with the
    /// disk in it and the external empty; the FCB buffer; the working
    /// directory table, its three as the boot leaves them.
    pub(crate) fn lay_out_file_system(&mut self) {
        let at = if self.disk().drive == 1 {
            SYSTEM_TABLES_FLOPPY
        } else {
            SYSTEM_TABLES_HD
        };
        // The VCB.
        let vcb = at.vcb;
        self.set_bytes(vcb, &[0; 178]);
        let info = self.disk().volume.info.clone();
        let image = self.disk().volume.image_bytes(1024, 162);
        let mdb_word = |at: usize| u16::from_be_bytes([image[at], image[at + 1]]);
        let mdb_long = |at: usize| {
            u32::from_be_bytes([image[at], image[at + 1], image[at + 2], image[at + 3]])
        };
        let buffers = at.buffers;
        self.set_bytes(buffers, &[0; 3 * 512]);
        self.set_word(vcb + 4, 0x0080);
        self.set_word(vcb + 6, 0);
        self.set_word(vcb + 8, 0x4244);
        self.set_long(vcb + 10, info.created);
        self.set_long(vcb + 14, info.modified);
        // Attributes 0: "unmounted cleanly" cleared while it is mounted.
        self.set_word(vcb + 18, info.attributes & !0x0100);
        self.set_word(vcb + 20, info.files_in_root);
        self.set_word(vcb + 22, mdb_word(14));
        self.set_word(vcb + 24, 0);
        self.set_word(vcb + 26, info.allocation_blocks);
        self.set_long(vcb + 28, info.block_size);
        self.set_long(vcb + 32, info.clump_size);
        self.set_word(vcb + 36, info.first_block);
        self.set_long(vcb + 38, info.next_id);
        self.set_word(vcb + 42, info.free_blocks);
        self.set_byte(vcb + 44, info.name.len() as u8);
        self.set_bytes(vcb + 45, &info.name);
        let (drive, driver) = (self.disk().drive, self.disk().driver);
        self.set_word(vcb + 72, drive as u16);
        self.set_word(vcb + 74, driver as u16);
        self.set_word(vcb + 76, 0);
        self.set_word(vcb + 78, VREF as u16);
        self.set_long(vcb + 80, buffers);
        self.set_long(vcb + 84, buffers + 512);
        self.set_long(vcb + 94, info.backed_up);
        self.set_word(vcb + 98, info.sequence);
        // The disk's write count and the boot's two writes.
        self.set_long(vcb + 100, info.write_count + 2);
        self.set_long(vcb + 104, mdb_long(74));
        self.set_long(vcb + 108, mdb_long(78));
        self.set_word(vcb + 112, info.folders_in_root);
        self.set_long(vcb + 114, info.file_count);
        self.set_long(vcb + 118, info.folder_count);
        for (i, v) in info.finder_info.iter().enumerate() {
            self.set_long(vcb + 122 + 4 * i as u32, *v);
        }
        self.set_word(vcb + 160, (mdb_long(130) / info.block_size) as u16);
        self.set_word(vcb + 162, (mdb_long(146) / info.block_size) as u16);
        self.set_word(vcb + 164, XT_REFNUM);
        self.set_word(vcb + 166, CT_REFNUM);
        self.set_long(vcb + 168, buffers + 1024);
        self.set_word(vcb + 176, 3);
        self.set_word(VCB_Q_HDR, 0);
        self.set_long(VCB_Q_HDR + 2, vcb);
        self.set_long(VCB_Q_HDR + 6, vcb);
        self.set_long(DEF_VCB_PTR, vcb);
        self.disk_mut().vcb = vcb;

        self.lay_out_drive_queue();

        // The FCB buffer and the WDCB table.
        let fcbs = at.fcbs;
        self.set_bytes(fcbs, &vec![0; usize::from(FCB_TABLE)]);
        self.set_word(fcbs, FCB_TABLE);
        self.set_long(FCBS_PTR, fcbs);
        let wdcbs = at.wdcbs;
        self.set_bytes(wdcbs, &vec![0; usize::from(WDCB_TABLE)]);
        self.set_word(wdcbs, WDCB_TABLE);
        self.set_long(WDCBS_PTR, wdcbs);
        self.write_file_tables();

        // `BootDrive`: the working directory on the System Folder a boot
        // leaves, $8023 -- from a floppy or the hard disk [measured: `fsdata`,
        // `fsdatahd`]. A program finds its System Folder by it.
        self.set_word(BOOT_DRIVE, BOOT_WD as u16);
        // Standard File's place: the volume's root.
        self.set_word(SF_SAVE_DISK, VREF as u16);
        self.set_long(CUR_DIR_STORE, 0);
    }

    /// The FCB buffer and WDCB table written from what is open.
    pub(crate) fn write_file_tables(&mut self) {
        let fcbs = self.long(FCBS_PTR);
        let wdcbs = self.long(WDCBS_PTR);
        if fcbs == 0 || wdcbs == 0 {
            return;
        }
        let vcb = self.disk().vcb;
        let clump = self.disk().volume.info.clump_size;
        self.set_bytes(fcbs + 2, &vec![0; usize::from(FCB_TABLE) - 2]);
        // The volume's own B-trees.
        let image = self.disk().volume.image_bytes(1024, 162);
        for (refnum, id, size_at, ext_at) in [
            (XT_REFNUM, 3u32, 130usize, 134usize),
            (CT_REFNUM, 4, 146, 150),
        ] {
            let at = fcbs + u32::from(refnum);
            let size = u32::from_be_bytes(image[size_at..size_at + 4].try_into().unwrap());
            self.set_long(at, id);
            self.set_long(at + 8, size);
            self.set_long(at + 12, size);
            self.set_long(at + 20, vcb);
            self.set_long(at + 30, size);
            self.set_bytes(at + 38, &image[ext_at..ext_at + 12]);
        }
        let open: Vec<(u16, Fcb)> = self.disk().fcbs.clone();
        for (refnum, fcb) in open {
            let at = fcbs + u32::from(refnum);
            let entry = self.disk().volume.by_id(fcb.file).cloned();
            let Some(entry) = entry else { continue };
            let Kind::File(f) = &entry.kind else { continue };
            let fork = if fcb.fork == Fork::Data {
                &f.data
            } else {
                &f.resource
            };
            self.set_long(at, f.id);
            self.set_byte(
                at + 4,
                if fcb.fork == Fork::Resource {
                    0x03
                } else {
                    0x01
                },
            );
            self.set_word(at + 6, fork.extents[0].0);
            self.set_long(at + 8, fork.length);
            self.set_long(at + 12, fork.physical);
            self.set_long(at + 16, fcb.mark);
            self.set_long(at + 20, vcb);
            self.set_long(at + 30, clump);
            for (i, (start, count)) in fork.extents.iter().enumerate() {
                self.set_word(at + 38 + 4 * i as u32, *start);
                self.set_word(at + 40 + 4 * i as u32, *count);
            }
            self.set_bytes(at + 50, &f.file_type);
            self.set_long(at + 54, 2);
            self.set_long(at + 58, entry.parent);
            self.set_byte(at + 62, entry.name.len() as u8);
            self.set_bytes(at + 63, &entry.name);
        }
        self.set_bytes(wdcbs + 2, &vec![0; usize::from(WDCB_TABLE) - 2]);
        let wds = self.disk().wds.clone();
        for wd in wds {
            let at = wdcbs + u32::from(wd.refnum as u16 - 0x8001);
            self.set_long(at, vcb);
            self.set_long(at + 4, wd.dir);
            self.set_long(at + 12, wd.proc);
        }
    }
}

/// `PBGetFInfo` (`$A00C`) and `PBHGetFInfo` (`$A20C`): a file's catalog
/// fields, as `GetCatInfo` lays a file's out -- by index, files alone
/// counted [documented: Inside Macintosh IV, "The File Manager"].
/// `Launch` (`$A9F2`): A0 a launch block, the file's name (a pointer) then
/// a word. The Segment Loader names the file in `CurApName` first; one
/// that is not an application -- not of type `APPL` -- cannot be launched,
/// and the System Error Handler says so, error 26 (`dsBadLaunch`: "The
/// following application is busy or damaged:", the name under it)
/// [observed: Dark Castle's launch of its "Data A", the Mac's screen; the
/// alert is the System's `DSAT` 2's]. An application MacLoom does not
/// launch yet: the run stops.
pub fn launch(
    mac: &mut Mac,
    _args: &mut crate::dispatch::Args,
) -> Result<crate::dispatch::Answer, Stop> {
    let block = mac.cpu.registers.a[0];
    let at = mac.long(block);
    let len = usize::from(mac.byte(at));
    let name = mac.bytes(at + 1, len);
    let mut cur = vec![len.min(31) as u8];
    cur.extend_from_slice(&name[..len.min(31)]);
    mac.set_bytes(macloom_machine::lowmem::CUR_AP_NAME, &cur);
    let file_type = mac.disk.as_ref().and_then(|d| {
        let (folder, last) = d.resolve(0, 0, &name).ok()?;
        match &d.volume.lookup(folder, &last)?.kind {
            Kind::File(f) => Some(f.file_type),
            Kind::Folder(_) => None,
        }
    });
    // The program itself: launched again, as `ExitToShell` launches it,
    // its configuration word kept for the new launch (`Mac::relaunch`)
    // [measured: `altscreen`].
    let itself = mac.disk.as_ref().is_some_and(|d| {
        let named = d
            .resolve(0, 0, &name)
            .ok()
            .and_then(|(folder, last)| d.volume.lookup(folder, &last).map(macloom_hfs::Entry::id));
        named.is_some() && named == d.volume.path(&mac.launch.path).map(macloom_hfs::Entry::id)
    });
    if itself {
        mac.launch.page_option = Some(mac.word(block + 4) as i16);
        return Err(Stop::ExitToShell);
    }
    if file_type == Some(*b"APPL") {
        return Err(Stop::Unsupported(format!(
            "_Launch of the application {:?}: not done yet",
            String::from_utf8_lossy(&name)
        )));
    }
    Err(mac.system_error(26))
}

pub fn get_file_info(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    cat_info(mac, true, flags & 1 != 0)
}

/// `PBSetVol` (`$A015`) and `PBHSetVol` (`$A215`): the default volume made
/// the one, or the working directory, `ioVRefNum` names -- by HFS, its
/// folder `ioWDDirID` where one is given, a working directory opened for it
/// as the Finder's [inferred: what `GetVol` gives back after it].
pub fn set_vol(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let vref = mac.word(pb + IO_VREF_NUM) as i16;
    let dir = if flags & 1 != 0 {
        mac.long(pb + IO_DIR_ID)
    } else {
        0
    };
    if mac.disk().folder_of(vref).is_none() {
        return done(mac, NSV_ERR);
    }
    let default = if vref == 0 && dir == 0 {
        // The default named by 0: it stays as it is (and 0 is never the
        // default itself, which `folder_of` reads through).
        mac.disk().default
    } else if dir == 0 || dir == ROOT && vref == VREF {
        vref
    } else {
        let disk = mac.disk_mut();
        if let Some(w) = disk.wds.iter().find(|w| w.dir == dir) {
            w.refnum
        } else {
            let refnum = disk.wds.iter().map(|w| w.refnum).max().unwrap_or(BOOT_WD) + 16;
            disk.wds.push(Wd {
                refnum,
                dir,
                proc: FINDER_PROC,
            });
            refnum
        }
    };
    mac.disk_mut().default = default;
    mac.write_file_tables();
    done(mac, NO_ERR)
}
