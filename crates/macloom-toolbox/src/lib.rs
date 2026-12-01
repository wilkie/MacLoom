//! The Macintosh itself, as MacLoom answers it: the trap dispatcher and, by
//! manager, the Toolbox and Operating System -- the Memory, Resource, File
//! and Segment managers, QuickDraw, and (to come) the Font, Window, Menu,
//! Control and Dialog managers, TextEdit, the Event Manager and the rest.
//! WinLoom's `winloom-win16` is its counterpart.

pub mod quickdraw;
pub mod traps;
