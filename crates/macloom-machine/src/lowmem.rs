//! The low-memory globals programs read and write directly, by address.
//!
//! These are Inside Macintosh's addresses ([documented]). Which ones the
//! system has set, and to what, after it boots and launches a program is the
//! `lowmem` probe's to record (`oracle/README.md`); until it has, every value
//! the engine puts here is unrecorded.

/// Size of the application's stack, from the System heap's top.
pub const MEM_TOP: u32 = 0x108;
/// The current heap zone.
pub const THE_ZONE: u32 = 0x118;
/// The last Memory Manager error, a word.
pub const MEM_ERR: u32 = 0x220;
/// Ticks since the system started, sixtieths of a second, a long.
pub const TICKS: u32 = 0x16A;
/// Seconds since midnight, 1 January 1904, a long.
pub const TIME: u32 = 0x20C;
/// The System heap zone.
pub const SYS_ZONE: u32 = 0x2A6;
/// The application heap zone.
pub const APPL_ZONE: u32 = 0x2AA;
/// Where the ROM is.
pub const ROM_BASE: u32 = 0x2AE;
/// The ROM's version: `$FFFF` on a 64K ROM, `$7FFF` on a 128K ROM or later.
pub const ROM85: u32 = 0x28E;
/// The screen's first byte.
pub const SCRN_BASE: u32 = 0x824;
/// The current A5: the application's globals and jump table.
pub const CURRENT_A5: u32 = 0x904;
/// The running application's name, a Pascal string of up to 31 bytes.
pub const CUR_AP_NAME: u32 = 0x910;
/// The first window in the window list.
pub const WINDOW_LIST: u32 = 0x9D6;
/// The menu bar's list of menus, a handle.
pub const MENU_LIST: u32 = 0xA1C;
/// The first resource map open.
pub const TOP_MAP_HNDL: u32 = 0xA50;
/// The current resource file's reference number, a word.
pub const CUR_MAP: u32 = 0xA5A;
/// The last Resource Manager error, a word.
pub const RES_ERR: u32 = 0xA60;
