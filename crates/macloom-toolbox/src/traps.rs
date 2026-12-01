//! Trap words, and the traps MacLoom keeps.
//!
//! Every call a Mac program makes into the system is an A-line instruction,
//! `$Axxx`, and the trap word says which and how:
//!
//! - **Toolbox traps**, bit 11 set (`$A800`-`$AFFF`): the number is the low
//!   ten bits, an index into the Toolbox trap table. Arguments are on the
//!   stack, Pascal's way -- pushed left to right, room for the result pushed
//!   first, the callee popping them. Bit 10 is auto-pop: return to the
//!   caller's caller, as glue that `JSR`s to an A-line trap expects.
//! - **OS traps**, bit 11 clear (`$A000`-`$A7FF`): the number is the low
//!   eight bits, an index into the OS trap table. Arguments are in A0 and
//!   D0, the result code in D0. Bits 9 and 10 are flags the call reads
//!   (`,ASYNC` and `,HFS` for the File Manager; `,SYS` and `,CLEAR` for the
//!   Memory Manager). Bit 8 set: A0 is not restored, as the call answers in
//!   it. The dispatcher saves D1-D2/A1, and A0 unless bit 8 is set, and puts
//!   the trap word in D1.
//!
//! (Inside Macintosh, "The Trap Dispatcher", and *Operating System
//! Utilities* [documented]; that the ROMs measured here do exactly this is
//! the `trapdisp` probe's to record.)
//!
//! As WinLoom gives each module's exports a stub segment, MacLoom gives
//! every trap it keeps an entry in real trap tables in the machine's memory,
//! pointing at a stub of its own in the ROM's space: an F-line word the core
//! stops at, naming the trap. A program that asks `GetTrapAddress` for one
//! gets that address, and a program that patches a trap with
//! `SetTrapAddress` -- as INITs, debuggers and many games do -- has its patch
//! called, and calls the stub through the address it saved, as on a real Mac.
//!
//! `KEPT` is kept by hand, as WinLoom's `kept.rs` is. Which traps each ROM
//! and System actually implement is the survey's (`kb/data/traps-<system>.json`,
//! written from the `trapsurv` probe), not this table's.

/// What a trap word says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trap {
    Toolbox { number: u16, auto_pop: bool },
    Os { number: u8, flags: u8, keeps_a0: bool },
}

impl Trap {
    pub fn decode(word: u16) -> Option<Self> {
        if word & 0xF000 != 0xA000 {
            return None;
        }
        Some(if word & 0x0800 != 0 {
            Trap::Toolbox { number: word & 0x03FF, auto_pop: word & 0x0400 != 0 }
        } else {
            Trap::Os { number: word as u8, flags: ((word >> 9) & 3) as u8, keeps_a0: word & 0x0100 == 0 }
        })
    }
}

/// How a kept trap takes its arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Convention {
    /// Pascal, on the stack: the bytes of arguments popped, and the bytes of
    /// result the caller made room for.
    Stack { pops: u8, returns: u8 },
    /// In registers, the result code in D0.
    Registers,
    /// A selector picks the routine (`_Pack`s, `_HFSDispatch`,
    /// `_Gestalt`'s neighbours, `_ShutDown`): read per selector.
    Selector,
}

/// A trap MacLoom answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kept {
    pub word: u16,
    pub name: &'static str,
    pub convention: Convention,
    /// Answered as a stub, not yet implemented.
    pub stub: bool,
}

const fn tb(word: u16, name: &'static str, pops: u8, returns: u8) -> Kept {
    Kept { word, name, convention: Convention::Stack { pops, returns }, stub: true }
}

const fn os(word: u16, name: &'static str) -> Kept {
    Kept { word, name, convention: Convention::Registers, stub: true }
}

/// The first traps to keep: those a probe's own harness needs (the File
/// Manager's, to write its records; `_ExitToShell`) and QuickDraw's
/// rectangle arithmetic, the first thing measured. A starting list, to grow
/// as the probes and the corpus ask for more.
#[rustfmt::skip]
pub static KEPT: &[Kept] = &[
    // The File Manager, low level: a probe writes its records through them.
    os(0xA000, "_Open"),
    os(0xA001, "_Close"),
    os(0xA002, "_Read"),
    os(0xA003, "_Write"),
    os(0xA008, "_Create"),
    // The Memory Manager.
    os(0xA11E, "_NewPtr"),
    os(0xA01F, "_DisposPtr"),
    os(0xA122, "_NewHandle"),
    os(0xA023, "_DisposHandle"),
    os(0xA024, "_SetHandleSize"),
    os(0xA025, "_GetHandleSize"),
    os(0xA029, "_HLock"),
    os(0xA02A, "_HUnlock"),
    os(0xA02E, "_BlockMove"),
    // The Trap Manager.
    os(0xA146, "_GetTrapAddress"),
    os(0xA047, "_SetTrapAddress"),
    // QuickDraw's rectangles (`quickdraw::rect`).
    tb(0xA8A6, "_EqualRect", 8, 2),
    tb(0xA8A7, "_SetRect", 12, 0),
    tb(0xA8A8, "_OffsetRect", 8, 0),
    tb(0xA8A9, "_InsetRect", 8, 0),
    tb(0xA8AA, "_SectRect", 12, 2),
    tb(0xA8AB, "_UnionRect", 12, 0),
    tb(0xA8AD, "_PtInRect", 8, 2),
    tb(0xA8AE, "_EmptyRect", 4, 2),
    // Starting up and leaving.
    tb(0xA86E, "_InitGraf", 4, 0),
    tb(0xA8FE, "_InitFonts", 0, 0),
    tb(0xA912, "_InitWindows", 0, 0),
    tb(0xA930, "_InitMenus", 0, 0),
    tb(0xA9CC, "_TEInit", 0, 0),
    tb(0xA97B, "_InitDialogs", 4, 0),
    tb(0xA850, "_InitCursor", 0, 0),
    tb(0xA9F0, "_LoadSeg", 2, 0),
    tb(0xA9F4, "_ExitToShell", 0, 0),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_both_kinds() {
        assert_eq!(Trap::decode(0xA8AA), Some(Trap::Toolbox { number: 0xAA, auto_pop: false }));
        assert_eq!(Trap::decode(0xACAA), Some(Trap::Toolbox { number: 0xAA, auto_pop: true }));
        // _NewHandle,SYS,CLEAR answers in A0.
        assert_eq!(Trap::decode(0xA722), Some(Trap::Os { number: 0x22, flags: 3, keeps_a0: false }));
        assert_eq!(Trap::decode(0xA003), Some(Trap::Os { number: 3, flags: 0, keeps_a0: true }));
        assert_eq!(Trap::decode(0x4E75), None);
    }

    #[test]
    fn the_table_names_each_word_once() {
        for (i, a) in KEPT.iter().enumerate() {
            assert!(Trap::decode(a.word).is_some(), "{} is not a trap word", a.name);
            assert!(KEPT[i + 1..].iter().all(|b| b.word != a.word), "{} kept twice", a.name);
        }
    }
}
