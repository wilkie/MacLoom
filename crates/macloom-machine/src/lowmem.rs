//! The low-memory globals programs read and write directly, by address.
//!
//! The addresses are Inside Macintosh's, written from memory, and each is
//! confirmed by what the `lowmem` probe found there on a Mac Plus (4 MiB,
//! ROM v3) under System 6.0.8, as the probe's `main` began [measured]: the
//! value is given with each, and it is what its meaning predicts. The whole of
//! low memory, `$0000`-`$13FF`, is in `oracle/fixtures/lowmem.json`, twice:
//! as `main` begins and after the Toolbox is started. Only `Time` differs from
//! one recording to the next. A few are sized from the application itself --
//! `CurStackBase`, `ApplLimit`, `HeapEnd` -- and move with the probe's own
//! globals: their values are the `lowmem` probe's as it is built now.

/// The end of RAM: the first address past it.
/// Seen: `$00400000`, on a machine of 4 MiB. (Written first, from memory, as
/// the application stack's size: the value refuses that.)
pub const MEM_TOP: u32 = 0x108;
/// The current heap zone.
/// Seen: `$00023A4C`, the application heap.
pub const THE_ZONE: u32 = 0x118;
/// The last Memory Manager error, a word.
/// Seen: `$0000`.
pub const MEM_ERR: u32 = 0x220;
/// Ticks since the system started, sixtieths of a second, a long.
/// Seen: `$0000031B` as `main` begins, `$00000345` after the Toolbox is
/// started: the emulated machine's own count, the same every recording.
pub const TICKS: u32 = 0x16A;
/// Seconds since midnight, 1 January 1904, a long.
/// Not recorded: it is set from the clock chip, which MAME sets from the
/// host's clock, and it is the one global that differs between recordings.
pub const TIME: u32 = 0x20C;
/// The System heap zone.
/// Seen: `$00001400`: the System heap begins where low memory ends.
pub const SYS_ZONE: u32 = 0x2A6;
/// The application heap zone.
/// Seen: `$00023A4C`.
pub const APPL_ZONE: u32 = 0x2AA;
/// Where the ROM is.
/// Seen: `$00400000`.
pub const ROM_BASE: u32 = 0x2AE;
/// The ROM's version: `$FFFF` on a 64K ROM, `$7FFF` on a 128K ROM or later.
/// Seen: `$7FFF`.
pub const ROM85: u32 = 0x28E;
/// The screen's first byte.
/// Seen: `$003FA700`.
pub const SCRN_BASE: u32 = 0x824;
/// The current A5: the application's globals and jump table.
/// Seen: `$003FA6C8`.
pub const CURRENT_A5: u32 = 0x904;
/// The running application's name, a Pascal string of up to 31 bytes.
/// Seen: "Probe".
pub const CUR_AP_NAME: u32 = 0x910;
/// The first window in the window list.
/// Seen: `$FFFFFFFF` before `InitWindows`, not nil; `0` after.
pub const WINDOW_LIST: u32 = 0x9D6;
/// The menu bar's list of menus, a handle.
/// Seen: `0` before `InitMenus`; a handle after.
pub const MENU_LIST: u32 = 0xA1C;
/// The first resource map open.
/// Seen: `$00023B68`: the probe's own map.
pub const TOP_MAP_HNDL: u32 = 0xA50;
/// The current resource file's reference number, a word.
/// Seen: `$011C`: the probe's resource file.
pub const CUR_MAP: u32 = 0xA5A;
/// The last Resource Manager error, a word.
/// Seen: `$0000`.
pub const RES_ERR: u32 = 0xA60;
/// `HWCfgFlags`: the hardware's bits -- 15, a SCSI port; 14, the clock
/// chip.
pub const HW_CFG_FLAGS: u32 = 0xB22;
/// TextEdit's hooks: `TEDoText`, its drawing, measuring and hit-testing,
/// and `TERecal`, its line breaking. -1 from the boot until `TEInit`.
pub const TE_DO_TEXT: u32 = 0xA70;
pub const TE_RECAL: u32 = 0xA74;
/// The application's stack base. Seen: `$003F7748`, below the probe's
/// globals.
pub const CUR_STACK_BASE: u32 = 0x908;
/// The top of the application's memory, below the screen. Seen: `$003FA700`.
pub const BUF_PTR: u32 = 0x10C;
/// The end of the application heap. Seen: `$00028640`, for the probe's
/// size.
pub const HEAP_END: u32 = 0x114;
/// How far the application heap may grow. Seen: `$003F5748`, 8 KiB below
/// `CurStackBase`.
pub const APPL_LIMIT: u32 = 0x130;
/// The System file's resource reference number, a word. Seen: `$0002`.
pub const SYS_MAP: u32 = 0xA58;
/// The shell's name, a Pascal string: the boot blocks' `bbShellName`.
/// Seen: "Probe", as the oracle's disk names it.
pub const FINDER_NAME: u32 = 0x2E0;
/// The Window Manager's port, a pointer [documented]: `InitWindows` opens it.
pub const WMGR_PORT: u32 = 0x9DE;
/// Constants the ROM puts in low memory for code to use as operands
/// [measured: `lowmem`]: `OneOne`, a Point (1, 1), and `MinusOne`, a long of
/// -1. The System's `WDEF`s inset frames by them.
pub const ONE_ONE: u32 = 0xA02;
pub const MINUS_ONE: u32 = 0xA06;
/// Twelve bytes kept for the application's own use [documented]. The
/// oracle's probes tell of their records there (`oracle/probes/probe.h`).
pub const APPL_SCRATCH: u32 = 0xA78;
