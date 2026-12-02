//! Cycle counts: what each instruction and exception takes on a 68000, in
//! clocks of the part (on a Mac Plus, 7.8336 MHz). The tables are the
//! manual's [documented: MC68000 User's Manual, 8]; the Plus runs at them
//! [measured: the `timing` probe -- NOP and DBRA 14, MOVE.L (A0),D2 and
//! DBRA 22, MULU by $5555 54, JSR and RTS 18 and 16], and every count is
//! held to the vectors' (`tests/conformance.rs`, all of them agreeing).
//!
//! The handlers charge their times as they decide them: an operand's
//! address time as it is resolved (`Cpu::ea`), the instruction's own as it
//! finishes, or its whole time from a table where the address is part of
//! it (JMP, LEA, MOVEM and the like). An exception's processing is charged
//! as it is taken. Where the vectors part from the manual it is said where
//! the time is charged: CHK's trap, BTST of an immediate, the DIVs'.
//!
//! An address error is charged otherwise: the clocks the instruction spent
//! before the access that faulted, bus cycle by bus cycle (`Cpu::elapsed`),
//! and 58 -- the processing's 50 and 8 for the access cut short, as the
//! vectors count it -- or, for a jump to an odd address, the jump's whole
//! time and 50.

use crate::{Cpu, Size};

/// Effective-address calculation time: the operand's own fetch included,
/// a long's two words 4 more [documented: MC68000 User's Manual, 8.1,
/// table 8-1].
pub(crate) fn ea(mode: u16, reg: u16, size: Size) -> u32 {
    let base = match (mode, reg) {
        (0 | 1, _) => return 0,
        (2 | 3, _) | (7, 4) => 4,
        (4, _) => 6,
        (5, _) | (7, 0 | 2) => 8,
        (6, _) | (7, 3) => 10,
        (7, 1) => 12,
        _ => 0,
    };
    base + if size == Size::Long { 4 } else { 0 }
}

/// A MOVE's destination: as its effective address, but -(An) as (An) --
/// the decrement made in the write's own time [documented: MC68000 User's
/// Manual, 8.2, tables 8-2 and 8-3].
pub(crate) fn move_destination(mode: u16, reg: u16, size: Size) -> u32 {
    if mode == 4 {
        ea(2, reg, size)
    } else {
        ea(mode, reg, size)
    }
}

/// JMP, JSR, LEA, PEA and MOVEM by control mode: the address calculation
/// without an operand fetch, which JSR's and PEA's push and MOVEM's
/// transfers follow [documented: MC68000 User's Manual, 8.7, table 8-10].
/// The columns are (An), (d16,An), (d8,An,Xn), abs.W, abs.L, (d16,PC),
/// (d8,PC,Xn); (An)+ and -(An), MOVEM's only, as (An).
pub(crate) fn control(mode: u16, reg: u16, row: [u32; 5]) -> u32 {
    let [an, d16, d8, abs_w, abs_l] = row;
    match (mode, reg) {
        (5, _) | (7, 2) => d16,
        (6, _) | (7, 3) => d8,
        (7, 0) => abs_w,
        (7, 1) => abs_l,
        _ => an,
    }
}

/// MOVEM: the address's time, and 4 a word or 8 a long for each register
/// [documented: MC68000 User's Manual, 8.7, table 8-10].
pub(crate) fn movem(mode: u16, reg: u16, size: Size, to_registers: bool, mask: u16) -> u32 {
    let each = if size == Size::Long { 8 } else { 4 };
    let row = if to_registers {
        [12, 16, 18, 16, 20]
    } else {
        [8, 12, 14, 12, 16]
    };
    control(mode, reg, row) + each * mask.count_ones()
}

/// MULU: 38 and 2 for each 1 in the multiplier [documented: MC68000
/// User's Manual, 8.3, table 8-4, note].
pub(crate) fn mulu(multiplier: u16) -> u32 {
    38 + 2 * multiplier.count_ones()
}

/// MULS: 38 and 2 for each change between 1 and 0 in the multiplier with a
/// 0 put after its lowest bit [documented: MC68000 User's Manual, 8.3,
/// table 8-4, note].
pub(crate) fn muls(multiplier: u16) -> u32 {
    let v = u32::from(multiplier) << 1;
    38 + 2 * ((v ^ (v >> 1)) & 0xFFFF).count_ones()
}

/// DIVU, by its microcode: an overflow found at once, else fifteen steps of
/// shift and subtract, each step's time by whether the shift carried and
/// whether the divisor went. The manual gives only "less than 140"; this
/// is Jorge Cwik's analysis of the microcode ("68000 DIVU/DIVS timing",
/// 1998), which the vectors bear out. Not for a divisor of 0.
pub(crate) fn divu(dividend: u32, divisor: u16) -> u32 {
    let divisor = u32::from(divisor);
    if dividend >> 16 >= divisor {
        return 10;
    }
    let mut clocks = 38;
    let high = divisor << 16;
    let mut rest = dividend;
    for _ in 0..15 {
        let carry = rest & 0x8000_0000 != 0;
        rest <<= 1;
        if carry {
            rest = rest.wrapping_sub(high);
        } else {
            clocks += 2;
            if rest >= high {
                rest -= high;
                clocks -= 1;
            }
        }
    }
    clocks * 2
}

/// DIVS, by its microcode: the signs' time, an overflow of the magnitudes
/// found at once, else a time by the signs and by the magnitude of the
/// quotient, a step for each 0 in its top fifteen bits [Jorge Cwik, "68000
/// DIVU/DIVS timing", 1998; the manual gives "less than 158"]. Not for a
/// divisor of 0.
pub(crate) fn divs(dividend: i32, divisor: i16) -> u32 {
    let mut clocks = 6;
    if dividend < 0 {
        clocks += 1;
    }
    let (a, b) = (dividend.unsigned_abs(), u32::from(divisor.unsigned_abs()));
    if a >> 16 >= b {
        return (clocks + 2) * 2;
    }
    let mut quotient = a / b;
    clocks += 55;
    if divisor >= 0 {
        if dividend >= 0 {
            clocks -= 1;
        } else {
            clocks += 1;
        }
    }
    for _ in 0..15 {
        if quotient & 0x8000 == 0 {
            clocks += 1;
        }
        quotient <<= 1;
    }
    clocks * 2
}

/// A group 1 or 2 exception's processing, by vector: SR and PC pushed, the
/// vector read, the prefetch filled from it [documented: MC68000 User's
/// Manual, 8.10, table 8-14]. CHK's and the zero divide's are their
/// instructions' whole times but for the operand's address -- CHK's the
/// least of its two (`Cpu::chk`).
pub(crate) fn exception(vector: u8) -> u32 {
    match vector {
        5 | 6 => 38,
        _ => Cpu::EXCEPTION_CYCLES,
    }
}

/// The address error's processing: the long frame pushed, the vector read,
/// the prefetch filled [documented: MC68000 User's Manual, 8.10, table
/// 8-14].
pub(crate) const ADDRESS_ERROR: u32 = 50;
