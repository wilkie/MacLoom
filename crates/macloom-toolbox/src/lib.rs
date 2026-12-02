//! The Macintosh itself, as MacLoom answers it: the trap dispatcher and, by
//! manager, the Toolbox and Operating System. WinLoom's `winloom-win16` is
//! its counterpart.

pub mod bus;
pub mod devices;
pub mod dispatch;
pub mod launch;
pub mod mac;
pub mod managers;
pub mod quickdraw;
pub mod survey;
pub mod traps;

pub use launch::{launch, launch_from_disk, launch_with};
pub use mac::{Mac, Stop};
