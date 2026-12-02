//! MacBinary: a Mac file's name, Finder info and two forks in one stream, as
//! Retro68 writes its applications and the Mac's archives were passed
//! around. A 128-byte header -- the name a Pascal string at 1, the type and
//! creator at 65 and 69, the forks' lengths at 83 and 87 -- then the data
//! fork and the resource fork, each padded to 128 bytes.

use crate::{Error, OsType};

/// A file read out of MacBinary.
#[derive(Clone, Debug)]
pub struct MacBinary {
    pub name: Vec<u8>,
    pub kind: OsType,
    pub creator: OsType,
    pub data: Vec<u8>,
    pub resource: Vec<u8>,
}

impl MacBinary {
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let header = bytes
            .get(..128)
            .ok_or(Error::Truncated("MacBinary header"))?;
        let len = usize::from(header[1]).min(63);
        let long = |at: usize| u32::from_be_bytes(header[at..at + 4].try_into().unwrap()) as usize;
        let four = |at: usize| OsType(header[at..at + 4].try_into().unwrap());
        let (data_len, rsrc_len) = (long(83), long(87));
        let data_start = 128;
        let rsrc_start = data_start + data_len.div_ceil(128) * 128;
        let fork = |start: usize, len: usize| {
            bytes
                .get(start..start + len)
                .map(<[u8]>::to_vec)
                .ok_or(Error::Truncated("MacBinary fork"))
        };
        Ok(Self {
            name: header[2..2 + len].to_vec(),
            kind: four(65),
            creator: four(69),
            data: fork(data_start, data_len)?,
            resource: fork(rsrc_start, rsrc_len)?,
        })
    }
}

/// A file written as MacBinary II: the header -- name, type, creator,
/// Finder flags (high byte at 73, low at 101), the forks' lengths, the
/// dates at 91 and 95, version bytes 129 at 122 and 123, and the CRC-16
/// (CCITT, as XMODEM computes it) of its first 124 bytes at 124 -- then
/// the forks, each padded to 128 bytes.
#[derive(Clone, Debug, Default)]
pub struct Writer<'a> {
    pub name: &'a [u8],
    pub kind: [u8; 4],
    pub creator: [u8; 4],
    pub finder_flags: u16,
    pub created: u32,
    pub modified: u32,
    pub data: &'a [u8],
    pub resource: &'a [u8],
}

impl Writer<'_> {
    pub fn write(&self) -> Vec<u8> {
        let mut h = [0u8; 128];
        let len = self.name.len().min(63);
        h[1] = len as u8;
        h[2..2 + len].copy_from_slice(&self.name[..len]);
        h[65..69].copy_from_slice(&self.kind);
        h[69..73].copy_from_slice(&self.creator);
        h[73] = (self.finder_flags >> 8) as u8;
        h[83..87].copy_from_slice(&(self.data.len() as u32).to_be_bytes());
        h[87..91].copy_from_slice(&(self.resource.len() as u32).to_be_bytes());
        h[91..95].copy_from_slice(&self.created.to_be_bytes());
        h[95..99].copy_from_slice(&self.modified.to_be_bytes());
        h[101] = self.finder_flags as u8;
        h[122] = 129;
        h[123] = 129;
        let crc = crc_ccitt(&h[..124]);
        h[124..126].copy_from_slice(&crc.to_be_bytes());
        let mut out = h.to_vec();
        for fork in [self.data, self.resource] {
            out.extend_from_slice(fork);
            out.resize(out.len().div_ceil(128) * 128, 0);
        }
        out
    }
}

/// CRC-16/XMODEM: polynomial $1021, nought to begin.
fn crc_ccitt(bytes: &[u8]) -> u16 {
    let mut crc = 0u16;
    for &b in bytes {
        crc ^= u16::from(b) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let w = Writer {
            name: b"Notes",
            kind: *b"TEXT",
            creator: *b"ttxt",
            data: b"hello",
            resource: &[1, 2, 3],
            ..Writer::default()
        };
        let m = MacBinary::parse(&w.write()).unwrap();
        assert_eq!(m.name, b"Notes");
        assert_eq!(m.kind, OsType(*b"TEXT"));
        assert_eq!(m.data, b"hello");
        assert_eq!(m.resource, [1, 2, 3]);
        // XMODEM's check value.
        assert_eq!(crc_ccitt(b"123456789"), 0x31C3);
    }
}
