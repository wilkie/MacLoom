//! `CODE` 0: the sizes of the application's A5 world and its jump table, as
//! the Segment Loader reads them at launch (Inside Macintosh II, "The Segment
//! Loader") [documented].
//!
//! Above A5 lie the application parameters and the jump table; below it, the
//! application's globals and QuickDraw's. Each jump table entry of a segment
//! not yet loaded is
//!
//! ```text
//! offset in segment (2)   MOVE.W #segment,-(SP) ($3F3C)   segment (2)   _LoadSeg ($A9F0)
//! ```
//!
//! and the Segment Loader rewrites it, once the segment is in, as
//! `segment (2)   JMP abs.l ($4EF9)   address (4)`.
//!
//! The 32-bit "far model" jump table, of later MPW and of Retro68, which
//! builds every probe: after an entry `$0000 $FFFF $0000 $0000`, each entry
//! is `segment (2)   _LoadSeg ($A9F0)   offset in segment (4)`, so that a
//! segment can be larger than 32K. Its `CODE` segments' headers (40 bytes,
//! starting `$FFFF`) are read by the Segment Loader's side, to come.

use crate::Error;

/// `CODE` 0's header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JumpTable {
    pub above_a5: u32,
    pub below_a5: u32,
    /// Where the table starts, from A5: 32 in every application seen so far.
    pub offset: u32,
    pub entries: Vec<Entry>,
}

/// One jump table entry, as it lies in `CODE` 0 before launch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// A routine in a segment not yet loaded: its offset in that segment.
    Unloaded { segment: u16, offset: u16 },
    /// The far model's marker: the entries after it are `Far`.
    FarMarker,
    /// A routine in a segment not yet loaded, in the far model.
    Far { segment: u16, offset: u32 },
    /// Eight bytes of anything else, kept as they are.
    Other([u8; 8]),
}

impl JumpTable {
    pub fn parse(code0: &[u8]) -> Result<Self, Error> {
        let long = |at: usize| -> Result<u32, Error> {
            code0
                .get(at..at + 4)
                .map(|b| u32::from_be_bytes(b.try_into().unwrap()))
                .ok_or(Error::Truncated("CODE 0 header"))
        };
        let above_a5 = long(0)?;
        let below_a5 = long(4)?;
        let length = long(8)? as usize;
        let offset = long(12)?;
        // The Segment Loader copies the header's length from the
        // resource's data whatever the resource's size (`BlockMove` at
        // $40F69A): BBEdit Lite's says 9,184 bytes and holds 1,534, the
        // rest whatever the heap had after it [read out: the Plus ROM;
        // observed: BBEdit Lite 3.0 runs]. Here, nought.
        let mut table = code0.get(16..).unwrap_or_default().to_vec();
        table.resize(length, 0);
        let mut far = false;
        let entries = table
            .chunks_exact(8)
            .map(|e| {
                let word = |i: usize| u16::from_be_bytes([e[i], e[i + 1]]);
                if e == [0, 0, 0xFF, 0xFF, 0, 0, 0, 0] {
                    far = true;
                    Entry::FarMarker
                } else if far && word(2) == 0xA9F0 {
                    Entry::Far {
                        segment: word(0),
                        offset: u32::from_be_bytes(e[4..8].try_into().unwrap()),
                    }
                } else if word(2) == 0x3F3C && word(6) == 0xA9F0 {
                    Entry::Unloaded {
                        segment: word(4),
                        offset: word(0),
                    }
                } else {
                    Entry::Other(e.try_into().unwrap())
                }
            })
            .collect();
        Ok(Self {
            above_a5,
            below_a5,
            offset,
            entries,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_longer_than_its_resource_is_nought_past_it() {
        let mut code0 = Vec::new();
        for long in [0x30u32, 0x200, 24, 32] {
            code0.extend_from_slice(&long.to_be_bytes());
        }
        code0.extend_from_slice(&[0x00, 0x00, 0x3F, 0x3C, 0x00, 0x01, 0xA9, 0xF0]);
        let t = JumpTable::parse(&code0).unwrap();
        assert_eq!(
            t.entries,
            [
                Entry::Unloaded {
                    segment: 1,
                    offset: 0
                },
                Entry::Other([0; 8]),
                Entry::Other([0; 8]),
            ]
        );
    }

    #[test]
    fn reads_the_unloaded_entries() {
        let mut code0 = Vec::new();
        for long in [0x30u32, 0x200, 16, 32] {
            code0.extend_from_slice(&long.to_be_bytes());
        }
        code0.extend_from_slice(&[0x00, 0x00, 0x3F, 0x3C, 0x00, 0x01, 0xA9, 0xF0]);
        code0.extend_from_slice(&[0x01, 0x24, 0x3F, 0x3C, 0x00, 0x02, 0xA9, 0xF0]);
        let t = JumpTable::parse(&code0).unwrap();
        assert_eq!((t.above_a5, t.below_a5, t.offset), (0x30, 0x200, 32));
        assert_eq!(
            t.entries,
            [
                Entry::Unloaded {
                    segment: 1,
                    offset: 0
                },
                Entry::Unloaded {
                    segment: 2,
                    offset: 0x124
                }
            ]
        );
    }

    /// As Retro68 lays out `rectops`' table: one near entry, the marker,
    /// then far entries.
    #[test]
    fn reads_the_far_model() {
        let mut code0 = Vec::new();
        for long in [72u32, 9372, 24, 32] {
            code0.extend_from_slice(&long.to_be_bytes());
        }
        code0.extend_from_slice(&[0x00, 0x00, 0x3F, 0x3C, 0x00, 0x01, 0xA9, 0xF0]);
        code0.extend_from_slice(&[0x00, 0x00, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00]);
        code0.extend_from_slice(&[0x00, 0x01, 0xA9, 0xF0, 0x00, 0x00, 0x23, 0x88]);
        let t = JumpTable::parse(&code0).unwrap();
        assert_eq!(
            t.entries,
            [
                Entry::Unloaded {
                    segment: 1,
                    offset: 0
                },
                Entry::FarMarker,
                Entry::Far {
                    segment: 1,
                    offset: 0x2388
                }
            ]
        );
    }
}
