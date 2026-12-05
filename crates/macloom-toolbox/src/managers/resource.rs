//! The Resource Manager: the chain of resource files -- documents opened by
//! `OpenResFile`, the application ($11C, as the File Manager numbers its
//! fork), the System (2) -- searched from the current one (`CurMap`) down,
//! each resource a handle loaded once and given out again after. Not yet:
//! the maps in guest memory (`TopMapHndl`) that a program could walk, nor
//! writing resources.

use macloom_machine::lowmem;

use crate::dispatch::{Answer, Args};
use crate::mac::{Mac, Stop};
use crate::managers::memory::RESOURCE;

/// `resNotFound`.
const RES_NOT_FOUND: i16 = -192;
/// `resAttrErr`, and the attribute that gives it.
const RES_ATTR_ERR: i16 = -198;
const RES_PROTECTED: u8 = 8;
const RES_CHANGED: u8 = 2;
/// `fnfErr`, `eofErr`, `mapReadErr`.
const FNF_ERR: i16 = -43;
const EOF_ERR: i16 = -39;
const MAP_READ_ERR: i16 = -199;

/// `CurMap` and `SysMap`: the current resource file and the System's.
const CUR_MAP: u32 = 0xA5A;
const SYS_MAP: u32 = 0xA58;

use crate::managers::disk::{APP_REFNUM, SYSTEM_REFNUM};
use macloom_rsrc::Fork;

impl Mac {
    /// The resource files to search, from the current one down the chain:
    /// documents opened (the latest on top), the application, the System --
    /// each its reference number.
    fn chain(&self) -> Vec<u16> {
        let mut all: Vec<u16> = self.res_files.iter().rev().map(|(r, _)| *r).collect();
        all.push(APP_REFNUM);
        all.push(SYSTEM_REFNUM);
        let current = self.word(CUR_MAP);
        let from = all.iter().position(|&r| r == current).unwrap_or(0);
        all[from..].to_vec()
    }

    fn fork_of_mut(&mut self, refnum: u16) -> Option<&mut Fork> {
        match refnum {
            APP_REFNUM => Some(&mut self.app),
            SYSTEM_REFNUM => self.system.as_mut(),
            r => self
                .res_files
                .iter_mut()
                .find(|(n, _)| *n == r)
                .map(|(_, f)| f),
        }
    }

    pub(crate) fn fork_of(&self, refnum: u16) -> Option<&Fork> {
        match refnum {
            APP_REFNUM => Some(&self.app),
            SYSTEM_REFNUM => self.system.as_ref(),
            r => self.res_files.iter().find(|(n, _)| *n == r).map(|(_, f)| f),
        }
    }

    /// A resource's handle, from the first file down the chain from the
    /// current one that has it, loaded into the heap the first time it is
    /// asked for; `None` where none has it.
    pub fn resource(&mut self, kind: [u8; 4], id: i16) -> Option<u32> {
        let chain = self.chain();
        self.resource_in(kind, id, &chain)
    }

    /// A resource by its type and name, from the first file down the chain
    /// that has it (names compared as the Resource Manager compares them,
    /// byte for byte): its ID and handle.
    pub fn resource_named(&mut self, kind: [u8; 4], name: &[u8]) -> Option<(i16, u32)> {
        let chain = self.chain();
        self.resource_named_in(kind, name, &chain)
    }

    fn resource_named_in(
        &mut self,
        kind: [u8; 4],
        name: &[u8],
        chain: &[u16],
    ) -> Option<(i16, u32)> {
        let id = chain.iter().find_map(|&r| {
            self.fork_of(r)?
                .resources
                .iter()
                .find(|x| x.kind.0 == kind && x.name.as_deref() == Some(name))
                .map(|x| x.id)
        })?;
        Some((id, self.resource_in(kind, id, chain)?))
    }

    /// A System resource's handle, its data not read: `GetResource` with
    /// `ResLoad` false, from the System file alone.
    pub(crate) fn system_resource_unread(&mut self, kind: [u8; 4], id: i16) -> Option<u32> {
        let load = self.byte(RES_LOAD);
        self.set_byte(RES_LOAD, 0);
        let h = self.resource_in(kind, id, &[SYSTEM_REFNUM]);
        self.set_byte(RES_LOAD, load);
        h
    }

    pub(crate) fn resource_in(&mut self, kind: [u8; 4], id: i16, chain: &[u16]) -> Option<u32> {
        let file = chain.iter().copied().find(|&r| {
            self.fork_of(r)
                .is_some_and(|f| f.get(macloom_rsrc::OsType(kind), id).is_some())
        })?;
        if let Some(&h) = self.resources.get(&(kind, id, file)) {
            // An empty handle -- given while `ResLoad` was false, or
            // purged -- read now, as `GetResource` reads it through
            // `CheckLoad` [read out: the Plus ROM].
            if self.deref(h) != 0 || self.byte(RES_LOAD) == 0 {
                return Some(h);
            }
            if let Some(result) = self.load_through_patch(kind, id, file) {
                return match result {
                    Ok(h) => (h != 0).then_some(h),
                    Err(stop) => {
                        self.pending = Some(stop);
                        None
                    }
                };
            }
            let data = self.resource_read(kind, id, file)?;
            let attributes = self.resource_attributes(kind, id, file);
            self.reserve_for_resource(data.len() as u32, attributes);
            let block = self.fill_handle(h, data.len() as u32, attributes & RES_SYS_HEAP != 0)?;
            self.set_bytes(block, &data);
            self.set_byte(h, resource_flags(attributes));
            return Some(h);
        }
        // Through a program's own `CheckLoad` (`managers::resmap`).
        if let Some(result) = self.load_through_patch(kind, id, file) {
            return match result {
                Ok(h) => (h != 0).then_some(h),
                Err(stop) => {
                    self.pending = Some(stop);
                    None
                }
            };
        }
        // `ResLoad` false: a handle with no data yet, which `LoadResource`
        // fills [documented: Inside Macintosh I-118].
        if self.byte(RES_LOAD) == 0 {
            // Nil, flags and all, as `NewEmptyHandle` leaves it: the flags
            // are set as its data is read [read out: the Plus ROM's
            // `CheckLoad`; observed: Kognix's decompressor tests the
            // master pointer whole].
            let h = self.new_master()?;
            self.resources.insert((kind, id, file), h);
            self.note_resource_handle(kind, id, file, h);
            return Some(h);
        }
        let data = self.resource_read(kind, id, file)?;
        let attributes = self.resource_attributes(kind, id, file);
        self.reserve_for_resource(data.len() as u32, attributes);
        let h = if attributes & RES_SYS_HEAP != 0 {
            self.system_new_handle(data.len() as u32)?
        } else {
            self.new_handle_of(data.len() as u32, false)?
        };
        let block = self.deref(h);
        self.set_bytes(block, &data);
        let flags = self.byte(h) | resource_flags(attributes);
        self.set_byte(h, flags);
        self.resources.insert((kind, id, file), h);
        self.note_resource_handle(kind, id, file, h);
        Some(h)
    }

    /// A resource's data, read from its file: its length word and its
    /// bytes, the time the disk takes passed (`managers::disktime`) -- but
    /// for the System's MBDF, which a program finds in memory, the boot
    /// having read it into the System heap, locked: `InitMenus` reads
    /// nothing from the disk [measured: `sonytrack`, the floppy's head
    /// where `InitWindows` left it; the ROM has no MBDF of its own].
    pub(crate) fn resource_read(&mut self, kind: [u8; 4], id: i16, file: u16) -> Option<Vec<u8>> {
        let r = self.fork_of(file)?.get(macloom_rsrc::OsType(kind), id)?;
        let (data, at) = (r.data.clone(), r.offset);
        let resident = file == SYSTEM_REFNUM && (&kind, id) == (b"MBDF", 0);
        let fork = self.disk.as_ref().and_then(|d| d.fork_at(file));
        if let (Some((f, which)), true) = (fork, at != 0 && !resident) {
            self.fork_read_time(f, which, at, 4 + data.len() as u32);
        }
        Some(data)
    }

    fn res_err(&mut self, err: i16) {
        self.set_word(lowmem::RES_ERR, err as u16);
    }
}

/// A resource asked for by its ID: nil where there is none, `ResError`
/// nought either way -- not `resNotFound`, as by name [measured:
/// `resmissing`; observed: Vision's loader, which goes on past a `CCOD`
/// it lacks].
fn get(mac: &mut Mac, args: &mut Args) -> Answer {
    let kind = args.long(mac).to_be_bytes();
    let id = args.signed(mac);
    mac.res_err(0);
    Answer::Long(mac.resource(kind, id).unwrap_or(0))
}

/// `GetResource(theType, theID): Handle` (`$A9A0`).
pub fn get_resource(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    Ok(get(mac, args))
}

/// `Get1Resource(theType, theID): Handle` (`$A81F`): the current file
/// alone; `ResError` nought, found or not, as `GetResource`.
pub fn get1_resource(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let kind = args.long(mac).to_be_bytes();
    let id = args.signed(mac);
    let current = mac.chain()[..1].to_vec();
    let h = mac.resource_in(kind, id, &current);
    mac.res_err(0);
    Ok(Answer::Long(h.unwrap_or(0)))
}

fn found(mac: &mut Mac, h: Option<u32>) -> Answer {
    if let Some(h) = h {
        mac.res_err(0);
        Answer::Long(h)
    } else {
        mac.res_err(RES_NOT_FOUND);
        Answer::Long(0)
    }
}

/// `GetNamedResource(theType, name): Handle` (`$A9A1`): by name, down the
/// chain from the current file.
pub fn get_named_resource(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let kind = args.long(mac).to_be_bytes();
    let name = mac.pstring(args.long(mac));
    let h = mac.resource_named(kind, &name).map(|(_, h)| h);
    Ok(found(mac, h))
}

/// `Get1NamedResource(theType, name): Handle` (`$A820`): by name, the
/// current file alone.
pub fn get1_named_resource(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let kind = args.long(mac).to_be_bytes();
    let name = mac.pstring(args.long(mac));
    let current = mac.chain()[..1].to_vec();
    let h = mac.resource_named_in(kind, &name, &current).map(|(_, h)| h);
    Ok(found(mac, h))
}

/// `ReleaseResource(theResource)` (`$A9A3`): the resource's memory given up
/// and its handle no longer the resource's; the next `GetResource` loads it
/// again.
pub fn release_resource(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let found = mac
        .resources
        .iter()
        .find(|&(_, &v)| v == h)
        .map(|(&k, _)| k);
    match found {
        Some(key) => {
            mac.resources.remove(&key);
            mac.note_resource_handle(key.0, key.1, key.2, 0);
            mac.dispose_handle_of(h);
            mac.res_err(0);
        }
        None => mac.res_err(RES_NOT_FOUND),
    }
    Ok(Answer::Nothing)
}

/// `DetachResource(theResource)` (`$A992`): the handle kept, no longer the
/// resource's; the next `GetResource` loads it afresh.
pub fn detach_resource(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let found = mac
        .resources
        .iter()
        .find(|&(_, &v)| v == h)
        .map(|(&k, _)| k);
    match found {
        Some(key) => {
            mac.resources.remove(&key);
            mac.note_resource_handle(key.0, key.1, key.2, 0);
            let flags = mac.byte(h) & !RESOURCE;
            mac.set_byte(h, flags);
            mac.res_err(0);
        }
        None => mac.res_err(RES_NOT_FOUND),
    }
    Ok(Answer::Nothing)
}

/// `addResFailed`.
const ADD_RES_FAILED: i16 = -194;

fn is_resource(mac: &Mac, h: u32) -> bool {
    mac.resources.values().any(|&v| v == h)
}

/// `ChangedResource(theResource)` (`$A9AA`) and `WriteResource`
/// (`$A9B0`): a resource changed in its handle, and to be written to its
/// file. The handle stays the resource's, so the change is seen by whoever
/// asks for it again this session; the file itself is not yet written
/// (`resNotFound` for a handle no resource's) [inferred: Inside Macintosh
/// I-122; the Calculator saves its window's place so as it closes].
pub fn changed_resource(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let err = if is_resource(mac, h) {
        0
    } else {
        RES_NOT_FOUND
    };
    mac.res_err(err);
    Ok(Answer::Nothing)
}

/// `ResLoad`: whether `GetResource` reads a resource's data.
const RES_LOAD: u32 = 0xA5E;

/// `SetResLoad(load)` (`$A99B`): kept in `ResLoad`; while false, a resource
/// not yet in memory is given as an empty handle, its data read by
/// `LoadResource` [documented: Inside Macintosh I-116; observed: Kognix's
/// installer decompresses what it loads itself, and only that].
pub fn set_res_load(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let load = args.boolean(mac);
    mac.set_byte(RES_LOAD, if load { 0xFF } else { 0 });
    Ok(Answer::Nothing)
}

/// `LoadResource(theResource)` (`$A9A2`): its data read where it is not.
pub fn load_resource(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let err = mac.load_resource_handle(h)?;
    mac.res_err(err);
    Ok(Answer::Nothing)
}

impl Mac {
    /// A resource's handle given its data again where it was purged, as
    /// `LoadResource` gives it: the Resource Manager's error.
    pub(crate) fn load_resource_handle(&mut self, h: u32) -> Result<i16, Stop> {
        let key = self
            .resources
            .iter()
            .find(|&(_, &v)| v == h)
            .map(|(&k, _)| k);
        let Some((kind, id, file)) = key else {
            // A ROM resource (`rom_resource`) is in memory, always: a
            // program loads its window's `WDEF` so [observed: Avid
            // Cataloger].
            return Ok(if self.rom_resources.values().any(|&r| r == h) {
                0
            } else {
                RES_NOT_FOUND
            });
        };
        if self.deref(h) == 0 {
            // Through a program's own `CheckLoad`, which loads it in place.
            if let Some(result) = self.load_through_patch(kind, id, file) {
                result?;
                return Ok(0);
            }
            let data = self
                .fork_of(file)
                .and_then(|f| f.get(macloom_rsrc::OsType(kind), id))
                .map(|r| r.data.clone())
                .unwrap_or_default();
            let attributes = self.resource_attributes(kind, id, file);
            self.reserve_for_resource(data.len() as u32, attributes);
            let Some(block) =
                self.fill_handle(h, data.len() as u32, attributes & RES_SYS_HEAP != 0)
            else {
                return Ok(-108);
            };
            self.set_bytes(block, &data);
            self.set_byte(h, resource_flags(attributes));
        }
        Ok(0)
    }
}

/// `GetResInfo(theResource, VAR theID, VAR theType, VAR name)` (`$A9A8`):
/// its ID, type and name, from its file's map -- or the ROM's, for a
/// resource MacLoom keeps in its ROM space (`rom_resource`): a font the
/// Font Manager swaps in, Chicago 12, is `FONT` 12 [measured: `swapfont`].
pub fn get_res_info(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let (id_at, type_at, name_at) = (args.long(mac), args.long(mac), args.long(mac));
    let found = mac
        .resources
        .iter()
        .find(|&(_, &v)| v == h)
        .map(|(k, _)| *k)
        .or_else(|| {
            mac.rom_resources
                .iter()
                .find(|&(_, &v)| v == h)
                .map(|(&(kind, id), _)| (kind, id, SYSTEM_REFNUM))
        });
    let Some((kind, id, file)) = found else {
        mac.res_err(RES_NOT_FOUND);
        return Ok(Answer::Nothing);
    };
    let name = mac
        .fork_of(file)
        .and_then(|f| f.get(macloom_rsrc::OsType(kind), id))
        .and_then(|r| r.name.clone())
        .unwrap_or_default();
    mac.set_word(id_at, id as u16);
    mac.set_bytes(type_at, &kind);
    mac.set_byte(name_at, name.len() as u8);
    mac.set_bytes(name_at + 1, &name);
    mac.res_err(0);
    Ok(Answer::Nothing)
}

/// `CreateResFile(fileName)` (`$A9B1`): a file with an empty resource
/// map, in the default folder; `ResError` `dupFNErr` where it has a
/// resource fork already.
pub fn create_res_file(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let name = mac.pstring(args.long(mac));
    let now = mac.long(0x20C);
    let err = match mac.disk.as_mut() {
        Some(d) => d.create_res_file(&name, now).err().unwrap_or(0),
        None => FNF_ERR,
    };
    mac.res_err(err);
    Ok(Answer::Nothing)
}

/// `HomeResFile(theResource): INTEGER` (`$A9A4`): the file it is from.
pub fn home_res_file(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    if let Some(file) = mac
        .resources
        .iter()
        .find(|&(_, &v)| v == h)
        .map(|(k, _)| k.2)
    {
        mac.res_err(0);
        Ok(Answer::Word(file))
    } else {
        mac.res_err(RES_NOT_FOUND);
        Ok(Answer::Word(0xFFFF))
    }
}

/// `SizeResource(theResource): LONGINT` (`$A9A5`, `SizeRsrc`): its size in
/// its file, or its handle's where it is not yet written; -1 and
/// `resNotFound` for a handle no resource's.
pub fn size_resource(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let size = mac
        .resources
        .iter()
        .find(|&(_, &v)| v == h)
        .map(|(k, _)| *k)
        .and_then(|(kind, id, file)| {
            mac.fork_of(file)?
                .get(macloom_rsrc::OsType(kind), id)
                .map(|r| {
                    // Added or changed, not yet written: its handle's size
                    // [measured: `resinfo` `size` `grown`].
                    if r.attributes & RES_CHANGED != 0 && mac.deref(h) != 0 {
                        mac.handle_size(h).unwrap_or(0)
                    } else {
                        r.data.len() as u32
                    }
                })
        });
    if let Some(n) = size {
        mac.res_err(0);
        Ok(Answer::Long(n))
    } else {
        mac.res_err(RES_NOT_FOUND);
        Ok(Answer::Long(0xFFFF_FFFF))
    }
}

/// A ROM resource's attributes (`get_res_attrs`).
const ROM_ATTRIBUTES: u8 = 0x58;

/// A resource's attribute: read into the System heap.
pub(crate) const RES_SYS_HEAP: u8 = 0x40;

/// A loaded resource's master pointer flags: the resource bit, and locked
/// and purgeable as its attributes `resLocked` (16) and `resPurgeable`
/// (32) have it [measured: `sysmap` `where` -- MBDF 0's $A0, KCHR 0's
/// $60].
pub(crate) fn resource_flags(attributes: u8) -> u8 {
    let mut flags = RESOURCE;
    if attributes & 0x10 != 0 {
        flags |= crate::managers::memory::LOCKED;
    }
    if attributes & 0x20 != 0 {
        flags |= crate::managers::memory::PURGEABLE;
    }
    flags
}

impl Mac {
    /// A resource the Plus has in its ROM, as a Manager that sets
    /// `ROMMapInsert` gets it: the program's own files' first, then the
    /// ROM's, then the System file's [documented: Inside Macintosh IV-19;
    /// measured: `sysmap` `where` -- a new window's `WDEF` is in the ROM,
    /// its master pointer's flags $20].
    ///
    /// MacLoom has none of Apple's ROM: what stands for the ROM's is the
    /// System file's own, read into MacLoom's ROM space past its stubs,
    /// where a program can read and run it but not change it, and it takes
    /// nothing from the heap; its master pointer in the System heap.
    pub(crate) fn rom_resource(&mut self, kind: [u8; 4], id: i16) -> Option<u32> {
        let own = self
            .chain()
            .into_iter()
            .filter(|&r| r != SYSTEM_REFNUM)
            .any(|r| {
                self.fork_of(r)
                    .is_some_and(|f| f.get(macloom_rsrc::OsType(kind), id).is_some())
            });
        if own {
            return self.resource(kind, id);
        }
        if let Some(&h) = self.rom_resources.get(&(kind, id)) {
            return Some(h);
        }
        let data = self
            .system
            .as_ref()?
            .get(macloom_rsrc::OsType(kind), id)?
            .data
            .clone();
        let rom = &mut self.bus.rom;
        let header = (rom.len() as u32 + 3) & !3;
        let block = header + 8;
        rom.resize((block as usize) + ((data.len() + 3) & !3), 0);
        rom[header as usize..block as usize]
            .copy_from_slice(&[&(data.len() as u32).to_be_bytes()[..], &[0; 4]].concat());
        rom[block as usize..block as usize + data.len()].copy_from_slice(&data);
        let master = self.system_master()?;
        self.set_long(master, crate::bus::ROM_BASE + block);
        self.set_byte(master, RESOURCE);
        self.rom_resources.insert((kind, id), master);
        Some(master)
    }

    /// A resource's attributes in its file's map; nought where it is not
    /// there.
    fn resource_attributes(&self, kind: [u8; 4], id: i16, file: u16) -> u8 {
        self.fork_of(file)
            .and_then(|f| f.get(macloom_rsrc::OsType(kind), id))
            .map_or(0, |r| r.attributes)
    }
}

/// The file and the map's key a resource handle is.
fn key_of(mac: &Mac, h: u32) -> Option<([u8; 4], i16, u16)> {
    mac.resources
        .iter()
        .find(|&(_, &v)| v == h)
        .map(|(k, _)| *k)
}

/// `GetResAttrs(theResource): INTEGER` (`$A9A6`): its attributes, from its
/// file's map -- `resSysHeap` 64, `resPurgeable` 32, `resLocked` 16,
/// `resProtected` 8, `resPreload` 4, `resChanged` 2.
pub fn get_res_attrs(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let attrs = resource_attributes(mac, h);
    if let Some(a) = attrs {
        mac.res_err(0);
        Ok(Answer::Word(u16::from(a)))
    } else {
        mac.res_err(RES_NOT_FOUND);
        Ok(Answer::Word(0))
    }
}

/// A loaded resource's attributes, from its file's map or, for one in
/// MacLoom's ROM space, the ROM's.
pub(crate) fn resource_attributes(mac: &Mac, h: u32) -> Option<u8> {
    let attrs = key_of(mac, h).and_then(|(kind, id, file)| {
        mac.fork_of(file)?
            .get(macloom_rsrc::OsType(kind), id)
            .map(|r| r.attributes)
    });
    // A ROM resource's: `resSysHeap`, `resLocked` and `resProtected`, as
    // the ROM's map has them [measured: the Mac's RAM, Disk Copy 4.2's
    // run, `WDEF` 0's $58].
    attrs.or_else(|| {
        mac.rom_resources
            .values()
            .any(|&r| r == h)
            .then_some(ROM_ATTRIBUTES)
    })
}

/// `SetResAttrs(theResource, attrs)` (`$A9A7`): its attributes in the map
/// in memory.
pub fn set_res_attrs(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let attrs = args.word(mac) as u8;
    let Some((kind, id, file)) = key_of(mac, h) else {
        mac.res_err(RES_NOT_FOUND);
        return Ok(Answer::Nothing);
    };
    if let Some(r) = mac.fork_of_mut(file).and_then(|f| {
        f.resources
            .iter_mut()
            .find(|r| r.kind.0 == kind && r.id == id)
    }) {
        r.attributes = attrs;
    }
    mac.res_err(0);
    Ok(Answer::Nothing)
}

/// `SetResInfo(theResource, theID, name)` (`$A9A9`): its ID and name
/// changed in the map -- a nil name leaving the name as it was; a
/// protected resource left as it was, `resAttrErr`; a handle no
/// resource's, `resNotFound` [documented: Inside Macintosh I-122;
/// measured: `resinfo` `info`].
pub fn set_res_info(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let new_id = args.signed(mac);
    let name_at = args.long(mac);
    let name = (name_at != 0).then(|| mac.pstring(name_at));
    let Some((kind, id, file)) = key_of(mac, h) else {
        mac.res_err(RES_NOT_FOUND);
        return Ok(Answer::Nothing);
    };
    let Some(r) = mac.fork_of_mut(file).and_then(|f| {
        f.resources
            .iter_mut()
            .find(|r| r.kind.0 == kind && r.id == id)
    }) else {
        mac.res_err(RES_NOT_FOUND);
        return Ok(Answer::Nothing);
    };
    if r.attributes & RES_PROTECTED != 0 {
        mac.res_err(RES_ATTR_ERR);
        return Ok(Answer::Nothing);
    }
    r.id = new_id;
    if let Some(name) = name {
        r.name = (!name.is_empty()).then_some(name);
    }
    mac.resources.remove(&(kind, id, file));
    mac.resources.insert((kind, new_id, file), h);
    mac.res_err(0);
    Ok(Answer::Nothing)
}

/// `MaxSizeRsrc(theResource): LONGINT` (`$A821`): on the Plus as
/// `SizeResource` answers [measured: `resinfo` `size`].
pub fn max_size_rsrc(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    size_resource(mac, args)
}

/// `GetPicture(picID): PicHandle` (`$A9BC`): the `PICT` resource.
pub fn get_picture(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    Ok(Answer::Long(mac.resource(*b"PICT", id).unwrap_or(0)))
}

/// `GetString(stringID): StringHandle` (`$A9BA`): the `STR ` resource.
pub fn get_string(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    Ok(Answer::Long(mac.resource(*b"STR ", id).unwrap_or(0)))
}

/// `ResError: INTEGER` (`$A9AF`): the last call's result (`ResErr`).
pub fn res_error(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    Ok(Answer::Word(mac.word(lowmem::RES_ERR)))
}

/// `AddResource(theData, theType, theID, name)` (`$A9AB`): the handle made
/// a resource of the current file, in its map in memory (the file itself
/// not yet written); `addResFailed` where the file has one of that type
/// and ID already.
pub fn add_resource(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let kind = args.long(mac).to_be_bytes();
    let id = args.signed(mac);
    let name = mac.pstring(args.long(mac));
    let file = mac.word(CUR_MAP);
    let size = mac.handle_size(h).unwrap_or(0);
    let data = mac.bytes(mac.deref(h), size as usize);
    let Some(fork) = mac.fork_of_mut(file) else {
        mac.res_err(ADD_RES_FAILED);
        return Ok(Answer::Nothing);
    };
    if fork.get(macloom_rsrc::OsType(kind), id).is_some() {
        mac.res_err(ADD_RES_FAILED);
        return Ok(Answer::Nothing);
    }
    fork.resources.push(macloom_rsrc::Resource {
        kind: macloom_rsrc::OsType(kind),
        id,
        name: (!name.is_empty()).then_some(name),
        attributes: 0x02,
        data,
        offset: 0,
    });
    mac.resources.insert((kind, id, file), h);
    let flags = mac.byte(h) | RESOURCE;
    mac.set_byte(h, flags);
    mac.res_err(0);
    Ok(Answer::Nothing)
}

/// `UpdateResFile(refNum)` (`$A999`): its changed resources written --
/// not yet, as `ChangedResource`.
pub fn update_res_file(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let _refnum = args.word(mac);
    mac.res_err(0);
    Ok(Answer::Nothing)
}

/// `GetPattern(patID): PatHandle` (`$A9B8`): the `PAT ` resource.
pub fn get_pattern(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    Ok(Answer::Long(mac.resource(*b"PAT ", id).unwrap_or(0)))
}

impl Mac {
    /// The current resource file and the System's, as a launch leaves them
    /// [measured: `lowmem`: `CurMap` $011C, `SysMap` 2].
    pub(crate) fn start_resources(&mut self) {
        self.set_word(CUR_MAP, APP_REFNUM);
        self.set_word(SYS_MAP, SYSTEM_REFNUM);
    }
}

/// `OpenResFile(fileName): INTEGER` (`$A997`): a file's resource fork, in
/// the default folder, opened and made the current resource file; -1 and
/// `ResError` where it cannot be: no such file (`fnfErr`), an empty fork
/// (`eofErr` [inferred: its map cannot be read]), or no map in it.
pub fn open_res_file(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let name = mac.pstring(args.long(mac));
    Ok(open_res(mac, &name, 0))
}

/// `OpenRFPerm(fileName, vRefNum, permission): INTEGER` (`$A9C4`): as
/// `OpenResFile`, in the folder `vRefNum` names (0 the default); the
/// permission kept to itself -- resource files are not written here.
pub fn open_rf_perm(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let name = mac.pstring(args.long(mac));
    let vref = args.signed(mac);
    let _perm = args.word(mac);
    Ok(open_res(mac, &name, vref))
}

fn open_res(mac: &mut Mac, name: &[u8], vref: i16) -> Answer {
    let opened = mac.disk.as_mut().map(|d| d.open_resource_fork(name, vref));
    let Some(Ok((refnum, bytes))) = opened else {
        mac.res_err(FNF_ERR);
        return Answer::Word(0xFFFF);
    };
    if let Some(existing) = mac.res_files.iter().find(|(r, _)| *r == refnum) {
        let r = existing.0;
        mac.set_word(CUR_MAP, r);
        mac.res_err(0);
        return Answer::Word(r);
    }
    let fork = if bytes.is_empty() {
        None
    } else {
        Fork::parse(&bytes).ok()
    };
    let Some(fork) = fork else {
        mac.disk.as_mut().expect("a disk").close_refnum(refnum);
        mac.res_err(if bytes.is_empty() {
            EOF_ERR
        } else {
            MAP_READ_ERR
        });
        return Answer::Word(0xFFFF);
    };
    mac.res_files.push((refnum, fork));
    mac.install_map(refnum, &bytes);
    mac.preload(refnum);
    mac.set_word(CUR_MAP, refnum);
    mac.res_err(0);
    Answer::Word(refnum)
}

/// `UseResFile(refNum)` (`$A998`): made the current resource file.
pub fn use_res_file(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let refnum = args.word(mac);
    if mac.fork_of(refnum).is_some() {
        mac.set_word(CUR_MAP, refnum);
        mac.res_err(0);
    } else {
        mac.res_err(-193);
    }
    Ok(Answer::Nothing)
}

/// `CurResFile: INTEGER` (`$A994`).
#[allow(clippy::unnecessary_wraps)]
pub fn cur_res_file(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    Ok(Answer::Word(mac.word(CUR_MAP)))
}

/// `CloseResFile(refNum)` (`$A99A`): its resources let go, its fork
/// closed; the current file, if it was, the application's.
pub fn close_res_file(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let refnum = args.word(mac);
    if let Some(i) = mac.res_files.iter().position(|(r, _)| *r == refnum) {
        mac.res_files.remove(i);
        mac.resources.retain(|k, _| k.2 != refnum);
        mac.remove_map(refnum);
        if let Some(d) = mac.disk.as_mut() {
            d.close_refnum(refnum);
        }
        if mac.word(CUR_MAP) == refnum {
            mac.set_word(CUR_MAP, APP_REFNUM);
        }
        mac.write_file_tables();
    }
    mac.res_err(0);
    Ok(Answer::Nothing)
}

impl Mac {
    /// The resources of a type, in order: the files from the current one
    /// down the chain (only the current one for the `1` calls), each
    /// file's in its map's order -- each's ID and file.
    fn of_type(&self, kind: [u8; 4], only_current: bool) -> Vec<(i16, u16)> {
        let chain = self.chain();
        let files = if only_current {
            &chain[..1.min(chain.len())]
        } else {
            &chain[..]
        };
        files
            .iter()
            .filter_map(|&r| self.fork_of(r).map(|f| (r, f)))
            .flat_map(|(r, f)| {
                f.resources
                    .iter()
                    .filter(move |x| x.kind.0 == kind)
                    .map(move |x| (x.id, r))
            })
            .collect()
    }

    /// The types in the files, in order, each once.
    fn types(&self, only_current: bool) -> Vec<[u8; 4]> {
        let chain = self.chain();
        let files = if only_current {
            &chain[..1.min(chain.len())]
        } else {
            &chain[..]
        };
        let mut out: Vec<[u8; 4]> = Vec::new();
        for &r in files {
            if let Some(f) = self.fork_of(r) {
                for x in &f.resources {
                    if !out.contains(&x.kind.0) {
                        out.push(x.kind.0);
                    }
                }
            }
        }
        out
    }
}

fn count(mac: &mut Mac, args: &mut Args, only_current: bool) -> Answer {
    let kind = args.long(mac).to_be_bytes();
    let n = mac.of_type(kind, only_current).len();
    mac.res_err(0);
    Answer::Word(n.min(32767) as u16)
}

fn ind(mac: &mut Mac, args: &mut Args, only_current: bool) -> Answer {
    let kind = args.long(mac).to_be_bytes();
    let index = args.signed(mac);
    let list = mac.of_type(kind, only_current);
    let Some(&(id, file)) = usize::try_from(index - 1).ok().and_then(|i| list.get(i)) else {
        // resNotFound [documented: Inside Macintosh I-118].
        mac.res_err(-192);
        return Answer::Long(0);
    };
    let h = mac.resource_in(kind, id, &[file]);
    found(mac, h)
}

fn ind_type(mac: &mut Mac, args: &mut Args, only_current: bool) -> Answer {
    let at = args.long(mac);
    let index = args.signed(mac);
    let types = mac.types(only_current);
    if let Some(&t) = usize::try_from(index - 1).ok().and_then(|i| types.get(i)) {
        mac.set_bytes(at, &t);
        mac.res_err(0);
    } else {
        mac.set_long(at, 0);
        mac.res_err(-192);
    }
    Answer::Nothing
}

/// `CountResources(theType): INTEGER` (`$A99C`): how many of a type the
/// open files have, from the current one down [documented: Inside
/// Macintosh I-118].
pub fn count_resources(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    Ok(count(mac, args, false))
}

/// `Count1Resources(theType): INTEGER` (`$A80D`): the current file's
/// [documented: Inside Macintosh IV-15].
pub fn count1_resources(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    Ok(count(mac, args, true))
}

/// `GetIndResource(theType, index): Handle` (`$A99D`): the index-th of a
/// type, counted as `CountResources` counts; nil and `resNotFound` past
/// the last.
pub fn get_ind_resource(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    Ok(ind(mac, args, false))
}

/// `Get1IndResource(theType, index): Handle` (`$A80E`).
pub fn get1_ind_resource(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    Ok(ind(mac, args, true))
}

/// `CountTypes: INTEGER` (`$A99E`): the types the open files have, each
/// once.
pub fn count_types(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let n = mac.types(false).len();
    Ok(Answer::Word(n as u16))
}

/// `Count1Types: INTEGER` (`$A81C`).
pub fn count1_types(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let n = mac.types(true).len();
    Ok(Answer::Word(n as u16))
}

/// `GetIndType(VAR theType, index)` (`$A99F`): the index-th type; four
/// noughts past the last.
pub fn get_ind_type(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    Ok(ind_type(mac, args, false))
}

/// `Get1IndType(VAR theType, index)` (`$A80F`).
pub fn get1_ind_type(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    Ok(ind_type(mac, args, true))
}

/// `InitResources: INTEGER` (`$A995`): the Resource Manager begun -- done
/// at boot; the System file's reference number [documented: Inside
/// Macintosh I-114].
pub fn init_resources(_mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    Ok(Answer::Word(SYSTEM_REFNUM))
}
