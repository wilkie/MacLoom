//! The Package Manager: `_Pack0` to `_Pack15`, each a jump into a `PACK`
//! resource -- the System's code, run as guest code: Standard File (3),
//! the List Manager (0), the International Utilities (6), the
//! Binary-Decimal conversions (7), and the rest [documented: Inside
//! Macintosh I, "The Package Manager"].
//!
//! As the ROM's dispatcher does: the package's handle is taken from
//! `AppPacks` ($AB8, packages 0 to 7) or loaded as its resource, locked, and
//! jumped into at its start, which reads its own selector from the stack. A
//! plain call has its return address pushed, as any trap's; an auto-pop
//! call leaves the caller's on the stack, and the package returns straight
//! to it.

use crate::mac::{Mac, Stop};
use crate::managers::memory::LOCKED;

/// `AppPacks`: the handles of packages 0 to 7; and of 8 to 15
/// [read out: $416FD6].
const APP_PACKS: u32 = 0xAB8;
const APP_PACKS_HIGH: u32 = 0xBC8;

impl Mac {
    /// What making the application's zone does before the program's map
    /// is read: the System's two `proc` resources asked for, then
    /// `InitAllPacks` -- each package's handle, 0 to 15, its data not read
    /// -- each an empty handle in the zone [read out: $40FF2E, $416FB2;
    /// measured: `compact`'s RAM, seven nil master pointers at the top of
    /// the first block, the `proc`s' first]. Packages 4, 5 and 7 are the
    /// ROM's on a Plus, which MacLoom answers itself (`enter`): their
    /// places left nought.
    pub(crate) fn init_all_packs(&mut self) {
        for id in [-16497, -16498] {
            self.system_resource_unread(*b"proc", id);
        }
        for pack in 0..16u32 {
            let h = if matches!(pack, 4 | 5 | 7) {
                0
            } else {
                self.system_resource_unread(*b"PACK", pack as i16)
                    .unwrap_or(0)
            };
            let slot = if pack < 8 {
                APP_PACKS + 4 * pack
            } else {
                APP_PACKS_HIGH + 4 * (pack - 8)
            };
            self.set_long(slot, h);
        }
    }
}

/// The package a Toolbox trap number is, if it is one.
pub fn number(trap: u16) -> Option<i16> {
    match trap {
        0x1E7..=0x1EE => Some(trap as i16 - 0x1E7),
        0x016 => Some(8),
        0x02B..=0x031 => Some(trap as i16 - 0x02B + 9),
        _ => None,
    }
}

/// The package entered.
pub fn enter(mac: &mut Mac, pack: i16, after: u32, auto_pop: bool) -> Result<(), Stop> {
    // SANE, which a Plus keeps in its ROM, not its System file: MacLoom's
    // own, where no `PACK 4` is loaded (`managers::sane`).
    if pack == 4 && mac.long(APP_PACKS + 16) == 0 && mac.resource(*b"PACK", 4).is_none() {
        mac.calls.push(0xA9EB);
        return crate::managers::sane::fp68k(mac, after, auto_pop);
    }
    // The elementary functions, the same (`managers::sane::elems68k`).
    if pack == 5 && mac.long(APP_PACKS + 20) == 0 && mac.resource(*b"PACK", 5).is_none() {
        mac.calls.push(0xA9EC);
        return crate::managers::sane::elems68k(mac, after, auto_pop);
    }
    // The Binary-Decimal Conversion Package, the same (`managers::numbers`).
    if pack == 7 && mac.long(APP_PACKS + 28) == 0 && mac.resource(*b"PACK", 7).is_none() {
        mac.calls.push(0xA9EE);
        return crate::managers::numbers::pack7(mac, after, auto_pop);
    }
    let cached = if (0..8).contains(&pack) {
        mac.long(APP_PACKS + 4 * pack as u32)
    } else {
        0
    };
    let handle = if cached != 0 && mac.deref(cached) != 0 {
        cached
    } else {
        // A package the Plus keeps in its ROM (4, 5, 7) MacLoom must answer
        // itself; one the System has not is the System Error Handler's,
        // error 17 and its number -- PACK 8's 25 reads "out of memory"
        // [observed: Slippy's alert, the same as the Mac's].
        let Some(h) = mac.resource(*b"PACK", pack) else {
            if matches!(pack, 4 | 5 | 7) {
                return Err(Stop::Unsupported(format!("no PACK {pack}")));
            }
            return Err(mac.system_error(17 + pack));
        };
        if (0..8).contains(&pack) {
            mac.set_long(APP_PACKS + 4 * pack as u32, h);
        }
        h
    };
    let flags = mac.byte(handle) | LOCKED;
    mac.set_byte(handle, flags);
    mac.calls.push(0xA9E7);
    if !auto_pop {
        mac.push_long(after);
    }
    mac.cpu.registers.pc = mac.deref(handle);
    Ok(())
}

/// The dispatch's entry for a `_Pack` trap: never reached, as the trap is
/// taken before the dispatch (`Mac::trap`); here so that `KEPT` and the
/// dispatch agree.
pub fn taken_before(
    _mac: &mut Mac,
    _args: &mut crate::dispatch::Args,
) -> Result<crate::dispatch::Answer, Stop> {
    Err(Stop::Unsupported(
        "a _Pack trap reached the dispatch".into(),
    ))
}

/// `InitPack(packID)` (`$A9E5`) and `InitAllPacks` (`$A9E6`): a package, or
/// each, made ready before its first call [documented: Inside Macintosh
/// I-484]. MacLoom finds a package's resource at its call: nothing to do.
pub fn init_pack(
    mac: &mut Mac,
    args: &mut crate::dispatch::Args,
) -> Result<crate::dispatch::Answer, Stop> {
    let _ = (mac, args);
    Ok(crate::dispatch::Answer::Nothing)
}
