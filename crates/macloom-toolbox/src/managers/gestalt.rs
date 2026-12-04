//! `Gestalt` (`$A1AD`): what the machine is, by selector (D0), the answer
//! in A0 and the result in D0 [measured: `gestalt`, a Mac Plus under
//! System 6.0.8].
//!
//! The Plus's own answers: a Plus (`mach` 4), a 68000, no FPU or MMU, the
//! original QuickDraw, 4 MB, and System 6.0.8 saying it is 6.0.7 (`sysv`
//! $0607). A selector it does not know is `gestaltUndefSelectorErr`
//! (-5551), A0 left at a block of the System heap's, whatever it was
//! before: $6626 booted from the floppy, $7D70 from the hard disk
//! [measured: `gestalta0`, `gestalta0hd`]. A program that takes the
//! response as it comes reads that address's bits (Absynth's manual, for
//! `'os  '`).
//!
//! `a/ux` is known but answers `gestaltUnknownErr` (-5550), A0 nought --
//! A/UX not there [measured: `gestalt`]. Apple Personal Diagnostics takes
//! a response not nought for A/UX running, and refuses to run.
//!
//! Not as the Mac: `tabl` and `xttt`, the addresses of tables in its RAM
//! and ROM, which are not MacLoom's (a known gap, `gestalt:gestalt`).

use crate::mac::{Mac, Stop};

/// `gestaltUndefSelectorErr`.
const UNDEFINED: i16 = -5551;

/// `gestaltUnknownErr`.
const UNKNOWN: i16 = -5550;

fn answer(mac: &Mac, selector: [u8; 4]) -> Option<u32> {
    Some(match &selector {
        b"vers" | b"proc" | b"misc" => 1,
        b"sysv" => 0x0607,
        b"mach" | b"te  " => 4,
        b"fpu " | b"mmu " | b"qd  " | b"addr" | b"atlk" | b"vm  " | b"ser " => 0,
        b"ram " | b"lram" => mac.long(macloom_machine::lowmem::MEM_TOP),
        b"kbd " | b"tmgr" => 3,
        b"hdwr" => 0x3891,
        b"scri" => 0x0230,
        b"snd " => 8,
        b"tabl" => crate::traps::TOOLBOX_TABLE,
        b"xttt" => crate::traps::OS_TABLE,
        _ => return None,
    })
}

/// `Gestalt` (`$A1AD`).
#[allow(clippy::unnecessary_wraps)]
pub fn gestalt(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let selector = mac.cpu.registers.d[0].to_be_bytes();
    if &selector == b"a/ux" {
        mac.cpu.registers.a[0] = 0;
        mac.cpu.registers.d[0] = i32::from(UNKNOWN) as u32;
    } else if let Some(v) = answer(mac, selector) {
        mac.cpu.registers.a[0] = v;
        mac.cpu.registers.d[0] = 0;
    } else {
        let hard_disk = mac
            .disk
            .as_ref()
            .is_some_and(super::disk::Disk::is_hard_disk);
        mac.cpu.registers.a[0] = if hard_disk { 0x7D70 } else { 0x6626 };
        mac.cpu.registers.d[0] = i32::from(UNDEFINED) as u32;
    }
    Ok(())
}
