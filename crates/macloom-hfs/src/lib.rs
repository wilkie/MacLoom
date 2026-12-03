//! HFS volumes, read: the Hierarchical File System of the Macintosh Plus
//! ROM on, as Inside Macintosh IV ("The File Manager", "Data Organization
//! on Volumes") lays it out [documented], checked against hfsutils reading
//! the same images (`tests/hfsutils.rs`) [measured].
//!
//! A volume is 512-byte blocks: boot blocks, then the master directory
//! block at byte 1024; the volume bitmap; then allocation blocks, each
//! `drAlBlkSiz` bytes, from block `drAlBlSt`. A file's forks are runs of
//! allocation blocks -- extents, three in its catalog record, more in the
//! extents overflow B-tree. The catalog is a B-tree, its leaves in key order
//! (parent folder, then name): a folder, a file, or a thread (a folder's or
//! file's parent and name, keyed by its own ID). Folder 2 is the root, its
//! parent 1.
//!
//! What the File Manager makes of this is `macloom-toolbox`'s; here is only
//! the reading. Not yet: writing, MFS (the 400K disks' flat system).

use std::fmt;

/// Why an image could not be read as HFS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No `BD` at the master directory block.
    NotHfs,
    /// A structure runs past the image's end.
    Truncated,
    /// A B-tree that is not one.
    BadBTree(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotHfs => write!(f, "not an HFS volume"),
            Error::Truncated => write!(f, "the image ends too soon"),
            Error::BadBTree(why) => write!(f, "a damaged B-tree: {why}"),
        }
    }
}

impl std::error::Error for Error {}

/// A folder's ID and a file's.
pub type Id = u32;

/// Three extents: each a first allocation block and a count of them.
pub type Extents = [(u16, u16); 3];

/// The extents overflow file's key: which fork of which file, from which of
/// its allocation blocks.
type OverflowKey = (Fork, Id, u16);

/// A B-tree leaf record: its key (its length byte first) and its data.
type Record<'a> = (&'a [u8], &'a [u8]);

/// The root folder's ID, and its parent's.
pub const ROOT: Id = 2;
pub const ROOT_PARENT: Id = 1;

/// One of a file's forks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fork {
    Data,
    Resource,
}

/// A fork's size and where its first three extents are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ForkInfo {
    /// Its logical length.
    pub length: u32,
    /// Its allocated length.
    pub physical: u32,
    pub extents: [(u16, u16); 3],
}

/// A file's catalog record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub id: Id,
    /// Its `FInfo`: type, creator, Finder flags, location, folder.
    pub file_type: [u8; 4],
    pub creator: [u8; 4],
    pub finder_flags: u16,
    pub location: (i16, i16),
    pub finder_folder: i16,
    /// `filFlags`: bit 0 locked.
    pub flags: u8,
    pub created: u32,
    pub modified: u32,
    pub backed_up: u32,
    pub data: ForkInfo,
    pub resource: ForkInfo,
    /// The record's other bytes as they are, for `PBGetCatInfo`: `filUsrWds`
    /// (16) and `filFndrInfo` (16).
    pub user_words: [u8; 16],
    pub finder_info: [u8; 16],
}

/// A folder's catalog record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    pub id: Id,
    /// How many files and folders it holds.
    pub valence: u16,
    pub flags: u16,
    pub created: u32,
    pub modified: u32,
    pub backed_up: u32,
    /// `dirUsrInfo` (16) and `dirFndrInfo` (16), as they are.
    pub user_info: [u8; 16],
    pub finder_info: [u8; 16],
}

/// What a catalog entry is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder(Folder),
    File(File),
}

/// A file or folder, where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub parent: Id,
    /// Its name, Mac Roman.
    pub name: Vec<u8>,
    pub kind: Kind,
}

impl Entry {
    /// Its ID: a folder's `dirDirID`, a file's `filFlNum`.
    pub fn id(&self) -> Id {
        match &self.kind {
            Kind::Folder(d) => d.id,
            Kind::File(f) => f.id,
        }
    }
}

/// The volume's own description, from its master directory block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    pub name: Vec<u8>,
    pub created: u32,
    pub modified: u32,
    pub attributes: u16,
    pub files_in_root: u16,
    pub allocation_blocks: u16,
    pub block_size: u32,
    pub clump_size: u32,
    pub first_block: u16,
    pub next_id: u32,
    pub free_blocks: u16,
    pub backed_up: u32,
    pub sequence: u16,
    pub write_count: u32,
    pub folders_in_root: u16,
    pub file_count: u32,
    pub folder_count: u32,
    /// `drFndrInfo`: eight longs, the first the blessed (System) folder.
    pub finder_info: [u32; 8],
}

/// An HFS volume, read whole into memory.
#[derive(Clone)]
pub struct Volume {
    image: Vec<u8>,
    pub info: Info,
    /// Every catalog entry, in the catalog's order.
    pub entries: Vec<Entry>,
    /// The extents overflow file's records: (fork, file, first block in the
    /// fork) to three more extents.
    overflow: Vec<(OverflowKey, Extents)>,
    /// Forks written since the volume was read: their bytes, which the
    /// image's extents no longer hold. (The image itself is not written.)
    written: Vec<((Id, Fork), Vec<u8>)>,
}

impl fmt::Debug for Volume {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Volume")
            .field("name", &String::from_utf8_lossy(&self.info.name))
            .field("entries", &self.entries.len())
            .finish_non_exhaustive()
    }
}

fn be16(b: &[u8], at: usize) -> Result<u16, Error> {
    b.get(at..at + 2)
        .map(|s| u16::from_be_bytes([s[0], s[1]]))
        .ok_or(Error::Truncated)
}

fn be32(b: &[u8], at: usize) -> Result<u32, Error> {
    b.get(at..at + 4)
        .map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or(Error::Truncated)
}

fn extents(b: &[u8], at: usize) -> Result<[(u16, u16); 3], Error> {
    let mut e = [(0, 0); 3];
    for (i, x) in e.iter_mut().enumerate() {
        *x = (be16(b, at + 4 * i)?, be16(b, at + 4 * i + 2)?);
    }
    Ok(e)
}

fn sixteen(b: &[u8], at: usize) -> Result<[u8; 16], Error> {
    b.get(at..at + 16)
        .and_then(|s| s.try_into().ok())
        .ok_or(Error::Truncated)
}

impl Volume {
    /// Reads a volume from a raw image (a `DiskCopy` image's data, not the
    /// image file itself).
    pub fn open(image: Vec<u8>) -> Result<Self, Error> {
        let m = image.get(1024..1024 + 512).ok_or(Error::Truncated)?;
        if be16(m, 0)? != 0x4244 {
            return Err(Error::NotHfs);
        }
        let name_len = usize::from(m[36]).min(27);
        let mut finder_info = [0; 8];
        for (i, x) in finder_info.iter_mut().enumerate() {
            *x = be32(m, 92 + 4 * i)?;
        }
        let info = Info {
            name: m[37..37 + name_len].to_vec(),
            created: be32(m, 2)?,
            modified: be32(m, 6)?,
            attributes: be16(m, 10)?,
            files_in_root: be16(m, 12)?,
            allocation_blocks: be16(m, 18)?,
            block_size: be32(m, 20)?,
            clump_size: be32(m, 24)?,
            first_block: be16(m, 28)?,
            next_id: be32(m, 30)?,
            free_blocks: be16(m, 34)?,
            backed_up: be32(m, 64)?,
            sequence: be16(m, 68)?,
            write_count: be32(m, 70)?,
            folders_in_root: be16(m, 82)?,
            file_count: be32(m, 84)?,
            folder_count: be32(m, 88)?,
            finder_info,
        };
        let extents_file = ForkInfo {
            length: be32(m, 130)?,
            physical: be32(m, 130)?,
            extents: extents(m, 134)?,
        };
        let catalog_file = ForkInfo {
            length: be32(m, 146)?,
            physical: be32(m, 146)?,
            extents: extents(m, 150)?,
        };
        let mut volume = Volume {
            image,
            info,
            entries: Vec::new(),
            overflow: Vec::new(),
            written: Vec::new(),
        };
        // The extents overflow file first: the catalog may need it.
        let xt = volume.read_extents(&extents_file, Fork::Data, 3)?;
        for record in leaf_records(&xt)? {
            let (key, data) = record;
            if key.len() < 8 {
                continue;
            }
            let fork = if key[1] == 0xFF {
                Fork::Resource
            } else {
                Fork::Data
            };
            let file = be32(key, 2)?;
            let start = be16(key, 6)?;
            volume
                .overflow
                .push(((fork, file, start), extents(data, 0)?));
        }
        let catalog = volume.read_extents(&catalog_file, Fork::Data, 4)?;
        for (key, data) in leaf_records(&catalog)? {
            if key.len() < 7 {
                continue;
            }
            let parent = be32(key, 2)?;
            let name_len = usize::from(key[6]);
            let name = key.get(7..7 + name_len).ok_or(Error::Truncated)?.to_vec();
            let Some(kind) = catalog_record(data)? else {
                continue;
            };
            volume.entries.push(Entry { parent, name, kind });
        }
        Ok(volume)
    }

    /// A fork's extents in order -- the first three, then the overflow
    /// file's -- as many as its logical length takes, none empty.
    fn extents_of(&self, fork: &ForkInfo, which: Fork, id: Id) -> Result<Vec<(u16, u16)>, Error> {
        let block = u64::from(self.info.block_size);
        let mut out = Vec::new();
        let mut runs: Vec<(u16, u16)> = fork.extents.to_vec();
        let mut covered: u32 = fork.extents.iter().map(|e| u32::from(e.1)).sum();
        let mut have: u64 = 0;
        while have < u64::from(fork.length) {
            let Some((start, count)) = runs.first().copied() else {
                // Past the extents held so far: the overflow file's next.
                let Some((_, more)) = self.overflow.iter().find(|((f, file, at), _)| {
                    *f == which && *file == id && u32::from(*at) == covered
                }) else {
                    return Err(Error::Truncated);
                };
                covered += more.iter().map(|e| u32::from(e.1)).sum::<u32>();
                runs.extend_from_slice(more);
                continue;
            };
            runs.remove(0);
            if count == 0 {
                continue;
            }
            have += u64::from(count) * block;
            out.push((start, count));
        }
        Ok(out)
    }

    /// The bytes of a fork, its extents in order, cut to its logical length.
    fn read_extents(&self, fork: &ForkInfo, which: Fork, id: Id) -> Result<Vec<u8>, Error> {
        let block = self.info.block_size as usize;
        let base = usize::from(self.info.first_block) * 512;
        let mut out = Vec::new();
        for (start, count) in self.extents_of(fork, which, id)? {
            let from = base + usize::from(start) * block;
            let to = from + usize::from(count) * block;
            out.extend_from_slice(self.image.get(from..to).ok_or(Error::Truncated)?);
        }
        out.truncate(fork.length as usize);
        Ok(out)
    }

    /// Where `len` bytes of a fork from `at` lie on the volume: runs of its
    /// 512-byte blocks, each a first block and a count, in the fork's order.
    /// None for a fork written since the volume was read (its bytes are not
    /// the image's), or bytes past its end.
    pub fn fork_blocks(&self, file: Id, which: Fork, at: u32, len: u32) -> Vec<(u32, u32)> {
        if len == 0 || self.written.iter().any(|(k, _)| *k == (file, which)) {
            return Vec::new();
        }
        let Some(Entry {
            kind: Kind::File(f),
            ..
        }) = self.by_id(file)
        else {
            return Vec::new();
        };
        let info = match which {
            Fork::Data => &f.data,
            Fork::Resource => &f.resource,
        };
        let Ok(extents) = self.extents_of(info, which, file) else {
            return Vec::new();
        };
        let per = self.info.block_size / 512;
        let base = u32::from(self.info.first_block);
        let (first, last) = (at / 512, (at + len - 1) / 512);
        let mut out: Vec<(u32, u32)> = Vec::new();
        let mut fork_block = 0;
        for (start, count) in extents {
            let n = u32::from(count) * per;
            let (lo, hi) = (first.max(fork_block), last.min(fork_block + n - 1));
            if lo <= hi {
                let volume_block = base + u32::from(start) * per + (lo - fork_block);
                match out.last_mut() {
                    Some((s, c)) if *s + *c == volume_block => *c += hi - lo + 1,
                    _ => out.push((volume_block, hi - lo + 1)),
                }
            }
            fork_block += n;
        }
        out
    }

    /// Bytes of the image as they are: the master directory block's, for
    /// fields this reader does not name.
    /// The image's size in bytes: the volume's whole length.
    pub fn image_len(&self) -> usize {
        self.image.len()
    }

    pub fn image_bytes(&self, at: usize, len: usize) -> Vec<u8> {
        self.image
            .get(at..at + len)
            .map_or_else(|| vec![0; len], <[u8]>::to_vec)
    }

    /// A file's fork, read: as last written, or from the image.
    pub fn fork(&self, file: &File, fork: Fork) -> Result<Vec<u8>, Error> {
        if let Some((_, bytes)) = self.written.iter().find(|(k, _)| *k == (file.id, fork)) {
            return Ok(bytes.clone());
        }
        let info = match fork {
            Fork::Data => &file.data,
            Fork::Resource => &file.resource,
        };
        self.read_extents(info, fork, file.id)
    }

    /// A folder's files and folders, in the catalog's order.
    pub fn children(&self, folder: Id) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |e| e.parent == folder)
    }

    /// An entry by its parent and name, the name compared as HFS compares
    /// names: without regard to case.
    pub fn lookup(&self, parent: Id, name: &[u8]) -> Option<&Entry> {
        self.children(parent).find(|e| same_name(&e.name, name))
    }

    /// An entry by its ID.
    pub fn by_id(&self, id: Id) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id() == id)
    }

    /// An entry by a path from the root, its parts split by colons
    /// (`System Folder:Finder`; a leading colon is the root's).
    pub fn path(&self, path: &[u8]) -> Option<&Entry> {
        let mut parent = ROOT;
        let mut found = None;
        for part in path.split(|&c| c == b':').filter(|p| !p.is_empty()) {
            let e = self.lookup(parent, part)?;
            parent = e.id();
            found = Some(e);
        }
        found
    }
}

/// A catalog leaf record's data made an entry's kind: a folder's or a
/// file's record; `None` for a thread.
fn catalog_record(data: &[u8]) -> Result<Option<Kind>, Error> {
    Ok(Some(match data.first() {
        Some(1) => Kind::Folder(Folder {
            flags: be16(data, 2)?,
            valence: be16(data, 4)?,
            id: be32(data, 6)?,
            created: be32(data, 10)?,
            modified: be32(data, 14)?,
            backed_up: be32(data, 18)?,
            user_info: sixteen(data, 22)?,
            finder_info: sixteen(data, 38)?,
        }),
        Some(2) => {
            let user_words = sixteen(data, 4)?;
            Kind::File(File {
                flags: data[2],
                file_type: user_words[0..4].try_into().unwrap(),
                creator: user_words[4..8].try_into().unwrap(),
                finder_flags: u16::from_be_bytes([user_words[8], user_words[9]]),
                location: (
                    i16::from_be_bytes([user_words[10], user_words[11]]),
                    i16::from_be_bytes([user_words[12], user_words[13]]),
                ),
                finder_folder: i16::from_be_bytes([user_words[14], user_words[15]]),
                id: be32(data, 20)?,
                data: ForkInfo {
                    length: be32(data, 26)?,
                    physical: be32(data, 30)?,
                    extents: extents(data, 74)?,
                },
                resource: ForkInfo {
                    length: be32(data, 36)?,
                    physical: be32(data, 40)?,
                    extents: extents(data, 86)?,
                },
                created: be32(data, 44)?,
                modified: be32(data, 48)?,
                backed_up: be32(data, 52)?,
                user_words,
                finder_info: sixteen(data, 56)?,
            })
        }
        // Threads: the same as the records they point to.
        _ => return Ok(None),
    }))
}

/// Changes, as the File Manager makes them: to the catalog and the volume's
/// description in memory, the forks' bytes kept aside.
impl Volume {
    fn entry_mut(&mut self, id: Id) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|e| e.id() == id)
    }

    /// Allocation blocks for `bytes`.
    pub fn blocks_for(&self, bytes: u32) -> u32 {
        bytes.div_ceil(self.info.block_size.max(1))
    }

    /// The counts of what a folder holds and of what the volume does, moved
    /// for an entry added (`up`) or taken away.
    fn count(&mut self, parent: Id, file: bool, up: bool) {
        let step = |v: u32| if up { v + 1 } else { v.saturating_sub(1) };
        if let Some(Entry {
            kind: Kind::Folder(d),
            ..
        }) = self.entry_mut(parent)
        {
            d.valence = step(u32::from(d.valence)) as u16;
        }
        let root = parent == ROOT;
        let info = &mut self.info;
        if file {
            info.file_count = step(info.file_count);
            if root {
                info.files_in_root = step(u32::from(info.files_in_root)) as u16;
            }
        } else {
            info.folder_count = step(info.folder_count);
            if root {
                info.folders_in_root = step(u32::from(info.folders_in_root)) as u16;
            }
        }
    }

    fn next_id(&mut self) -> Id {
        let id = self.info.next_id;
        self.info.next_id += 1;
        id
    }

    /// A new, empty file in a folder, the volume's next ID its own; no type
    /// or creator, both dates `date`.
    pub fn create_file(&mut self, parent: Id, name: &[u8], date: u32) -> Id {
        let id = self.next_id();
        self.entries.push(Entry {
            parent,
            name: name.to_vec(),
            kind: Kind::File(File {
                id,
                file_type: [0; 4],
                creator: [0; 4],
                finder_flags: 0,
                location: (0, 0),
                finder_folder: 0,
                flags: 0,
                created: date,
                modified: date,
                backed_up: 0,
                data: ForkInfo::default(),
                resource: ForkInfo::default(),
                user_words: [0; 16],
                finder_info: [0; 16],
            }),
        });
        self.count(parent, true, true);
        id
    }

    /// A new, empty folder.
    pub fn create_folder(&mut self, parent: Id, name: &[u8], date: u32) -> Id {
        let id = self.next_id();
        self.entries.push(Entry {
            parent,
            name: name.to_vec(),
            kind: Kind::Folder(Folder {
                id,
                valence: 0,
                flags: 0,
                created: date,
                modified: date,
                backed_up: 0,
                user_info: [0; 16],
                finder_info: [0; 16],
            }),
        });
        self.count(parent, false, true);
        id
    }

    /// A fork's bytes made `bytes`, allocated whole blocks enough for them:
    /// the volume's free blocks moved by the difference.
    pub fn set_fork(&mut self, file: Id, fork: Fork, bytes: Vec<u8>) {
        let length = bytes.len() as u32;
        let blocks = self.blocks_for(length);
        let block_size = self.info.block_size;
        let mut before = 0;
        if let Some(Entry {
            kind: Kind::File(f),
            ..
        }) = self.entry_mut(file)
        {
            let info = match fork {
                Fork::Data => &mut f.data,
                Fork::Resource => &mut f.resource,
            };
            before = info.physical / block_size.max(1);
            info.length = length;
            info.physical = blocks * block_size;
        }
        self.info.free_blocks = (i64::from(self.info.free_blocks) + i64::from(before)
            - i64::from(blocks))
        .clamp(0, 0xFFFF) as u16;
        self.written.retain(|(k, _)| *k != (file, fork));
        self.written.push(((file, fork), bytes));
    }

    /// A file's Finder information (its `FInfo`, 16 bytes) and dates set.
    pub fn set_file_info(&mut self, file: Id, finfo: [u8; 16], created: u32, modified: u32) {
        if let Some(Entry {
            kind: Kind::File(f),
            ..
        }) = self.entry_mut(file)
        {
            f.user_words = finfo;
            f.file_type = finfo[0..4].try_into().expect("four");
            f.creator = finfo[4..8].try_into().expect("four");
            f.finder_flags = u16::from_be_bytes([finfo[8], finfo[9]]);
            f.location = (
                i16::from_be_bytes([finfo[10], finfo[11]]),
                i16::from_be_bytes([finfo[12], finfo[13]]),
            );
            f.finder_folder = i16::from_be_bytes([finfo[14], finfo[15]]);
            f.created = created;
            f.modified = modified;
        }
    }

    /// `PBSetCatInfo`'s fields set, a file's or a folder's: its Finder info
    /// (a folder's `DInfo`), its three dates, its extended Finder info.
    pub fn set_cat_info(&mut self, id: Id, user: [u8; 16], dates: [u32; 3], finder: [u8; 16]) {
        let [created, modified, backed_up] = dates;
        match self.entry_mut(id).map(|e| &mut e.kind) {
            Some(Kind::File(_)) => {
                self.set_file_info(id, user, created, modified);
                if let Some(Entry {
                    kind: Kind::File(f),
                    ..
                }) = self.entry_mut(id)
                {
                    f.backed_up = backed_up;
                    f.finder_info = finder;
                }
            }
            Some(Kind::Folder(d)) => {
                d.user_info = user;
                d.created = created;
                d.modified = modified;
                d.backed_up = backed_up;
                d.finder_info = finder;
            }
            None => {}
        }
    }

    /// An entry renamed.
    pub fn rename(&mut self, id: Id, name: &[u8]) {
        if let Some(e) = self.entry_mut(id) {
            e.name = name.to_vec();
        }
    }

    /// An entry deleted, its blocks free again.
    pub fn delete(&mut self, id: Id) {
        let Some(i) = self.entries.iter().position(|e| e.id() == id) else {
            return;
        };
        let e = self.entries.remove(i);
        self.written.retain(|((f, _), _)| *f != id);
        if let Kind::File(f) = &e.kind {
            let freed = (f.data.physical + f.resource.physical) / self.info.block_size.max(1);
            self.info.free_blocks = (u32::from(self.info.free_blocks) + freed).min(0xFFFF) as u16;
        }
        self.count(e.parent, matches!(e.kind, Kind::File(_)), false);
    }
}

/// Two names the same to HFS: equal but for the case of ASCII letters (Mac
/// Roman's accented letters fold as well on a Mac; not yet here).
pub fn same_name(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.eq_ignore_ascii_case(y))
}

/// Every leaf record of a B-tree file, in order: each its key (with its
/// length byte) and its data.
fn leaf_records(tree: &[u8]) -> Result<Vec<Record<'_>>, Error> {
    if tree.len() < 512 {
        return Ok(Vec::new());
    }
    let node_size = usize::from(be16(tree, 14 + 18)?);
    if node_size < 512 {
        return Err(Error::BadBTree("node size"));
    }
    let mut node = be32(tree, 14 + 10)? as usize;
    let mut out = Vec::new();
    let mut seen = 0;
    while node != 0 {
        seen += 1;
        if seen > tree.len() / node_size + 1 {
            return Err(Error::BadBTree("a loop in the leaves"));
        }
        let n = tree
            .get(node * node_size..(node + 1) * node_size)
            .ok_or(Error::BadBTree("a node past the file"))?;
        if n[8] != 0xFF {
            return Err(Error::BadBTree("a leaf that is not"));
        }
        let count = usize::from(be16(n, 10)?);
        for i in 0..count {
            let at = usize::from(be16(n, node_size - 2 * (i + 1))?);
            let key_len = usize::from(*n.get(at).ok_or(Error::Truncated)?);
            // The key, its length byte with it, padded to a word.
            let key_end = at + 1 + key_len;
            let data_at = key_end + (key_end - at) % 2;
            let end = usize::from(be16(n, node_size - 2 * (i + 2))?);
            let key = n.get(at..key_end).ok_or(Error::Truncated)?;
            let data = n.get(data_at..end.max(data_at)).ok_or(Error::Truncated)?;
            out.push((key, data));
        }
        node = be32(n, 0)? as usize;
    }
    Ok(out)
}
