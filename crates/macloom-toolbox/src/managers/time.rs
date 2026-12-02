//! The Time Manager, as the Plus under System 6.0.8 has it, the extended
//! calls too [measured: `timemgr`].
//!
//! `InsTime` ($A058) installs a task, its `qType` 0; `InsXTime` ($A458,
//! `InsTime` with the word's bit 10) an extended one, $4000. `PrimeTime`
//! ($A05A) sets it going -- `qType` bit 15, active -- for D0 ms, or -D0
//! µs where D0 is negative, from now; or, extended and its `tmWakeUp`
//! set, from when it last ran, so a task primed again each time keeps its
//! period without drift [documented: Inside Macintosh VI-23]. Whether a
//! task primed for nothing has run by the instruction after `PrimeTime` is
//! a race on the Mac, two recordings disagreeing; here it runs after it.
//! `PrimeTime` of a task still active leaves it as it was. When its time
//! comes the active bit is cleared and its routine run as an interrupt
//! runs, A0 the routine, A1 the task; an extended task's `tmWakeUp` is set.
//! `RmvTime` ($A059) takes it out, `qType` 0, a task still to run its time
//! left in `tmCount` as -µs. Each answers D0 nought.
//!
//! The VIA's timer counts 783,360 times a second, ten of the 68000's
//! cycles each: a millisecond is 7,833.6 cycles.

use crate::mac::{Mac, Stop};

// A `TMTask`'s fields.
const Q_TYPE: u32 = 4;
const TM_ADDR: u32 = 6;
const TM_COUNT: u32 = 10;
const TM_WAKE_UP: u32 = 14;

const ACTIVE: u16 = 0x8000;
const EXTENDED: u16 = 0x4000;

/// A task primed: its record, and the cycle it runs at.
#[derive(Clone, Copy, Debug)]
pub struct Primed {
    pub task: u32,
    pub due: u64,
}

/// `InsTime` and `InsXTime` (flag 2): A0 the task.
pub fn ins_time(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let task = mac.cpu.registers.a[0];
    let q_type = if flags & 2 != 0 { EXTENDED } else { 0 };
    mac.set_word(task + Q_TYPE, q_type);
    if q_type == EXTENDED {
        mac.set_long(task + TM_WAKE_UP, 0);
    }
    mac.cpu.registers.d[0] = 0;
    Ok(())
}

/// `PrimeTime`: A0 the task, D0 the count.
pub fn prime_time(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let task = mac.cpu.registers.a[0];
    let count = mac.cpu.registers.d[0] as i32;
    mac.cpu.registers.d[0] = 0;
    let q_type = mac.word(task + Q_TYPE);
    if q_type & ACTIVE != 0 {
        return Ok(());
    }
    let delay = if count >= 0 {
        u64::from(count.unsigned_abs()) * 78_336 / 10
    } else {
        u64::from(count.unsigned_abs()) * 78_336 / 10_000
    };
    let extended = q_type & EXTENDED != 0;
    let now = mac.cpu.cycles;
    let base = match mac.time_wake.get(&task) {
        Some(&(token, at)) if extended && mac.long(task + TM_WAKE_UP) == token => at,
        _ => now,
    };
    let due = base + delay;
    mac.set_word(task + Q_TYPE, q_type | ACTIVE);
    mac.time_tasks.push(Primed { task, due });
    Ok(())
}

/// `RmvTime`: A0 the task.
pub fn rmv_time(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let task = mac.cpu.registers.a[0];
    if let Some(i) = mac.time_tasks.iter().position(|p| p.task == task) {
        let p = mac.time_tasks.remove(i);
        let left = p.due.saturating_sub(mac.cpu.cycles) * 10_000 / 78_336;
        mac.set_long(task + TM_COUNT, (left as u32).wrapping_neg());
    }
    mac.set_word(task + Q_TYPE, 0);
    mac.time_wake.remove(&task);
    mac.cpu.registers.d[0] = 0;
    Ok(())
}

impl Mac {
    /// The cycle the next primed task runs at.
    pub(crate) fn next_time_task(&self) -> Option<u64> {
        self.time_tasks.iter().map(|p| p.due).min()
    }

    /// The tasks whose time has come, run -- as an interrupt would, not
    /// while the guest masks interrupts nor inside another interrupt's
    /// task.
    pub(crate) fn time_tasks_due(&mut self) -> Result<(), Stop> {
        if self.in_vbl || (self.cpu.registers.sr >> 8) & 7 != 0 {
            return Ok(());
        }
        while let Some(i) = self
            .time_tasks
            .iter()
            .enumerate()
            .filter(|(_, p)| p.due <= self.cpu.cycles)
            .min_by_key(|(_, p)| p.due)
            .map(|(i, _)| i)
        {
            let p = self.time_tasks[i];
            self.run_time_task(p.task, p.due)?;
        }
        Ok(())
    }

    /// A primed task run: out of the list, its active bit cleared, its
    /// wake-up set where it is extended, its routine called with A0 the
    /// routine and A1 the task.
    fn run_time_task(&mut self, task: u32, due: u64) -> Result<(), Stop> {
        self.time_tasks.retain(|p| p.task != task);
        let q_type = self.word(task + Q_TYPE) & !ACTIVE;
        self.set_word(task + Q_TYPE, q_type);
        if q_type & EXTENDED != 0 {
            let token = ((due / 10) as u32) | 1;
            self.set_long(task + TM_WAKE_UP, token);
            self.time_wake.insert(task, (token, due));
        }
        let routine = self.long(task + TM_ADDR);
        if routine == 0 {
            return Ok(());
        }
        let saved = self.cpu.registers.clone();
        let was = self.in_vbl;
        self.cpu.registers.a[0] = routine;
        self.cpu.registers.a[1] = task;
        self.in_vbl = true;
        let r = self.call_guest(routine, &[], 0);
        self.in_vbl = was;
        self.cpu.registers = saved;
        r.map(|_| ())
    }
}
