//! The Vertical Retrace Manager: tasks a program asks to have run at the
//! screen's retrace, sixty times a second [documented: Inside Macintosh
//! II-349].
//!
//! A task is a `VBLTask` in the program's memory: `qLink`, `qType` (1,
//! `vType`), `vblAddr` (its code), `vblCount` (ticks until it runs),
//! `vblPhase`. `VInstall` puts it in `VBLQueue` ($160), `VRemove` takes it
//! out. Each tick every task's count that is not nought is taken one from;
//! one that reaches nought is run, A0 the task -- and runs again only if it
//! sets its count again. MacLoom runs them at the tick, between the guest's
//! instructions, as the interrupt would; not while the guest masks
//! interrupts, and not while a task is running.

use crate::mac::{Mac, Stop};

/// `VBLQueue`: its header, `qFlags`, `qHead`, `qTail`.
const VBL_QUEUE: u32 = 0x160;
const Q_HEAD: u32 = VBL_QUEUE + 2;
const Q_TAIL: u32 = VBL_QUEUE + 6;

// A task's fields.
const Q_TYPE: u32 = 4;
const VBL_ADDR: u32 = 6;
const VBL_COUNT: u32 = 10;
const V_TYPE: u16 = 1;

/// `vTypErr` and `qErr`.
const V_TYP_ERR: i16 = -2;
const Q_ERR: i16 = -1;

impl Mac {
    /// The queue's tasks, in order.
    fn vbl_tasks(&self) -> Vec<u32> {
        let mut out = Vec::new();
        let mut at = self.long(Q_HEAD);
        while at != 0 && out.len() < 256 && !out.contains(&at) {
            out.push(at);
            at = self.long(at);
        }
        out
    }

    fn write_vbl_queue(&mut self, tasks: &[u32]) {
        for (i, &t) in tasks.iter().enumerate() {
            self.set_long(t, tasks.get(i + 1).copied().unwrap_or(0));
        }
        self.set_long(Q_HEAD, tasks.first().copied().unwrap_or(0));
        self.set_long(Q_TAIL, tasks.last().copied().unwrap_or(0));
    }

    /// A tick's retrace: each task counted down, those reaching nought run.
    pub(crate) fn vertical_retrace(&mut self) -> Result<(), Stop> {
        if self.in_vbl || (self.cpu.registers.sr >> 8) & 7 != 0 {
            return Ok(());
        }
        for task in self.vbl_tasks() {
            // Still queued: an earlier task may have taken it out.
            if !self.vbl_tasks().contains(&task) {
                continue;
            }
            let count = self.word(task + VBL_COUNT);
            if count == 0 {
                continue;
            }
            self.set_word(task + VBL_COUNT, count - 1);
            if count != 1 {
                continue;
            }
            let saved = self.cpu.registers.clone();
            self.cpu.registers.a[0] = task;
            self.in_vbl = true;
            let address = self.long(task + VBL_ADDR);
            let result = self.call_guest(address, &[], 0);
            self.in_vbl = false;
            self.cpu.registers = saved;
            result?;
        }
        Ok(())
    }
}

/// `VInstall` (`$A033`): A0's task put at the end of the queue; D0
/// `vTypErr` where its `qType` is not `vType`.
#[allow(clippy::unnecessary_wraps)]
pub fn v_install(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let task = mac.cpu.registers.a[0];
    if mac.word(task + Q_TYPE) != V_TYPE {
        mac.cpu.registers.d[0] = i32::from(V_TYP_ERR) as u32;
        return Ok(());
    }
    let mut tasks = mac.vbl_tasks();
    if !tasks.contains(&task) {
        tasks.push(task);
    }
    mac.write_vbl_queue(&tasks);
    mac.cpu.registers.d[0] = 0;
    Ok(())
}

/// `VRemove` (`$A034`): A0's task taken out of the queue; D0 `qErr` where
/// it is not there.
#[allow(clippy::unnecessary_wraps)]
pub fn v_remove(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let task = mac.cpu.registers.a[0];
    let mut tasks = mac.vbl_tasks();
    let Some(i) = tasks.iter().position(|&t| t == task) else {
        mac.cpu.registers.d[0] = i32::from(Q_ERR) as u32;
        return Ok(());
    };
    tasks.remove(i);
    mac.write_vbl_queue(&tasks);
    mac.cpu.registers.d[0] = 0;
    Ok(())
}
