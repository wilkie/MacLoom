//! BinHex 4.0, read: a Macintosh file in seven-bit text -- its name, Finder
//! type, creator and flags, and both forks, each part checked by its CRC.
//!
//! The format is Yves Lempereur's, as RFC 1741 sets it down: after the line
//! "(This file must be converted with BinHex 4.0)", text between two colons,
//! six bits a character from a 64-character alphabet, whitespace passed
//! over; the bytes run-length coded (`$90` and a count, the byte before
//! repeated, a count of nought `$90` itself); then the header (the name's
//! length and the name, a version byte, type, creator, flags, the two
//! forks' lengths), the data fork and the resource fork, each followed by
//! its CRC (CCITT, XMODEM's: $1021, from nought).

/// What a BinHex file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BinHex {
    pub name: Vec<u8>,
    pub file_type: [u8; 4],
    pub creator: [u8; 4],
    pub finder_flags: u16,
    pub data: Vec<u8>,
    pub resource: Vec<u8>,
}

const ALPHABET: &[u8; 64] = b"!\"#$%&'()*+,-012345689@ABCDEFGHIJKLMNPQRSTUVXYZ[`abcdefhijklmpqr";
const TAG: &[u8] = b"(This file must be converted with BinHex";

/// Whether the bytes look like BinHex: its tag line somewhere near the
/// start.
pub fn is_binhex(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(4096)];
    head.windows(TAG.len()).any(|w| w == TAG)
}

/// The CRC BinHex keeps: CCITT, polynomial $1021, from nought.
fn crc(bytes: &[u8]) -> u16 {
    let mut crc: u16 = 0;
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

/// A BinHex file decoded.
pub fn decode(bytes: &[u8]) -> Result<BinHex, String> {
    let at = bytes
        .windows(TAG.len())
        .position(|w| w == TAG)
        .ok_or("no BinHex tag line")?;
    let rest = &bytes[at + TAG.len()..];
    let start = rest
        .iter()
        .position(|&b| b == b':')
        .ok_or("no opening colon")?
        + 1;
    let mut table = [0xFFu8; 256];
    for (i, &c) in ALPHABET.iter().enumerate() {
        table[usize::from(c)] = i as u8;
    }
    // Six bits a character, to the closing colon.
    let mut packed = Vec::new();
    let (mut acc, mut nbits) = (0u32, 0);
    let mut closed = false;
    for &c in &rest[start..] {
        if c == b':' {
            closed = true;
            break;
        }
        if c.is_ascii_whitespace() {
            continue;
        }
        let v = table[usize::from(c)];
        if v == 0xFF {
            return Err(format!("a character not BinHex's: {c:#04x}"));
        }
        acc = (acc << 6) | u32::from(v);
        nbits += 6;
        if nbits >= 8 {
            nbits -= 8;
            packed.push((acc >> nbits) as u8);
        }
    }
    if !closed {
        return Err("no closing colon".into());
    }
    // The run-length coding undone.
    let mut out: Vec<u8> = Vec::with_capacity(packed.len());
    let mut i = 0;
    while i < packed.len() {
        let b = packed[i];
        i += 1;
        if b != 0x90 {
            out.push(b);
            continue;
        }
        let count = *packed.get(i).ok_or("a run cut short")?;
        i += 1;
        if count == 0 {
            out.push(0x90);
        } else {
            let last = *out.last().ok_or("a run with nothing before it")?;
            for _ in 1..count {
                out.push(last);
            }
        }
    }
    let get = |from: usize, len: usize| -> Result<&[u8], String> {
        out.get(from..from + len)
            .ok_or_else(|| format!("cut short at {from}"))
    };
    let word = |from: usize| -> Result<u16, String> {
        let b = get(from, 2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    };
    let long = |from: usize| -> Result<usize, String> {
        let b = get(from, 4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    let name_len = usize::from(*out.first().ok_or("empty")?);
    let h = 1 + name_len + 1;
    let header_end = h + 4 + 4 + 2 + 4 + 4;
    if word(header_end)? != crc(get(0, header_end)?) {
        return Err("the header's CRC does not agree".into());
    }
    let (data_len, rsrc_len) = (long(h + 10)?, long(h + 14)?);
    let data_at = header_end + 2;
    let data = get(data_at, data_len)?.to_vec();
    if word(data_at + data_len)? != crc(&data) {
        return Err("the data fork's CRC does not agree".into());
    }
    let rsrc_at = data_at + data_len + 2;
    let resource = get(rsrc_at, rsrc_len)?.to_vec();
    if word(rsrc_at + rsrc_len)? != crc(&resource) {
        return Err("the resource fork's CRC does not agree".into());
    }
    let four = |from: usize| -> Result<[u8; 4], String> { Ok(get(from, 4)?.try_into().unwrap()) };
    Ok(BinHex {
        name: get(1, name_len)?.to_vec(),
        file_type: four(h)?,
        creator: four(h + 4)?,
        finder_flags: word(h + 8)?,
        data,
        resource,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bytes put into BinHex: the inverse, for the tests (no run-length coding
    /// but `$90`'s escape).
    fn encode(name: &[u8], data: &[u8], rsrc: &[u8]) -> Vec<u8> {
        let mut raw = vec![name.len() as u8];
        raw.extend_from_slice(name);
        raw.push(0);
        raw.extend_from_slice(b"APPLabcd");
        raw.extend_from_slice(&0x0100u16.to_be_bytes());
        raw.extend_from_slice(&(data.len() as u32).to_be_bytes());
        raw.extend_from_slice(&(rsrc.len() as u32).to_be_bytes());
        let c = crc(&raw);
        raw.extend_from_slice(&c.to_be_bytes());
        for fork in [data, rsrc] {
            raw.extend_from_slice(fork);
            raw.extend_from_slice(&crc(fork).to_be_bytes());
        }
        let mut rle = Vec::new();
        for &b in &raw {
            rle.push(b);
            if b == 0x90 {
                rle.push(0);
            }
        }
        let mut text = b"(This file must be converted with BinHex 4.0)\r\r:".to_vec();
        let (mut acc, mut nbits) = (0u32, 0);
        for &b in &rle {
            acc = (acc << 8) | u32::from(b);
            nbits += 8;
            while nbits >= 6 {
                nbits -= 6;
                text.push(ALPHABET[((acc >> nbits) & 63) as usize]);
            }
        }
        if nbits > 0 {
            text.push(ALPHABET[((acc << (6 - nbits)) & 63) as usize]);
        }
        text.extend_from_slice(b":\r");
        text
    }

    #[test]
    fn round_trip() {
        let data: Vec<u8> = (0..300u32).map(|i| (i * 7) as u8).collect();
        let text = encode(b"Name", &data, b"\x90\x90rsrc");
        assert!(is_binhex(&text));
        let f = decode(&text).unwrap();
        assert_eq!(f.name, b"Name");
        assert_eq!(&f.file_type, b"APPL");
        assert_eq!(&f.creator, b"abcd");
        assert_eq!(f.finder_flags, 0x0100);
        assert_eq!(f.data, data);
        assert_eq!(f.resource, b"\x90\x90rsrc");
    }

    #[test]
    fn bad_crc() {
        let mut text = encode(b"N", b"data", b"");
        let n = text.len();
        text[n - 4] = if text[n - 4] == b'!' { b'"' } else { b'!' };
        assert!(decode(&text).is_err());
    }
}
