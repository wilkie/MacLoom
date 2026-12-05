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
//! Utilities* [documented]; that the dispatcher saves and restores exactly
//! this is the `trapdisp` probe's to record.)
//!
//! **The tables, on a Mac Plus under System 6.0.8** [measured: `trapsurv`
//! and `lowmem`, every entry of both agreeing]:
//!
//! - the OS table, 256 addresses of four bytes from `$0400` (`OS_TABLE`);
//! - the Toolbox table, 512 from `$0C00` (`TOOLBOX_TABLE`), to `$13FF`, where
//!   the System heap begins. A Toolbox number is taken modulo 512:
//!   `$AA00`-`$ABFF` are `$A800`-`$A9FF` again;
//! - the original `GetTrapAddress` (`$A146`, neither flag bit) reads the OS
//!   table for numbers below `$50` and the Toolbox table for the rest, as one
//!   table of 512 would be read; `GetOSTrapAddress` and `GetToolTrapAddress`
//!   (bits 9 and 10 set) read each table by its own numbers;
//! - the Line 1010 vector (`$0028`) is the ROM's dispatcher, `$00401F52`;
//!   `_Unimplemented` is `$00400806`.
//!
//! Whether that layout is the Plus ROM's own or System 6.0.8's is not yet
//! known: a probe that runs without the System, or a reading of the ROM,
//! would settle it. Of the 656 traps the Plus implements under 6.0.8, 181
//! are in RAM, the System file's patches and additions
//! (`kb/data/traps-plus-6.0.8.json`).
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
//! and System actually implement is the survey's
//! (`kb/data/traps-<machine>-<system>.json`, written by `scripts/kb/traps.mjs`
//! from the `trapsurv` probe), not this table's; `tests/survey.rs` holds
//! `KEPT` to it.

/// Where the OS trap table is, on the Plus under System 6.0.8.
pub const OS_TABLE: u32 = 0x0400;
/// How many OS traps it holds.
pub const OS_ENTRIES: u16 = 256;
/// Where the Toolbox trap table is, on the Plus under System 6.0.8.
pub const TOOLBOX_TABLE: u32 = 0x0C00;
/// How many Toolbox traps it holds: numbers are taken modulo this.
pub const TOOLBOX_ENTRIES: u16 = 512;

/// `_Unimplemented`'s Toolbox number (`$A89F`).
pub const UNIMPLEMENTED: u16 = 0x09F;

/// What a trap word says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trap {
    Toolbox {
        number: u16,
        auto_pop: bool,
    },
    Os {
        number: u8,
        flags: u8,
        keeps_a0: bool,
    },
}

impl Trap {
    pub fn decode(word: u16) -> Option<Self> {
        if word & 0xF000 != 0xA000 {
            return None;
        }
        Some(if word & 0x0800 != 0 {
            Trap::Toolbox {
                number: word & 0x03FF,
                auto_pop: word & 0x0400 != 0,
            }
        } else {
            Trap::Os {
                number: word as u8,
                flags: ((word >> 9) & 3) as u8,
                keeps_a0: word & 0x0100 == 0,
            }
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
    Kept {
        word,
        name,
        convention: Convention::Stack { pops, returns },
        stub: true,
    }
}

const fn os(word: u16, name: &'static str) -> Kept {
    Kept {
        word,
        name,
        convention: Convention::Registers,
        stub: true,
    }
}

const fn sel(word: u16, name: &'static str) -> Kept {
    Kept {
        word,
        name,
        convention: Convention::Selector,
        stub: true,
    }
}

/// A kept trap a function answers (`dispatch`), not a stub.
const fn y(kept: Kept) -> Kept {
    Kept {
        stub: false,
        ..kept
    }
}

/// The traps kept so far: those the probes' own harness and Retro68's
/// runtime need, and QuickDraw's rectangle arithmetic, the first thing
/// measured. A starting list, to grow as the probes and the corpus ask for
/// more. A trap marked `y` is answered by a function (`dispatch`); the rest
/// are stubs, their arguments popped and nought answered. `dispatch::tests`
/// holds the two to each other.
#[rustfmt::skip]
pub static KEPT: &[Kept] = &[
    // The File Manager, low level: a probe writes its records through them.
    y(os(0xA000, "_Open")),
    y(os(0xA001, "_Close")),
    y(os(0xA002, "_Read")),
    y(os(0xA007, "_GetVolInfo")),
    y(os(0xA00A, "_OpenRF")),
    y(os(0xA00C, "_GetFileInfo")),
    y(os(0xA011, "_GetEOF")),
    y(os(0xA014, "_GetVol")),
    y(os(0xA015, "_SetVol")),
    y(os(0xA018, "_GetFPos")),
    y(os(0xA044, "_SetFPos")),
    y(os(0xA060, "_HFSDispatch")),
    y(os(0xA003, "_Write")),
    y(os(0xA004, "_Control")),
    y(os(0xA005, "_Status")),
    y(os(0xA01C, "_FreeMem")),
    y(os(0xA01D, "_MaxMem")),
    y(os(0xA061, "_MaxBlock")),
    y(os(0xA01A, "_GetZone")),
    y(os(0xA040, "_ReserveMem")),
    y(os(0xA02D, "_SetApplLimit")),
    y(os(0xA1AD, "_Gestalt")),
    y(os(0xA038, "_WriteParam")),
    y(os(0xA019, "_InitZone")),
    y(os(0xA051, "_ReadXPRam")),
    y(os(0xA052, "_WriteXPRam")),
    y(os(0xA039, "_ReadDateTime")),
    y(os(0xA008, "_Create")),
    y(os(0xA009, "_Delete")),
    y(os(0xA00B, "_Rename")),
    y(os(0xA00D, "_SetFileInfo")),
    y(os(0xA045, "_FlushFile")),
    y(os(0xA012, "_SetEOF")),
    y(os(0xA00F, "_MountVol")),
    y(os(0xA013, "_FlushVol")),
    // The Memory Manager.
    y(os(0xA11E, "_NewPtr")),
    y(os(0xA01F, "_DisposPtr")),
    y(os(0xA020, "_SetPtrSize")),
    y(os(0xA021, "_GetPtrSize")),
    y(os(0xA058, "_InsTime")),
    y(os(0xA059, "_RmvTime")),
    y(os(0xA05A, "_PrimeTime")),
    y(os(0xA122, "_NewHandle")),
    y(os(0xA166, "_NewEmptyHandle")),
    y(os(0xA0FC, "_CheckLoad")),
    y(os(0xA01B, "_SetZone")),
    y(os(0xA04C, "_CompactMem")),
    y(os(0xA04D, "_PurgeMem")),
    y(os(0xA062, "_PurgeSpace")),
    y(os(0xA065, "_StackSpace")),
    y(os(0xA006, "_KillIO")),
    y(os(0xA033, "_VInstall")),
    y(os(0xA034, "_VRemove")),
    y(os(0xA030, "_OSEventAvail")),
    y(os(0xA031, "_GetOSEvent")),
    y(os(0xA126, "_HandleZone")),
    y(os(0xA054, "_UprString")),
    y(os(0xA04B, "_SetGrowZone")),
    y(os(0xA03C, "_CmpString")),
    y(os(0xA050, "_RelString")),
    y(os(0xA027, "_ReallocHandle")),
    y(os(0xA02B, "_EmptyHandle")),
    y(os(0xA023, "_DisposHandle")),
    y(os(0xA024, "_SetHandleSize")),
    y(os(0xA025, "_GetHandleSize")),
    y(os(0xA029, "_HLock")),
    y(os(0xA02A, "_HUnlock")),
    y(os(0xA02E, "_BlockMove")),
    y(os(0xA055, "_StripAddress")),
    y(os(0xA05E, "_NMInstall")),
    y(os(0xA05F, "_NMRemove")),
    y(os(0xA036, "_MoreMasters")),
    y(os(0xA049, "_HPurge")),
    y(os(0xA04A, "_HNoPurge")),
    y(os(0xA063, "_MaxApplZone")),
    y(os(0xA064, "_MoveHHi")),
    y(os(0xA069, "_HGetState")),
    y(os(0xA06A, "_HSetState")),
    // The Trap Manager.
    y(os(0xA128, "_RecoverHandle")),
    y(os(0xA146, "_GetTrapAddress")),
    y(os(0xA047, "_SetTrapAddress")),
    // The Resource Manager.
    y(tb(0xA9A0, "_GetResource", 6, 4)),
    y(tb(0xA81F, "_Get1Resource", 6, 4)),
    y(tb(0xA83D, "_TEDispatch", 0, 0)),
    y(tb(0xA817, "_CopyMask", 24, 0)),
    y(tb(0xA9DD, "_TEScroll", 8, 0)),
    y(tb(0xA83E, "_TEStylNew", 8, 4)),
    y(tb(0xA820, "_Get1NamedResource", 8, 4)),
    y(tb(0xA9A1, "_GetNamedResource", 8, 4)),
    y(tb(0xA9A3, "_ReleaseResource", 4, 0)),
    y(tb(0xA992, "_DetachResource", 4, 0)),
    y(tb(0xA99B, "_SetResLoad", 2, 0)),
    y(tb(0xA9C4, "_OpenRFPerm", 8, 2)),
    y(tb(0xA9AF, "_ResError", 0, 2)),
    y(tb(0xA9AB, "_AddResource", 14, 0)),
    y(tb(0xA9C6, "_SecondsToDate", 0, 0)),
    y(tb(0xA9C7, "_DateToSeconds", 0, 0)),
    y(tb(0xA9B1, "_CreateResFile", 4, 0)),
    y(tb(0xA9A4, "_HomeResFile", 4, 2)),
    y(tb(0xA9BA, "_GetString", 2, 4)),
    y(tb(0xA9BC, "_GetPicture", 2, 4)),
    y(tb(0xA9A5, "_SizeRsrc", 4, 4)),
    y(tb(0xA9A6, "_GetResAttrs", 4, 2)),
    y(tb(0xA9A7, "_SetResAttrs", 6, 0)),
    y(tb(0xA8F6, "_DrawPicture", 8, 0)),
    y(tb(0xA880, "_SetPt", 8, 0)),
    y(tb(0xA87E, "_AddPt", 8, 0)),
    y(tb(0xA869, "_FixRatio", 4, 4)),
    y(tb(0xA866, "_StuffHex", 8, 0)),
    y(tb(0xA868, "_FixMul", 8, 4)),
    y(tb(0xA86C, "_FixRound", 4, 2)),
    y(tb(0xA8F9, "_MapPt", 12, 0)),
    y(tb(0xA8FA, "_MapRect", 12, 0)),
    y(tb(0xA8FB, "_MapRgn", 12, 0)),
    y(tb(0xA87F, "_SubPt", 8, 0)),
    y(tb(0xA881, "_EqualPt", 8, 2)),
    y(tb(0xA9A2, "_LoadResource", 4, 0)),
    y(tb(0xA9A8, "_GetResInfo", 16, 0)),
    y(tb(0xA9A9, "_SetResInfo", 10, 0)),
    y(tb(0xA821, "_MaxSizeRsrc", 4, 4)),
    y(tb(0xA917, "_GetWRefCon", 4, 4)),
    y(tb(0xA918, "_SetWRefCon", 8, 0)),
    y(tb(0xA999, "_UpdateResFile", 2, 0)),
    y(tb(0xA9AA, "_ChangedResource", 4, 0)),
    y(tb(0xA9B0, "_WriteResource", 4, 0)),
    y(tb(0xA994, "_CurResFile", 0, 2)),
    y(tb(0xA997, "_OpenResFile", 4, 2)),
    y(tb(0xA998, "_UseResFile", 2, 0)),
    y(tb(0xA99A, "_CloseResFile", 2, 0)),
    // QuickDraw's rectangles (`quickdraw::rect`).
    y(tb(0xA8A6, "_EqualRect", 8, 2)),
    y(tb(0xA8AC, "_Pt2Rect", 12, 0)),
    y(tb(0xA8A7, "_SetRect", 12, 0)),
    y(tb(0xA8A8, "_OffsetRect", 8, 0)),
    y(tb(0xA8A9, "_InsetRect", 8, 0)),
    y(tb(0xA8AA, "_SectRect", 12, 2)),
    y(tb(0xA8AB, "_UnionRect", 12, 0)),
    y(tb(0xA8AD, "_PtInRect", 8, 2)),
    y(tb(0xA8AE, "_EmptyRect", 4, 2)),
    y(tb(0xA94E, "_PinRect", 8, 4)),
    y(tb(0xA94F, "_DeltaPoint", 8, 4)),
    // QuickDraw's drawing (`quickdraw::shapes`).
    y(tb(0xA875, "_SetPortBits", 4, 0)),
    y(tb(0xA876, "_PortSize", 4, 0)),
    y(tb(0xA878, "_SetOrigin", 4, 0)),
    y(tb(0xA879, "_SetClip", 4, 0)),
    y(tb(0xA87A, "_GetClip", 4, 0)),
    y(tb(0xA87B, "_ClipRect", 4, 0)),
    y(tb(0xA870, "_LocalToGlobal", 4, 0)),
    y(tb(0xA871, "_GlobalToLocal", 4, 0)),
    y(tb(0xA862, "_ForeColor", 4, 0)),
    y(tb(0xA863, "_BackColor", 4, 0)),
    y(tb(0xA898, "_GetPenState", 4, 0)),
    y(tb(0xA899, "_SetPenState", 4, 0)),
    y(tb(0xA87C, "_BackPat", 4, 0)),
    y(tb(0xA891, "_LineTo", 4, 0)),
    y(tb(0xA892, "_Line", 4, 0)),
    y(tb(0xA893, "_MoveTo", 4, 0)),
    y(tb(0xA894, "_Move", 4, 0)),
    y(tb(0xA896, "_HidePen", 0, 0)),
    y(tb(0xA897, "_ShowPen", 0, 0)),
    y(tb(0xA89A, "_GetPen", 4, 0)),
    y(tb(0xA89B, "_PenSize", 4, 0)),
    y(tb(0xA89C, "_PenMode", 2, 0)),
    y(tb(0xA89D, "_PenPat", 4, 0)),
    y(tb(0xA89E, "_PenNormal", 0, 0)),
    y(tb(0xA8A0, "_StdRect", 6, 0)),
    y(tb(0xA8A1, "_FrameRect", 4, 0)),
    y(tb(0xA8A2, "_PaintRect", 4, 0)),
    y(tb(0xA8A3, "_EraseRect", 4, 0)),
    y(tb(0xA8A4, "_InverRect", 4, 0)),
    y(tb(0xA8A5, "_FillRect", 8, 0)),
    y(tb(0xA8AF, "_StdRRect", 10, 0)),
    y(tb(0xA8B0, "_FrameRoundRect", 8, 0)),
    y(tb(0xA8B1, "_PaintRoundRect", 8, 0)),
    y(tb(0xA8B2, "_EraseRoundRect", 8, 0)),
    y(tb(0xA8B3, "_InverRoundRect", 8, 0)),
    y(tb(0xA8B4, "_FillRoundRect", 12, 0)),
    y(tb(0xA8B6, "_StdOval", 6, 0)),
    y(tb(0xA8B7, "_FrameOval", 4, 0)),
    y(tb(0xA8B8, "_PaintOval", 4, 0)),
    y(tb(0xA8B9, "_EraseOval", 4, 0)),
    y(tb(0xA8BA, "_InvertOval", 4, 0)),
    y(tb(0xA8BB, "_FillOval", 8, 0)),
    y(tb(0xA8C6, "_FramePoly", 4, 0)),
    y(tb(0xA8BC, "_SlopeFromAngle", 2, 4)),
    y(tb(0xA8C4, "_AngleFromSlope", 4, 2)),
    y(tb(0xA838, "_CalcMask", 16, 0)),
    y(tb(0xA8EB, "_StdBits", 18, 0)),
    y(tb(0xA839, "_SeedFill", 20, 0)),
    y(tb(0xA8C7, "_PaintPoly", 4, 0)),
    y(tb(0xA8C8, "_ErasePoly", 4, 0)),
    y(tb(0xA8C9, "_InvertPoly", 4, 0)),
    y(tb(0xA8CA, "_FillPoly", 8, 0)),
    y(tb(0xA8CB, "_OpenPoly", 0, 4)),
    y(tb(0xA8CC, "_ClosePoly", 0, 0)),
    y(tb(0xA8CD, "_KillPoly", 4, 0)),
    y(tb(0xA8CE, "_OffsetPoly", 8, 0)),
    y(tb(0xA8D1, "_StdRgn", 6, 0)),
    y(tb(0xA8D2, "_FrameRgn", 4, 0)),
    y(tb(0xA8D3, "_PaintRgn", 4, 0)),
    y(tb(0xA8D4, "_EraseRgn", 4, 0)),
    y(tb(0xA8D5, "_InverRgn", 4, 0)),
    y(tb(0xA8D6, "_FillRgn", 8, 0)),
    // QuickDraw's ports.
    y(tb(0xA86D, "_InitPort", 4, 0)),
    y(tb(0xA86F, "_OpenPort", 4, 0)),
    y(tb(0xA87D, "_ClosePort", 4, 0)),
    y(tb(0xA8EF, "_ScrollRect", 12, 0)),
    y(tb(0xA873, "_SetPort", 4, 0)),
    y(tb(0xA874, "_GetPort", 4, 0)),
    // QuickDraw's regions (`quickdraw::region`).
    y(tb(0xA8D8, "_NewRgn", 0, 4)),
    y(tb(0xA8D9, "_DisposeRgn", 4, 0)),
    y(tb(0xA8DA, "_OpenRgn", 0, 0)),
    y(tb(0xA8DB, "_CloseRgn", 4, 0)),
    y(tb(0xA8DC, "_CopyRgn", 8, 0)),
    y(tb(0xA8DD, "_SetEmptyRgn", 4, 0)),
    y(tb(0xA8DE, "_SetRectRgn", 12, 0)),
    y(tb(0xA8DF, "_RectRgn", 8, 0)),
    y(tb(0xA8E0, "_OffsetRgn", 8, 0)),
    y(tb(0xA8E1, "_InsetRgn", 8, 0)),
    y(tb(0xA8E2, "_EmptyRgn", 4, 2)),
    y(tb(0xA8E3, "_EqualRgn", 8, 2)),
    y(tb(0xA8E4, "_SectRgn", 12, 0)),
    y(tb(0xA8E5, "_UnionRgn", 12, 0)),
    y(tb(0xA8E6, "_DiffRgn", 12, 0)),
    y(tb(0xA8E7, "_XorRgn", 12, 0)),
    y(tb(0xA8E8, "_PtInRgn", 8, 2)),
    y(tb(0xA8E9, "_RectInRgn", 8, 2)),
    // QuickDraw's text (`managers::text`).
    y(tb(0xA883, "_DrawChar", 2, 0)),
    y(tb(0xA884, "_DrawString", 4, 0)),
    y(tb(0xA885, "_DrawText", 8, 0)),
    y(tb(0xA886, "_TextWidth", 8, 2)),
    y(tb(0xA887, "_TextFont", 2, 0)),
    y(tb(0xA888, "_TextFace", 2, 0)),
    y(tb(0xA889, "_TextMode", 2, 0)),
    y(tb(0xA88A, "_TextSize", 2, 0)),
    y(tb(0xA88B, "_GetFontInfo", 4, 0)),
    y(tb(0xA88C, "_StringWidth", 4, 2)),
    y(tb(0xA88D, "_CharWidth", 2, 2)),
    y(tb(0xA88E, "_SpaceExtra", 4, 0)),
    // QuickDraw's bit transfer.
    y(tb(0xA8EC, "_CopyBits", 22, 0)),
    // Starting up and leaving.
    y(tb(0xA86E, "_InitGraf", 4, 0)),
    tb(0xA8FE, "_InitFonts", 0, 0),
    y(tb(0xA912, "_InitWindows", 0, 0)),
    // The Window Manager.
    y(tb(0xA910, "_GetWMgrPort", 4, 0)),
    y(tb(0xA913, "_NewWindow", 26, 4)),
    y(tb(0xA914, "_DisposeWindow", 4, 0)),
    y(tb(0xA92D, "_CloseWindow", 4, 0)),
    y(tb(0xA91C, "_HiliteWindow", 6, 0)),
    y(tb(0xA91F, "_SelectWindow", 4, 0)),
    y(tb(0xA924, "_FrontWindow", 0, 4)),
    y(tb(0xA904, "_DrawGrowIcon", 4, 0)),
    y(tb(0xA915, "_ShowWindow", 4, 0)),
    y(tb(0xA916, "_HideWindow", 4, 0)),
    y(tb(0xA919, "_GetWTitle", 8, 0)),
    y(tb(0xA91A, "_SetWTitle", 8, 0)),
    y(tb(0xA91B, "_MoveWindow", 10, 0)),
    y(tb(0xA91D, "_SizeWindow", 10, 0)),
    y(tb(0xA90B, "_ClipAbove", 4, 0)),
    y(tb(0xA909, "_CalcVis", 4, 0)),
    y(tb(0xA90A, "_CalcVBehind", 8, 0)),
    y(tb(0xA90C, "_PaintOne", 8, 0)),
    y(tb(0xA90D, "_PaintBehind", 8, 0)),
    y(tb(0xA90E, "_SaveOld", 4, 0)),
    y(tb(0xA90F, "_DrawNew", 6, 0)),
    y(tb(0xA920, "_BringToFront", 4, 0)),
    y(tb(0xA9BD, "_GetNewWindow", 10, 4)),
    y(tb(0xA92C, "_FindWindow", 8, 2)),
    y(tb(0xA922, "_BeginUpdate", 4, 0)),
    y(tb(0xA923, "_EndUpdate", 4, 0)),
    y(tb(0xA927, "_InvalRgn", 4, 0)),
    y(tb(0xA928, "_InvalRect", 4, 0)),
    y(tb(0xA929, "_ValidRgn", 4, 0)),
    y(tb(0xA92A, "_ValidRect", 4, 0)),
    // The Menu Manager.
    y(tb(0xA930, "_InitMenus", 0, 0)),
    y(tb(0xA9BF, "_GetMenu", 2, 4)),
    y(tb(0xA931, "_NewMenu", 6, 4)),
    y(tb(0xA932, "_DisposeMenu", 4, 0)),
    y(tb(0xA933, "_AppendMenu", 8, 0)),
    y(tb(0xA934, "_ClearMenuBar", 0, 0)),
    y(tb(0xA935, "_InsertMenu", 6, 0)),
    y(tb(0xA936, "_DeleteMenu", 2, 0)),
    y(tb(0xA937, "_DrawMenuBar", 0, 0)),
    y(tb(0xA938, "_HiliteMenu", 2, 0)),
    y(tb(0xA939, "_EnableItem", 6, 0)),
    y(tb(0xA93A, "_DisableItem", 6, 0)),
    y(tb(0xA93D, "_MenuSelect", 4, 4)),
    y(tb(0xA93E, "_MenuKey", 2, 4)),
    y(tb(0xA941, "_GetItemStyle", 10, 0)),
    y(tb(0xA942, "_SetItemStyle", 8, 0)),
    y(tb(0xA93F, "_GetItemIcon", 10, 0)),
    y(tb(0xA943, "_GetItemMark", 10, 0)),
    y(tb(0xA944, "_SetItemMark", 8, 0)),
    y(tb(0xA945, "_CheckItem", 8, 0)),
    y(tb(0xA946, "_GetItem", 10, 0)),
    y(tb(0xA947, "_SetItem", 10, 0)),
    y(tb(0xA948, "_CalcMenuSize", 4, 0)),
    y(tb(0xA949, "_GetMHandle", 2, 4)),
    y(tb(0xA94D, "_AddResMenu", 8, 0)),
    y(tb(0xA950, "_CountMItems", 4, 2)),
    y(tb(0xA9B8, "_GetPattern", 2, 4)),
    // TextEdit.
    y(tb(0xA9CE, "_TextBox", 14, 0)),
    y(tb(0xA9CD, "_TEDispose", 4, 0)),
    y(tb(0xA9CF, "_TESetText", 12, 0)),
    y(tb(0xA9D0, "_TECalText", 4, 0)),
    y(tb(0xA9D2, "_TENew", 8, 4)),
    y(tb(0xA9CB, "_TEGetText", 4, 4)),
    y(tb(0xA9D1, "_TESetSelect", 12, 0)),
    y(tb(0xA9D3, "_TEUpdate", 8, 0)),
    y(tb(0xA9D8, "_TEActivate", 4, 0)),
    y(tb(0xA9D9, "_TEDeactivate", 4, 0)),
    y(tb(0xA9DA, "_TEIdle", 4, 0)),
    y(tb(0xA9DF, "_TESetJust", 6, 0)),
    y(tb(0xA9D7, "_TEDelete", 4, 0)),
    y(tb(0xA9DC, "_TEKey", 6, 0)),
    y(tb(0xA9DE, "_TEInsert", 12, 0)),
    // The Dialog Manager.
    y(tb(0xA97C, "_GetNewDialog", 10, 4)),
    y(tb(0xA97E, "_SelIText", 10, 0)),
    y(tb(0xA981, "_DrawDialog", 4, 0)),
    y(tb(0xA982, "_CloseDialog", 4, 0)),
    y(tb(0xA984, "_FindDItem", 8, 2)),
    y(tb(0xA983, "_DisposDialog", 4, 0)),
    y(tb(0xA985, "_Alert", 6, 2)),
    y(tb(0xA986, "_StopAlert", 6, 2)),
    y(tb(0xA987, "_NoteAlert", 6, 2)),
    y(tb(0xA988, "_CautionAlert", 6, 2)),
    y(tb(0xA98B, "_ParamText", 16, 0)),
    y(tb(0xA98C, "_ErrorSound", 4, 0)),
    y(tb(0xA97D, "_NewDialog", 30, 4)),
    y(tb(0xA99C, "_CountResources", 4, 2)),
    y(tb(0xA995, "_InitResources", 0, 2)),
    y(tb(0xA99D, "_GetIndResource", 6, 4)),
    y(tb(0xA99E, "_CountTypes", 0, 2)),
    y(tb(0xA99F, "_GetIndType", 6, 0)),
    y(tb(0xA80D, "_Count1Resources", 4, 2)),
    y(tb(0xA80E, "_Get1IndResource", 6, 4)),
    y(tb(0xA80F, "_Get1IndType", 6, 0)),
    y(tb(0xA81C, "_Count1Types", 0, 2)),
    y(tb(0xA979, "_CouldDialog", 2, 0)),
    y(tb(0xA97A, "_FreeDialog", 2, 0)),
    y(tb(0xA989, "_CouldAlert", 2, 0)),
    y(tb(0xA98A, "_FreeAlert", 2, 0)),
    y(tb(0xA952, "_DelMenuItem", 6, 0)),
    y(tb(0xA83A, "_ZoomWindow", 8, 0)),
    y(tb(0xA953, "_UpdtControl", 8, 0)),
    y(tb(0xA978, "_UpdtDialog", 8, 0)),
    y(tb(0xA9E5, "_InitPack", 2, 0)),
    y(tb(0xA9E6, "_InitAllPacks", 0, 0)),
    y(tb(0xA9E0, "_Munger", 24, 4)),
    y(tb(0xA827, "_HideDItem", 6, 0)),
    y(tb(0xA828, "_ShowDItem", 6, 0)),
    y(tb(0xA98D, "_GetDItem", 18, 0)),
    y(tb(0xA98E, "_SetDItem", 16, 0)),
    y(tb(0xA98F, "_SetIText", 8, 0)),
    y(tb(0xA990, "_GetIText", 8, 0)),
    y(tb(0xA991, "_ModalDialog", 8, 0)),
    y(tb(0xA94B, "_PlotIcon", 8, 0)),
    y(tb(0xA9BB, "_GetIcon", 2, 4)),
    // The Control Manager.
    y(tb(0xA954, "_NewControl", 26, 4)),
    y(tb(0xA955, "_DisposeControl", 4, 0)),
    y(tb(0xA956, "_KillControls", 4, 0)),
    y(tb(0xA957, "_ShowControl", 4, 0)),
    y(tb(0xA958, "_HideControl", 4, 0)),
    y(tb(0xA959, "_MoveControl", 8, 0)),
    y(tb(0xA95A, "_GetCRefCon", 4, 4)),
    y(tb(0xA95B, "_SetCRefCon", 8, 0)),
    y(tb(0xA95C, "_SizeControl", 8, 0)),
    y(tb(0xA95D, "_HiliteControl", 6, 0)),
    y(tb(0xA95E, "_GetCTitle", 8, 0)),
    y(tb(0xA95F, "_SetCTitle", 8, 0)),
    y(tb(0xA960, "_GetCtlValue", 4, 2)),
    y(tb(0xA961, "_GetCtlMin", 4, 2)),
    y(tb(0xA962, "_GetCtlMax", 4, 2)),
    y(tb(0xA963, "_SetCtlValue", 6, 0)),
    y(tb(0xA964, "_SetCtlMin", 6, 0)),
    y(tb(0xA965, "_SetCtlMax", 6, 0)),
    y(tb(0xA966, "_TestControl", 8, 2)),
    y(tb(0xA968, "_TrackControl", 12, 2)),
    y(tb(0xA969, "_DrawControls", 4, 0)),
    y(tb(0xA96A, "_GetCtlAction", 4, 4)),
    y(tb(0xA96B, "_SetCtlAction", 8, 0)),
    y(tb(0xA96C, "_FindControl", 12, 2)),
    y(tb(0xA96D, "_Draw1Control", 4, 0)),
    // The OS's queues, by registers.
    y(sel(0xA96E, "_Dequeue")),
    y(sel(0xA96F, "_Enqueue")),
    // The Event Manager.
    y(tb(0xA970, "_GetNextEvent", 6, 2)),
    y(tb(0xA8B5, "_ScriptUtil", 4, 0)),
    y(sel(0xA815, "_SCSIDispatch")),
    y(tb(0xA91E, "_TrackGoAway", 8, 2)),
    y(tb(0xA905, "_DragGrayRgn", 22, 4)),
    y(tb(0xA925, "_DragWindow", 12, 0)),
    y(tb(0xA980, "_DialogSelect", 12, 2)),
    y(tb(0xA97F, "_IsDialogEvent", 4, 2)),
    y(tb(0xA9C8, "_SysBeep", 2, 0)),
    y(tb(0xA9C0, "_GetNewMBar", 2, 4)),
    y(tb(0xA9BE, "_GetNewControl", 6, 4)),
    y(tb(0xA903, "_SetFontLock", 2, 0)),
    y(tb(0xA834, "_SetFScaleDisable", 2, 0)),
    y(tb(0xA814, "_SetFractEnable", 2, 0)),
    y(tb(0xA908, "_ShowHide", 6, 0)),
    y(tb(0xA809, "_GetCVariant", 4, 2)),
    y(tb(0xA80A, "_GetWVariant", 4, 2)),
    y(tb(0xA906, "_NewString", 4, 4)),
    y(tb(0xA907, "_SetString", 8, 0)),
    y(tb(0xA826, "_InsMenuItem", 10, 0)),
    y(tb(0xA801, "_SndDisposeChannel", 6, 2)),
    y(tb(0xA802, "_SndAddModifier", 14, 2)),
    y(tb(0xA803, "_SndDoCommand", 10, 2)),
    y(tb(0xA804, "_SndDoImmediate", 8, 2)),
    y(tb(0xA805, "_SndPlay", 10, 2)),
    y(tb(0xA806, "_SndControl", 6, 2)),
    y(sel(0xA800, "_SoundDispatch")),
    // FlushEvents' own code, at the Toolbox's $032 as at the OS's: what
    // Color QuickDraw's GetGDevice ($AA32) wraps to on a Plus.
    y(sel(0xA832, "_FlushEvents")),
    y(tb(0xA818, "_FixATan2", 8, 4)),
    y(tb(0xA84A, "_FracMul", 8, 4)),
    y(tb(0xA84B, "_FracDiv", 8, 4)),
    y(tb(0xA84D, "_FixDiv", 8, 4)),
    y(tb(0xA843, "_Fix2X", 4, 4)),
    y(tb(0xA844, "_X2Fix", 4, 4)),
    y(tb(0xA845, "_Frac2X", 4, 4)),
    y(tb(0xA846, "_X2Frac", 4, 4)),
    y(tb(0xA807, "_SndNewChannel", 14, 2)),
    y(tb(0xA84E, "_GetItemCmd", 10, 0)),
    y(tb(0xA84F, "_SetItemCmd", 8, 0)),
    y(tb(0xA813, "_TEAutoView", 6, 0)),
    y(tb(0xA902, "_RealFont", 4, 2)),
    y(tb(0xA901, "_FMSwapFont", 4, 4)),
    y(tb(0xA900, "_GetFNum", 8, 0)),
    y(tb(0xA8FF, "_GetFontName", 6, 0)),
    y(tb(0xA877, "_MovePortTo", 4, 0)),
    y(tb(0xA861, "_Random", 0, 2)),
    y(tb(0xA8EA, "_SetStdProcs", 4, 0)),
    y(tb(0xA93B, "_GetMenuBar", 0, 4)),
    y(tb(0xA93C, "_SetMenuBar", 4, 0)),
    y(tb(0xA9B2, "_SystemEvent", 4, 2)),
    y(tb(0xA9B3, "_SystemClick", 8, 0)),
    y(tb(0xA9B4, "_SystemTask", 0, 0)),
    y(tb(0xA9B5, "_SystemMenu", 4, 0)),
    y(tb(0xA9B6, "_OpenDeskAcc", 4, 2)),
    y(tb(0xA9B7, "_CloseDeskAcc", 2, 0)),
    y(tb(0xA9C2, "_SystemEdit", 2, 2)),
    y(tb(0xA860, "_WaitNextEvent", 14, 2)),
    y(tb(0xA971, "_EventAvail", 6, 2)),
    y(os(0xA02F, "_PostEvent")),
    y(os(0xA03B, "_Delay")),
    y(os(0xA090, "_SysEnvirons")),
    y(tb(0xA972, "_GetMouse", 4, 0)),
    y(tb(0xA973, "_StillDown", 0, 2)),
    y(tb(0xA974, "_Button", 0, 2)),
    y(tb(0xA975, "_TickCount", 0, 4)),
    y(tb(0xA976, "_GetKeys", 4, 0)),
    y(tb(0xA977, "_WaitMouseUp", 0, 2)),
    y(os(0xA032, "_FlushEvents")),
    y(tb(0xA9CC, "_TEInit", 0, 0)),
    y(tb(0xA97B, "_InitDialogs", 4, 0)),
    y(tb(0xA850, "_InitCursor", 0, 0)),
    y(tb(0xA851, "_SetCursor", 4, 0)),
    // The cursor (`devices`).
    y(tb(0xA852, "_HideCursor", 0, 0)),
    y(tb(0xA853, "_ShowCursor", 0, 0)),
    y(tb(0xA855, "_ShieldCursor", 8, 0)),
    y(tb(0xA856, "_ObscureCursor", 0, 0)),
    y(tb(0xA9B9, "_GetCursor", 2, 4)),
    y(tb(0xA9F0, "_LoadSeg", 2, 0)),
    // The Printing Manager: its selector and arguments popped by the
    // function itself (`managers::print`).
    y(tb(0xA8FD, "_PrGlue", 0, 0)),
    // The Toolbox Utilities.
    y(tb(0xA858, "_BitAnd", 8, 4)),
    y(tb(0xA859, "_BitXor", 8, 4)),
    y(tb(0xA85A, "_BitNot", 4, 4)),
    y(tb(0xA85B, "_BitOr", 8, 4)),
    y(tb(0xA85C, "_BitShift", 6, 4)),
    y(tb(0xA85D, "_BitTst", 8, 2)),
    y(tb(0xA85E, "_BitSet", 8, 0)),
    y(tb(0xA85F, "_BitClr", 8, 0)),
    y(tb(0xA86A, "_HiWord", 4, 2)),
    y(tb(0xA86B, "_LoWord", 4, 2)),
    // By registers, though Toolbox traps: nothing on the stack.
    y(tb(0xA9E1, "_HandToHand", 0, 0)),
    y(tb(0xA9E2, "_PtrToXHand", 0, 0)),
    y(tb(0xA9E3, "_PtrToHand", 0, 0)),
    y(tb(0xA9E4, "_HandAndHand", 0, 0)),
    y(tb(0xA9EF, "_PtrAndHand", 0, 0)),
    // The Package Manager: each `_Pack` a jump into its `PACK`, taken
    // before the dispatch (`managers::package`).
    y(tb(0xA9E7, "_Pack0", 0, 0)),
    y(tb(0xA9E8, "_Pack1", 0, 0)),
    y(tb(0xA9E9, "_Pack2", 0, 0)),
    y(tb(0xA9EA, "_Pack3", 0, 0)),
    y(tb(0xA9EB, "_Pack4", 0, 0)),
    y(tb(0xA9EC, "_Pack5", 0, 0)),
    y(tb(0xA9ED, "_Pack6", 0, 0)),
    y(tb(0xA9EE, "_Pack7", 0, 0)),
    // The Scrap Manager.
    y(tb(0xA9F9, "_InfoScrap", 0, 4)),
    y(tb(0xA9FA, "_UnloadScrap", 0, 4)),
    y(tb(0xA9FB, "_LoadScrap", 0, 4)),
    y(tb(0xA9FC, "_ZeroScrap", 0, 4)),
    y(tb(0xA9FD, "_GetScrap", 12, 4)),
    y(tb(0xA9F2, "_Launch", 0, 0)),
    y(tb(0xA9F4, "_ExitToShell", 0, 0)),
    y(tb(0xA9F1, "_UnloadSeg", 4, 0)),
    y(tb(0xA9C9, "_SysError", 0, 0)),
    y(tb(0xA9F5, "_GetAppParms", 12, 0)),
    y(tb(0xA895, "_ShutDown", 2, 0)),
    y(tb(0xA89F, "_Unimplemented", 0, 0)),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_both_kinds() {
        assert_eq!(
            Trap::decode(0xA8AA),
            Some(Trap::Toolbox {
                number: 0xAA,
                auto_pop: false
            })
        );
        assert_eq!(
            Trap::decode(0xACAA),
            Some(Trap::Toolbox {
                number: 0xAA,
                auto_pop: true
            })
        );
        // _NewHandle,SYS,CLEAR answers in A0.
        assert_eq!(
            Trap::decode(0xA722),
            Some(Trap::Os {
                number: 0x22,
                flags: 3,
                keeps_a0: false
            })
        );
        assert_eq!(
            Trap::decode(0xA003),
            Some(Trap::Os {
                number: 3,
                flags: 0,
                keeps_a0: true
            })
        );
        assert_eq!(Trap::decode(0x4E75), None);
    }

    #[test]
    fn the_table_names_each_word_once() {
        for (i, a) in KEPT.iter().enumerate() {
            assert!(
                Trap::decode(a.word).is_some(),
                "{} is not a trap word",
                a.name
            );
            assert!(
                KEPT[i + 1..].iter().all(|b| b.word != a.word),
                "{} kept twice",
                a.name
            );
        }
    }
}
