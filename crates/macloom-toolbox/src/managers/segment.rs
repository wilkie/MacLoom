//! The Segment Loader: the A5 world laid out at launch (`launch.rs`), and
//! `_LoadSeg`, which loads a `CODE` segment and rewrites its jump table
//! entries to jump to it.
//!
//! An unloaded entry (`CODE` 0, `macloom_rsrc::code`) is
//! `offset; MOVE.W #segment,-(SP); _LoadSeg`, entered at its second word. Once
//! the segment is in, each of its entries becomes `segment; JMP address`, and
//! the entry that called is run again from its second word: the jump.
//!
//! The far model's entries, which Retro68's runtime loads itself, are not
//! loaded here yet.

use crate::dispatch::{Answer, Args};
use crate::mac::{Mac, Stop};
use crate::managers::memory::LOCKED;

/// `SegHiEnable`: `LoadSeg` moves a segment high before it locks it.
pub(crate) const SEG_HI_ENABLE: u32 = 0xBB2;

/// `_LoadSeg(segment)` (`$A9F0`).
pub fn load_seg(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    // The stack as the ROM's `LoadSeg` calls `MoveHHi`: below its return
    // and its 20 bytes of saved registers [read out: $40F456].
    let below = args.sp().wrapping_sub(24);
    let segment = args.word(mac);
    // It returns six bytes before its return: from a jump table entry, whose
    // last word is the trap, to the entry's `JMP`, now patched. A program's
    // own segment loader may call it so too, by its address, its return
    // pushed to land where it likes [documented: Inside Macintosh II-60;
    // observed: Labyrinth's].
    let back = mac.cpu.registers.pc.wrapping_sub(6);
    // Read whatever `ResLoad` says -- a program may have fetched the
    // segment while it was false, and a segment runs from memory
    // [inferred: Labyrinth fetches its segments so, then loads them].
    let res_load = mac.byte(0xA5E);
    mac.set_byte(0xA5E, 0xFF);
    let found = mac.resource(*b"CODE", segment as i16);
    mac.set_byte(0xA5E, res_load);
    let Some(h) = found else {
        return Err(Stop::Unsupported(format!("_LoadSeg: no CODE {segment}")));
    };
    // Unlocked, it is moved as high in the heap as it goes, where
    // `SegHiEnable` says, then locked [read out: the Plus ROM's `LoadSeg`,
    // $40F456].
    if mac.byte(h) & LOCKED == 0 {
        if mac.byte(SEG_HI_ENABLE) != 0 {
            mac.move_handle_high(h, below);
        }
        let flags = mac.byte(h) | LOCKED;
        mac.set_byte(h, flags);
    }
    let base = mac.deref(h);
    if mac.word(base) == 0xFFFF {
        return Err(Stop::Unsupported(format!(
            "_LoadSeg: CODE {segment} is the far model's"
        )));
    }
    let code = base + 4;
    // The table as it is in memory: a program may have written its own
    // there (one unpacking itself writes the real program's).
    for at in mac.jump_table_entries() {
        if mac.word(at + 2) == 0x3F3C && mac.word(at + 4) == segment {
            let offset = u32::from(mac.word(at));
            mac.set_word(at, segment);
            mac.set_word(at + 2, 0x4EF9);
            mac.set_long(at + 4, code + offset);
        }
    }
    mac.cpu.registers.pc = back;
    Ok(Answer::Nothing)
}

/// `UnloadSeg(routineAddr)` (`$A9F1`): a segment let go -- `routineAddr` a
/// routine's jump table entry, whose word before its `JMP` is its segment;
/// each of that segment's entries made unloaded again, so the next call
/// through one loads it anew [documented: Inside Macintosh II-59]; its
/// block unlocked.
pub fn unload_seg(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let routine = args.long(mac);
    let segment = mac.word(routine.wrapping_sub(2));
    if mac.word(routine) != 0x4EF9 || segment == 0 {
        return Ok(Answer::Nothing);
    }
    let Some(h) = mac.resource(*b"CODE", segment as i16) else {
        return Ok(Answer::Nothing);
    };
    // Unlocked, to move or be purged as its attributes say ($40F4F0).
    let flags = mac.byte(h) & !LOCKED;
    mac.set_byte(h, flags);
    let code = mac.deref(h) + 4;
    for at in mac.jump_table_entries() {
        if mac.word(at + 2) == 0x4EF9 && mac.word(at) == segment {
            let offset = mac.long(at + 4).wrapping_sub(code);
            mac.set_word(at, offset as u16);
            mac.set_word(at + 2, 0x3F3C);
            mac.set_word(at + 4, segment);
            mac.set_word(at + 6, 0xA9F0);
        }
    }
    Ok(Answer::Nothing)
}

impl Mac {
    /// The jump table's entries in memory, each's address: from
    /// `CurJTOffset` above A5, as long as `CODE` 0 made it -- an entry of
    /// another form there (a runtime's own first entry, `JMP` through A5)
    /// passed over -- and on past it while each is an entry, unloaded
    /// (`offset; MOVE.W #segment,-(SP); _LoadSeg`) or loaded (`segment; JMP
    /// address`): a program unpacking itself may write a longer table.
    /// Above the A5 of the moment, not the launch's: a program may make
    /// itself another world [read out: the Plus ROM's `LoadSeg`, $40F47A;
    /// observed: Apple Personal Diagnostics' demo, its A5 its own].
    fn jump_table_entries(&self) -> Vec<u32> {
        let a5 = self.cpu.registers.a[5] & 0x00FF_FFFF;
        let table = a5 + u32::from(self.word(CUR_JT_OFFSET));
        let made = self.launch.jump_table.entries.len() as u32;
        let is_entry = |at: u32| {
            let unloaded = self.word(at + 2) == 0x3F3C && self.word(at + 6) == 0xA9F0;
            let loaded = self.word(at + 2) == 0x4EF9;
            unloaded || loaded
        };
        let mut out: Vec<u32> = (0..made)
            .map(|i| table + 8 * i)
            .filter(|&at| is_entry(at))
            .collect();
        out.extend(
            (made..4096)
                .map(|i| table + 8 * i)
                .take_while(|&at| is_entry(at)),
        );
        out
    }
}

/// `CurJTOffset`: the jump table's offset above A5.
const CUR_JT_OFFSET: u32 = 0x934;
