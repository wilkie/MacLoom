//! Resource forks read: the map, its types and references, and each
//! resource's data -- the place a Mac application keeps its code (`CODE`), as
//! a Windows program's NE file keeps its segments. `code` reads the segment
//! loader's view of `CODE` 0, the jump table.
//!
//! The layout is Inside Macintosh's (Volume I, "The Resource Manager", and
//! *More Macintosh Toolbox*, "Resource File Format") [documented]; every
//! application in the corpus is a test of it.

pub mod code;
pub mod macbinary;

use std::fmt;

/// A four-character code: a resource's type, a file's type or creator.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OsType(pub [u8; 4]);

impl OsType {
    pub const fn new(code: &[u8; 4]) -> Self {
        Self(*code)
    }
}

impl fmt::Debug for OsType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Mac Roman; the printable ASCII of it is enough to name a type.
        let text: String = self
            .0
            .iter()
            .map(|&b| {
                if b.is_ascii_graphic() || b == b' ' {
                    b as char
                } else {
                    '?'
                }
            })
            .collect();
        write!(f, "'{text}'")
    }
}

/// One resource: its type, ID, name, attributes and data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
    pub kind: OsType,
    pub id: i16,
    /// Mac Roman bytes, as the name list has them.
    pub name: Option<Vec<u8>>,
    /// resSysHeap 64, resPurgeable 32, resLocked 16, resProtected 8,
    /// resPreload 4, resChanged 2.
    pub attributes: u8,
    pub data: Vec<u8>,
    /// Where in the fork its data's length word is: what reading it reads
    /// from. Nought for one made in memory.
    pub offset: u32,
}

/// A resource fork, read whole.
#[derive(Clone, Debug, Default)]
pub struct Fork {
    /// The map's attributes: mapReadOnly 128, mapCompact 64, mapChanged 32.
    pub attributes: u16,
    /// In the order the map lists them, as `Count1Resources` and
    /// `Get1IndResource` count them.
    pub resources: Vec<Resource>,
}

/// Why a fork could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A field or block runs past the end of the fork: what it was.
    Truncated(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Truncated(what) => write!(f, "the resource fork ends inside its {what}"),
        }
    }
}

impl std::error::Error for Error {}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn bytes(&self, at: usize, len: usize, what: &'static str) -> Result<&[u8], Error> {
        self.0
            .get(at..at.checked_add(len).ok_or(Error::Truncated(what))?)
            .ok_or(Error::Truncated(what))
    }

    fn u8(&self, at: usize, what: &'static str) -> Result<u8, Error> {
        Ok(self.bytes(at, 1, what)?[0])
    }

    fn u16(&self, at: usize, what: &'static str) -> Result<u16, Error> {
        let b = self.bytes(at, 2, what)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    fn u24(&self, at: usize, what: &'static str) -> Result<u32, Error> {
        let b = self.bytes(at, 3, what)?;
        Ok(u32::from_be_bytes([0, b[0], b[1], b[2]]))
    }

    fn u32(&self, at: usize, what: &'static str) -> Result<u32, Error> {
        let b = self.bytes(at, 4, what)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
}

impl Fork {
    /// Reads a fork. An empty fork has no resources (a file without one).
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        let r = Reader(bytes);
        let data_start = r.u32(0, "header")? as usize;
        let map_start = r.u32(4, "header")? as usize;

        let attributes = r.u16(map_start + 22, "map")?;
        let types_start = map_start + r.u16(map_start + 24, "map")? as usize;
        let names_start = map_start + r.u16(map_start + 26, "map")? as usize;

        // Counts are stored less one; a map of no types stores -1.
        let type_count = r.u16(types_start, "type list")?.wrapping_add(1);
        let mut resources = Vec::new();
        for t in 0..usize::from(type_count) {
            let entry = types_start + 2 + t * 8;
            let kind = OsType(r.bytes(entry, 4, "type list")?.try_into().unwrap());
            let count = usize::from(r.u16(entry + 4, "type list")?) + 1;
            let refs = types_start + r.u16(entry + 6, "type list")? as usize;
            for n in 0..count {
                let reference = refs + n * 12;
                let id = r.u16(reference, "reference list")? as i16;
                let name_offset = r.u16(reference + 2, "reference list")?;
                let attributes = r.u8(reference + 4, "reference list")?;
                let data_offset = data_start + r.u24(reference + 5, "reference list")? as usize;
                let len = r.u32(data_offset, "data")? as usize;
                let data = r.bytes(data_offset + 4, len, "data")?.to_vec();
                let name = if name_offset == 0xFFFF {
                    None
                } else {
                    let at = names_start + usize::from(name_offset);
                    let len = usize::from(r.u8(at, "name list")?);
                    Some(r.bytes(at + 1, len, "name list")?.to_vec())
                };
                resources.push(Resource {
                    kind,
                    id,
                    name,
                    attributes,
                    data,
                    offset: data_offset as u32,
                });
            }
        }
        Ok(Self {
            attributes,
            resources,
        })
    }

    /// The resource of this type and ID, as `Get1Resource` finds it.
    pub fn get(&self, kind: OsType, id: i16) -> Option<&Resource> {
        self.resources.iter().find(|r| r.kind == kind && r.id == id)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A resource to lay out: type, ID, name and data.
    pub type Spec<'a> = (&'a [u8; 4], i16, Option<&'a [u8]>, &'a [u8]);
    /// A reference as laid out: ID, name offset, data offset.
    type Laid = (i16, u16, u32);

    /// A fork made by hand, as `Rez` would lay it out: the header, the data,
    /// then the map with its types, references and names.
    pub fn fork(resources: &[Spec]) -> Vec<u8> {
        let mut data = Vec::new();
        let mut names = Vec::new();
        // Types in first-seen order, each with its references.
        let mut types: Vec<(&[u8; 4], Vec<Laid>)> = Vec::new();
        for &(kind, id, name, bytes) in resources {
            let data_offset = data.len() as u32;
            data.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
            data.extend_from_slice(bytes);
            let name_offset = name.map_or(0xFFFF, |n| {
                let at = names.len() as u16;
                names.push(n.len() as u8);
                names.extend_from_slice(n);
                at
            });
            match types.iter_mut().find(|(k, _)| *k == kind) {
                Some((_, refs)) => refs.push((id, name_offset, data_offset)),
                None => types.push((kind, vec![(id, name_offset, data_offset)])),
            }
        }
        let type_list_len = 2 + types.len() * 8;
        let mut type_list = ((types.len() as u16).wrapping_sub(1))
            .to_be_bytes()
            .to_vec();
        let mut ref_list = Vec::new();
        for (kind, refs) in &types {
            type_list.extend_from_slice(*kind);
            type_list.extend_from_slice(&(refs.len() as u16 - 1).to_be_bytes());
            type_list.extend_from_slice(&((type_list_len + ref_list.len()) as u16).to_be_bytes());
            for &(id, name_offset, data_offset) in refs {
                ref_list.extend_from_slice(&id.to_be_bytes());
                ref_list.extend_from_slice(&name_offset.to_be_bytes());
                ref_list.push(0);
                ref_list.extend_from_slice(&data_offset.to_be_bytes()[1..]);
                ref_list.extend_from_slice(&[0; 4]);
            }
        }
        let data_start = 256u32;
        let map_start = data_start + data.len() as u32;
        let names_offset = 28 + type_list.len() + ref_list.len();
        let mut map = vec![0u8; 28];
        map[24..26].copy_from_slice(&28u16.to_be_bytes());
        map[26..28].copy_from_slice(&(names_offset as u16).to_be_bytes());
        map.extend_from_slice(&type_list);
        map.extend_from_slice(&ref_list);
        map.extend_from_slice(&names);

        let mut out = vec![0u8; 256];
        out[0..4].copy_from_slice(&data_start.to_be_bytes());
        out[4..8].copy_from_slice(&map_start.to_be_bytes());
        out[8..12].copy_from_slice(&(data.len() as u32).to_be_bytes());
        out[12..16].copy_from_slice(&(map.len() as u32).to_be_bytes());
        out.extend_from_slice(&data);
        out.extend_from_slice(&map);
        out
    }

    #[test]
    fn reads_types_references_and_names() {
        let bytes = fork(&[
            (b"STR ", 128, Some(b"Greeting"), b"\x05Hello"),
            (b"CODE", 0, None, &[0; 16]),
            (b"STR ", 129, None, b"\x00"),
        ]);
        let f = Fork::parse(&bytes).unwrap();
        assert_eq!(f.resources.len(), 3);
        let s = f.get(OsType::new(b"STR "), 128).unwrap();
        assert_eq!(s.name.as_deref(), Some(&b"Greeting"[..]));
        assert_eq!(s.data, b"\x05Hello");
        assert_eq!(f.get(OsType::new(b"STR "), 129).unwrap().name, None);
        assert_eq!(f.get(OsType::new(b"CODE"), 0).unwrap().data.len(), 16);
    }

    #[test]
    fn an_empty_fork_has_nothing() {
        assert!(Fork::parse(&[]).unwrap().resources.is_empty());
    }

    #[test]
    fn a_cut_fork_says_where() {
        let bytes = fork(&[(b"STR ", 128, None, b"\x05Hello")]);
        assert_eq!(
            Fork::parse(&bytes[..260]).unwrap_err(),
            Error::Truncated("map")
        );
    }
}
