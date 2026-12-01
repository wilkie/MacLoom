//! The machine a Mac program sees: its memory, big-endian, with the low-memory
//! globals at the bottom, and (to come) the heap zones and their handles, the
//! clock, and the volumes' files.

pub mod lowmem;
pub mod memory;

pub use memory::{Addressing, Memory};
