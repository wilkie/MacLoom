//! StuffIt archives, read: the classic format (`SIT!`, and the `ST..`
//! signatures with `rLau` at 10) and StuffIt 5's, their folders and files,
//! each file's forks unpacked and checked, with its Finder information.
//!
//! The formats are Aladdin's and unpublished; their layout and methods are
//! as The Unarchiver's `XADMaster` reads them (`XADStuffItParser.m`,
//! `XADStuffIt5Parser.m`, `XADStuffIt13Handle.m`,
//! `XADStuffItArsenicHandle.m`; LGPL 2.1), written here afresh but for
//! the format's own tables (`tables`). Methods read: 0, 1, 13, 15 -- what
//! the Macintosh Garden's archives have been found to use (`methods`).
//! Not read: encrypted entries, the older methods 2 (LZW), 3, 5 and 8.
//!
//! An archive may come wrapped -- in MacBinary or BinHex (`binhex`), or as
//! a self-extracting archive, the archive its data fork -- and is read
//! from inside. A wrapped file that is not an archive (an application
//! in BinHex by itself) is read as an archive of that one file.

pub mod binhex;
pub mod bits;
pub mod methods;
pub mod tables;

/// A file in an archive.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct File {
    /// Its folders' names and its own, outermost first.
    pub path: Vec<Vec<u8>>,
    pub file_type: [u8; 4],
    pub creator: [u8; 4],
    pub finder_flags: u16,
    pub created: u32,
    pub modified: u32,
    pub data: Vec<u8>,
    pub resource: Vec<u8>,
}

impl File {
    /// Its name, the last of its path.
    pub fn name(&self) -> &[u8] {
        self.path.last().map_or(&[], Vec::as_slice)
    }

    /// Its path, colons between.
    pub fn path_string(&self) -> String {
        self.path
            .iter()
            .map(|p| p.iter().map(|&c| mac_roman(c)).collect::<String>())
            .collect::<Vec<_>>()
            .join(":")
    }
}

/// A byte of Mac Roman as a character, where ASCII; else `?`.
fn mac_roman(c: u8) -> char {
    if (0x20..0x7F).contains(&c) {
        c as char
    } else {
        '?'
    }
}

fn be16(b: &[u8], at: usize) -> Result<u16, String> {
    b.get(at..at + 2)
        .map(|x| u16::from_be_bytes([x[0], x[1]]))
        .ok_or_else(|| format!("truncated at {at}"))
}

fn be32(b: &[u8], at: usize) -> Result<u32, String> {
    b.get(at..at + 4)
        .map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]))
        .ok_or_else(|| format!("truncated at {at}"))
}

fn slice(b: &[u8], at: usize, len: usize) -> Result<&[u8], String> {
    b.get(at..at + len)
        .ok_or_else(|| format!("a fork runs past the end, at {at}"))
}

/// Which format an archive is in, if it is one -- the archive itself in a
/// MacBinary file's data fork taken out first.
pub fn archive_bytes(bytes: &[u8]) -> Option<&[u8]> {
    let is_classic = |b: &[u8]| {
        b.len() >= 22
            && &b[10..14] == b"rLau"
            && (&b[..4] == b"SIT!" || (b[0] == b'S' && b[1] == b'T'))
    };
    let is_five = |b: &[u8]| b.starts_with(b"StuffIt (c)1997-");
    if is_classic(bytes) || is_five(bytes) {
        return Some(bytes);
    }
    // MacBinary: the data fork after its 128-byte header.
    if bytes.len() > 128 && bytes[0] == 0 && bytes[74] == 0 {
        let len = u32::from_be_bytes(bytes[83..87].try_into().ok()?) as usize;
        let inner = bytes.get(128..128 + len)?;
        if is_classic(inner) || is_five(inner) {
            return Some(inner);
        }
    }
    None
}

/// Every file of an archive, unpacked -- out of its wrapping first, if it
/// has one (BinHex, MacBinary): the archive the wrapped file's data fork,
/// or else the wrapped file alone.
pub fn read(bytes: &[u8]) -> Result<Vec<File>, String> {
    if archive_bytes(bytes).is_none() && !is_macbinary(bytes) && binhex::is_binhex(bytes) {
        let f = binhex::decode(bytes)?;
        if archive_bytes(&f.data).is_some() {
            return read_archive(&f.data);
        }
        return Ok(vec![File {
            path: vec![f.name],
            file_type: f.file_type,
            creator: f.creator,
            finder_flags: f.finder_flags,
            data: f.data,
            resource: f.resource,
            ..File::default()
        }]);
    }
    if archive_bytes(bytes).is_none() && is_macbinary(bytes) {
        let header = &bytes[..128];
        let long = |at: usize| u32::from_be_bytes(header[at..at + 4].try_into().unwrap()) as usize;
        let (data_len, rsrc_len) = (long(83), long(87));
        let rsrc_at = 128 + data_len.div_ceil(128) * 128;
        let data = slice(bytes, 128, data_len)?.to_vec();
        if archive_bytes(&data).is_some() {
            return read_archive(&data);
        }
        let name_len = usize::from(header[1]).min(63);
        return Ok(vec![File {
            path: vec![header[2..2 + name_len].to_vec()],
            file_type: header[65..69].try_into().unwrap(),
            creator: header[69..73].try_into().unwrap(),
            finder_flags: u16::from_be_bytes([header[73], header[101]]),
            created: be32(header, 91)?,
            modified: be32(header, 95)?,
            data,
            resource: slice(bytes, rsrc_at, rsrc_len)?.to_vec(),
        }]);
    }
    read_archive(bytes)
}

/// Whether the bytes are MacBinary: its header's zero bytes, a name of 1
/// to 63 characters, and forks that fit.
fn is_macbinary(bytes: &[u8]) -> bool {
    if bytes.len() < 128 || bytes[0] != 0 || bytes[74] != 0 || bytes[82] != 0 {
        return false;
    }
    let name = usize::from(bytes[1]);
    let long = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    (1..=63).contains(&name) && 128 + long(83).div_ceil(128) * 128 + long(87) <= bytes.len() + 128
}

/// Every file of an archive itself, unwrapped already but for MacBinary.
fn read_archive(bytes: &[u8]) -> Result<Vec<File>, String> {
    let b = archive_bytes(bytes).ok_or("not a StuffIt archive")?;
    if b.starts_with(b"StuffIt (c)1997-") {
        read_five(b)
    } else {
        read_classic(b)
    }
}

/// A fork unpacked and checked by its CRC-16, where it has one (not with
/// method 15, whose own check is inside it).
fn fork(
    packed: &[u8],
    method: u8,
    len: u32,
    crc: u16,
    name: &str,
    which: &str,
) -> Result<Vec<u8>, String> {
    let m = method & 0x0F;
    let out = methods::unpack(m, packed, len as usize)
        .map_err(|e| format!("{name}, its {which} fork: {e}"))?;
    if m != 15 && out.len() == len as usize && methods::crc16(&out) != crc {
        return Err(format!(
            "{name}, its {which} fork (method {m}): its CRC does not agree"
        ));
    }
    Ok(out)
}

/// The classic format: a 22-byte header, then 112-byte headers each
/// followed by its resource fork and its data fork, packed; a folder's
/// header (method 32) before what it holds, another (33) after.
fn read_classic(b: &[u8]) -> Result<Vec<File>, String> {
    let total = be32(b, 6)? as usize;
    let end = total.min(b.len());
    let mut at = 22;
    let mut folders: Vec<Vec<u8>> = Vec::new();
    let mut files = Vec::new();
    while at + 112 <= end {
        let h = &b[at..at + 112];
        if methods::crc16(&h[..110]) != be16(h, 110)? {
            return Err(format!("a file header's CRC does not agree, at {at}"));
        }
        let (rmethod, dmethod) = (h[0], h[1]);
        let name = h[3..3 + usize::from(h[2]).min(31)].to_vec();
        at += 112;
        let folder = |m: u8| m & 0x6F;
        if folder(rmethod) == 32 || folder(dmethod) == 32 {
            folders.push(name);
            continue;
        }
        if folder(rmethod) == 33 || folder(dmethod) == 33 {
            folders.pop();
            continue;
        }
        if (rmethod | dmethod) & 0x80 != 0 {
            return Err(format!("{}: encrypted", String::from_utf8_lossy(&name)));
        }
        let (rlen, dlen, rcomp, dcomp) = (
            be32(h, 84)?,
            be32(h, 88)?,
            be32(h, 92)? as usize,
            be32(h, 96)? as usize,
        );
        let shown = String::from_utf8_lossy(&name).into_owned();
        let resource = fork(
            slice(b, at, rcomp)?,
            rmethod,
            rlen,
            be16(h, 100)?,
            &shown,
            "resource",
        )?;
        let data = fork(
            slice(b, at + rcomp, dcomp)?,
            dmethod,
            dlen,
            be16(h, 102)?,
            &shown,
            "data",
        )?;
        at += rcomp + dcomp;
        let mut path = folders.clone();
        path.push(name);
        files.push(File {
            path,
            file_type: h[66..70].try_into().expect("four"),
            creator: h[70..74].try_into().expect("four"),
            finder_flags: be16(h, 74)?,
            created: be32(h, 76)?,
            modified: be32(h, 80)?,
            data,
            resource,
        });
    }
    Ok(files)
}

/// StuffIt 5: an 80-byte text, then the archive's header; entries each a
/// header (`$A5A5A5A5`) whose second block holds the Finder information
/// and the resource fork's lengths, then the forks, resource first. A
/// folder's entry counts what it holds.
fn read_five(b: &[u8]) -> Result<Vec<File>, String> {
    let version = b.get(82).copied().ok_or("truncated")?;
    if version != 5 {
        return Err(format!("StuffIt 5 version {version}"));
    }
    if b[83] & 0x80 != 0 {
        return Err("encrypted".into());
    }
    let mut left = u32::from(be16(b, 92)?);
    let mut at = be32(b, 94)? as usize;
    let mut folders: std::collections::HashMap<u32, Vec<Vec<u8>>> =
        std::collections::HashMap::new();
    let mut files = Vec::new();
    while left > 0 {
        left -= 1;
        let start = at;
        if be32(b, at)? != 0xA5A5_A5A5 {
            return Err(format!("no entry at {at}"));
        }
        let version = b[at + 4];
        let header_size = usize::from(be16(b, at + 6)?);
        let flags = b[at + 9];
        let created = be32(b, at + 10)?;
        let modified = be32(b, at + 14)?;
        let parent = be32(b, at + 26)?;
        let name_len = usize::from(be16(b, at + 30)?);
        let dlen = be32(b, at + 34)?;
        let dcomp = be32(b, at + 38)? as usize;
        let dcrc = be16(b, at + 42)?;
        let mut p = at + 46;
        let directory = flags & 0x40 != 0;
        let mut dmethod = 0;
        let mut children = 0;
        if directory {
            children = u32::from(be16(b, p)?);
            p += 2;
            if dlen == 0xFFFF_FFFF {
                // A marker after a folder's entry, not counted.
                left += 1;
                at = p;
                continue;
            }
        } else {
            dmethod = b[p];
            let pass = usize::from(b[p + 1]);
            if flags & 0x20 != 0 || pass != 0 {
                return Err("encrypted".into());
            }
            p += 2;
        }
        let name = slice(b, p, name_len)?.to_vec();
        p += name_len;
        if p < start + header_size {
            let comment = usize::from(be16(b, p)?);
            p += 4 + comment;
        }
        let something = be16(b, p)?;
        p += 4;
        let file_type: [u8; 4] = slice(b, p, 4)?.try_into().expect("four");
        let creator: [u8; 4] = slice(b, p + 4, 4)?.try_into().expect("four");
        let finder_flags = be16(b, p + 8)?;
        p += 10 + if version == 1 { 22 } else { 18 };
        let mut path = folders.get(&parent).cloned().unwrap_or_default();
        path.push(name);
        if directory {
            folders.insert(start as u32, path);
            left += children;
            at = p;
            continue;
        }
        let (rlen, rcomp, rcrc, rmethod) = if something & 1 != 0 {
            p += 14;
            resource_header(b, p - 14)?
        } else {
            (0, 0, 0, 0)
        };
        let shown =
            String::from_utf8_lossy(path.last().map_or(&[][..], Vec::as_slice)).into_owned();
        let resource = fork(slice(b, p, rcomp)?, rmethod, rlen, rcrc, &shown, "resource")?;
        let data = fork(
            slice(b, p + rcomp, dcomp)?,
            dmethod,
            dlen,
            dcrc,
            &shown,
            "data",
        )?;
        at = p + rcomp + dcomp;
        files.push(File {
            path,
            file_type,
            creator,
            finder_flags,
            created,
            modified,
            data,
            resource,
        });
    }
    Ok(files)
}

/// A StuffIt 5 entry's resource fork, as its second block gives it: length,
/// packed length, CRC-16, method.
fn resource_header(b: &[u8], p: usize) -> Result<(u32, usize, u16, u8), String> {
    if b.get(p + 13).copied().unwrap_or(0) != 0 {
        return Err("encrypted".into());
    }
    let method = b.get(p + 12).copied().unwrap_or(0);
    Ok((
        be32(b, p)?,
        be32(b, p + 4)? as usize,
        be16(b, p + 8)?,
        method,
    ))
}
