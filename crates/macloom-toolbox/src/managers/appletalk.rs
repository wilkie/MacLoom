//! `AppleTalk`'s driver, `.MPP`, as a Plus has it alone on its network: it
//! opens, takes the printer port, gives the machine a node, and finds no
//! one [measured: `mpp`].
//!
//! `Open` of `.MPP` is `noErr` and reference number -10 (unit 9), again as
//! often as asked; `PortBUse` ($291) goes from $FF to $11, `AppleTalk`'s;
//! `ABusVars` ($2D8, $FFFFFFFF before) points at the driver's variables,
//! the node a byte at 0 and the network a word at 26 -- nought, no bridge.
//! The Mac's driver picks its node at random (80 and 9 in two runs);
//! MacLoom's is 80. `NetTrek`'s `GetNodeAddress` glue reads them so.
//!
//! By `Control`: `loadNBP` (249) is `noErr`; `lookupName` (251) finds
//! nothing (`numGotten` nought, `noErr`) after its retransmissions, its
//! interval (in eight ticks) times its count -- 8, 32, 96 and 320 ticks
//! [measured: `mpp`, which has two more a few ticks longer]. Asynchronous,
//! `ioResult` is 1 until then, and at that tick it is set and the
//! completion routine run, A0 the block and D0 the result (`Mac::io_done`).
//! Other calls MacLoom has not met: it stops at them.

use crate::mac::{Mac, Stop};

/// `.MPP`'s reference number, unit 9.
pub const MPP_REFNUM: i16 = -10;

/// `ABusVars` and `PortBUse`.
const ABUS_VARS: u32 = 0x2D8;
const PORT_B_USE: u32 = 0x291;

/// The driver's variables' size: enough for the node (0) and network (26).
const VARS: u32 = 256;
const NODE: u8 = 80;

// A `CntrlParam` block's fields.
const IO_RESULT: u32 = 16;
const CS_CODE: u32 = 26;
const CS_PARAM: u32 = 28;

const LOAD_NBP: u16 = 249;
const LOOKUP_NAME: u16 = 251;

/// Whether a driver's name is `.MPP`, as the Device Manager compares
/// names, case aside.
pub fn is_mpp(name: &[u8]) -> bool {
    name.eq_ignore_ascii_case(b".MPP")
}

impl Mac {
    /// `.MPP` opened: its variables made the first time.
    pub(crate) fn open_mpp(&mut self) -> Result<i16, Stop> {
        if self.appletalk.is_none() {
            let vars = self
                .allocate(VARS, true)
                .ok_or_else(|| Stop::Unsupported(".MPP: no room for its variables".into()))?;
            self.set_byte(vars, NODE);
            self.set_word(vars + 26, 0);
            self.set_long(ABUS_VARS, vars);
            self.set_byte(PORT_B_USE, 0x11);
            self.appletalk = Some(vars);
        }
        Ok(MPP_REFNUM)
    }

    /// A `Control` call to `.MPP`, `async` as the trap asked: its result,
    /// or 1 where it is left to finish later.
    pub(crate) fn mpp_control(&mut self, pb: u32, async_call: bool) -> Result<i16, Stop> {
        if self.appletalk.is_none() {
            // Not opened: `notOpenErr`.
            return Ok(-28);
        }
        match self.word(pb + CS_CODE) {
            LOAD_NBP => Ok(0),
            LOOKUP_NAME => {
                let interval = u32::from(self.byte(pb + CS_PARAM));
                let count = u32::from(self.byte(pb + CS_PARAM + 1));
                self.set_word(pb + CS_PARAM + 14, 0); // numGotten
                let ticks = interval * count * 8;
                if async_call {
                    self.io_later(pb, ticks, 0);
                    Ok(1)
                } else {
                    self.idle(ticks)?;
                    Ok(0)
                }
            }
            code => Err(Stop::Unsupported(format!(
                ".MPP: Control csCode {code} is not yet done"
            ))),
        }
    }

    /// An asynchronous call left to finish `ticks` from now with `result`.
    fn io_later(&mut self, pb: u32, ticks: u32, result: i16) {
        let due = self
            .long(macloom_machine::lowmem::TICKS)
            .wrapping_add(ticks);
        self.set_word(pb + IO_RESULT, 1);
        self.io_pending.push((due, pb, result));
    }

    /// The tick's finished asynchronous calls: each its `ioResult` set and
    /// its completion routine run, A0 the block and D0 the result, as the
    /// driver's `IODone` runs it -- at the tick, as an interrupt would, not
    /// while the guest masks interrupts nor inside another interrupt's
    /// task.
    pub(crate) fn io_done(&mut self) -> Result<(), Stop> {
        if self.io_pending.is_empty() || self.in_vbl || (self.cpu.registers.sr >> 8) & 7 != 0 {
            return Ok(());
        }
        let now = self.long(macloom_machine::lowmem::TICKS);
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.io_pending)
            .into_iter()
            .partition(|&(at, _, _)| now.wrapping_sub(at) as i32 >= 0);
        self.io_pending = later;
        for (_, pb, result) in due {
            self.set_word(pb + IO_RESULT, result as u16);
            let routine = self.long(pb + 12);
            if routine == 0 {
                continue;
            }
            let saved = self.cpu.registers.clone();
            self.cpu.registers.a[0] = pb;
            self.cpu.registers.d[0] = i32::from(result) as u32;
            self.in_vbl = true;
            let r = self.call_guest(routine, &[], 0);
            self.in_vbl = false;
            self.cpu.registers = saved;
            r?;
        }
        Ok(())
    }
}
