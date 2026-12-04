//! The Event Manager: the event queue, and `GetNextEvent`'s choice among
//! activate, queued, update and null events [measured: `events`, every
//! record].
//!
//! The order a Mac Plus gives them in: a window deactivated, then one
//! activated (the Window Manager's `CurDeactive` and `CurActivate`); then
//! the queue's first event the mask takes, even past others it does not;
//! then an update event for the frontmost visible window whose update
//! region is not empty; else a null event, and `GetNextEvent` false.
//!
//! The queue is MacLoom's own, not the OS queue in low memory (`EventQueue`)
//! a program could walk. Not yet: the mouse, the keyboard, disk events,
//! `SystemEvent` and desk accessories, `WaitNextEvent`, time passing.

use std::collections::VecDeque;

use macloom_machine::lowmem;

use crate::dispatch::{Answer, Args};
use crate::mac::{Mac, Stop};
use crate::quickdraw::region::Region;

/// An event, as an `EventRecord` holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub what: u16,
    pub message: u32,
    pub when: u32,
    pub v: i16,
    pub h: i16,
    pub modifiers: u16,
}

pub type Queue = VecDeque<Event>;

const NULL: u16 = 0;
const UPDATE: u16 = 6;
const ACTIVATE: u16 = 8;

/// `activeFlag`, in an activate event's modifiers.
const ACTIVE_FLAG: u16 = 1;

/// `CurActivate` and `CurDeactive`: the windows to be activated and
/// deactivated, a negative long for none [measured: `lowmem`, -1 after the
/// `Init` calls] -- or one spent, its window's address with the high bit
/// set (`growactive`).
pub const CUR_ACTIVATE: u32 = 0xA64;
pub const CUR_DEACTIVE: u32 = 0xA68;
pub const NONE: u32 = 0xFFFF_FFFF;

/// The mouse's place, global [measured: `lowmem`, (15, 15) at start, where
/// the Plus's ROM leaves it].
const MOUSE: u32 = 0x830;

impl Mac {
    pub(crate) fn event_now(&self, what: u16, message: u32, modifiers: u16) -> Event {
        let mouse = self.long(MOUSE);
        Event {
            what,
            message,
            when: self.long(lowmem::TICKS),
            v: (mouse >> 16) as i16,
            h: mouse as i16,
            modifiers,
        }
    }

    /// The next event the mask takes, taken: `GetNextEvent`'s work.
    pub(crate) fn take_event(&mut self, mask: u16) -> Result<(bool, Event), Stop> {
        self.next_event(mask, true)
    }

    /// The next event the mask takes, and whether it is one (not null);
    /// taken off the queue, or its window's activation spent, if `remove`.
    fn next_event(&mut self, mask: u16, remove: bool) -> Result<(bool, Event), Stop> {
        let takes = |what: u16| mask & (1 << what) != 0;
        if takes(ACTIVATE) {
            for (at, flag) in [(CUR_DEACTIVE, 0), (CUR_ACTIVATE, ACTIVE_FLAG)] {
                let w = self.long(at);
                if w != 0 && w & 0x8000_0000 == 0 {
                    // Spent: the window's address kept, its high bit set
                    // [measured: `growactive`, $80 and the window after;
                    // read out: the ROM's `bset #7`]. HyperCard reads the
                    // window back from it, the bit cleared.
                    if remove {
                        self.set_long(at, w | 0x8000_0000);
                    }
                    return Ok((true, self.event_now(ACTIVATE, w, self.modifiers() | flag)));
                }
            }
        }
        if let Some(i) = self.events.iter().position(|e| takes(e.what)) {
            let e = self.events[i];
            if remove {
                self.events.remove(i);
            }
            return Ok((true, e));
        }
        if takes(UPDATE)
            && let Some(w) = self.window_to_update()?
        {
            return Ok((true, self.event_now(UPDATE, w, self.modifiers())));
        }
        Ok((false, self.event_now(NULL, 0, self.modifiers())))
    }

    /// An `EventRecord` read.
    pub(crate) fn read_event(&self, at: u32) -> Event {
        Event {
            what: self.word(at),
            message: self.long(at + 2),
            when: self.long(at + 6),
            v: self.word(at + 10) as i16,
            h: self.word(at + 12) as i16,
            modifiers: self.word(at + 14),
        }
    }

    pub(crate) fn write_event(&mut self, at: u32, e: &Event) {
        self.set_word(at, e.what);
        self.set_long(at + 2, e.message);
        self.set_long(at + 6, e.when);
        self.set_word(at + 10, e.v as u16);
        self.set_word(at + 12, e.h as u16);
        self.set_word(at + 14, e.modifiers);
    }

    /// The frontmost visible window with something to update, the list
    /// walked as the ROM's `CheckUpdate` walks it ($4114E8): each window's
    /// `visible` byte tested, then its update region or the next window
    /// read as a long -- so a window address that is odd, as `WindowList`'s
    /// -1 before `InitWindows`, is the 68000's address error [observed:
    /// Virtual, whose `WaitNextEvent` comes before any `Init` call, the
    /// Mac's alert "address error"; measured: `lowmem`, $9D6 -1 as `main`
    /// begins].
    fn window_to_update(&mut self) -> Result<Option<u32>, Stop> {
        let mut w = self.long(lowmem::WINDOW_LIST) & 0x00FF_FFFF;
        let mut seen = 0;
        while w != 0 && seen < 1000 {
            if w & 1 != 0 {
                return Err(self.system_error(2));
            }
            if self.byte(w + 110) != 0 && !self.region(self.long(w + 122)).is_empty() {
                return Ok(Some(w));
            }
            w = self.long(w + 144) & 0x00FF_FFFF;
            seen += 1;
        }
        Ok(None)
    }
}

/// A disk-inserted event taken by `GetNextEvent` (or `WaitNextEvent`,
/// which calls it): the drive's volume mounted (`MountVol`), its result in
/// the message's high word -- the volume already there, `volOnLinErr`
/// [measured: `launcheventshd` `first`; observed: Virtual's
/// `WaitNextEvent` calls `MountVol` on the Mac]; a drive with no volume
/// MacLoom knows, `nsDrvErr` [inferred].
fn mount_inserted(mac: &Mac, e: &mut Event) {
    if e.what != DISK_EVT {
        return;
    }
    let drive = (e.message & 0xFFFF) as u16;
    let mounted = mac.disk.as_ref().is_some_and(|d| d.drive == drive as i16);
    let err: i16 = if mounted { -55 } else { -56 };
    e.message = (u32::from(err as u16) << 16) | u32::from(drive);
}

fn get(mac: &mut Mac, args: &mut Args, remove: bool) -> Result<Answer, Stop> {
    let mask = args.word(mac);
    let at = args.long(mac);
    let (mut got, mut e) = mac.next_event(mask, remove)?;
    if got && remove {
        mount_inserted(mac, &mut e);
    }
    mac.write_event(at, &e);
    // Taken, an event a desk accessory takes is its, not the program's
    // (`SystemEvent`): `GetNextEvent` false.
    if got && remove && mac.system_event(&e)? {
        got = false;
    }
    Ok(Answer::Boolean(got))
}

/// `GetNextEvent(eventMask, VAR theEvent): Boolean` (`$A970`).
#[allow(clippy::unnecessary_wraps)]
pub fn get_next_event(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    get(mac, args, true)
}

/// `EventAvail(eventMask, VAR theEvent): Boolean` (`$A971`): the event
/// `GetNextEvent` would give, left where it is.
#[allow(clippy::unnecessary_wraps)]
pub fn event_avail(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    get(mac, args, false)
}

/// `GetOSEvent` (`$A031`) and `OSEventAvail` (`$A030`): D0 the mask, A0
/// the record; the next event of the queue the mask takes -- no window's
/// activation or update, which are the Toolbox's -- taken or left; D0
/// nought where there is one, -1 and a null event where not [documented:
/// Inside Macintosh II-69].
fn os_event(mac: &mut Mac, remove: bool) {
    let mask = mac.cpu.registers.d[0] as u16;
    let at = mac.cpu.registers.a[0];
    let takes = |what: u16| mask & (1 << what) != 0;
    let found = mac.events.iter().position(|e| takes(e.what));
    let e = match found {
        Some(i) if remove => mac.events.remove(i).expect("found"),
        Some(i) => mac.events[i],
        None => mac.event_now(NULL, 0, mac.modifiers()),
    };
    mac.write_event(at, &e);
    mac.cpu.registers.d[0] = if found.is_some() { 0 } else { u32::MAX };
}

/// `GetOSEvent` (`$A031`).
#[allow(clippy::unnecessary_wraps)]
pub fn get_os_event(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    os_event(mac, true);
    Ok(())
}

/// `OSEventAvail` (`$A030`).
#[allow(clippy::unnecessary_wraps)]
pub fn os_event_avail(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    os_event(mac, false);
    Ok(())
}

/// `PostEvent` (`$A02F`): A0 the event's code, D0 its message; answers
/// `noErr` in D0 [measured: `events` `post`].
#[allow(clippy::unnecessary_wraps)]
pub fn post_event(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let what = mac.cpu.registers.a[0] as u16;
    let message = mac.cpu.registers.d[0];
    let e = mac.event_now(what, message, mac.modifiers());
    mac.events.push_back(e);
    mac.cpu.registers.d[0] = 0;
    Ok(())
}

/// `FlushEvents` (`$A032`): D0's low word the kinds to take off the queue,
/// its high word the kinds to stop at; the rest left [measured: `events`
/// `flush`]. The kinds taken are only those the word at $25E allows -- not
/// `diskEvt`, which stays [measured: `flushdiskhd`; read: the Plus ROM's,
/// $40281C]: Art Importer, flushing everything, finds the hard disk's.
#[allow(clippy::unnecessary_wraps)]
pub fn flush_events(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let d0 = mac.cpu.registers.d[0];
    let (mask, stop) = (
        d0 as u16 & mac.word(crate::launch::FLUSH_MASK),
        (d0 >> 16) as u16,
    );
    let mut kept = Queue::new();
    let mut stopped = false;
    for e in mac.events.drain(..) {
        stopped |= stop & (1 << e.what) != 0;
        if stopped || mask & (1 << e.what) == 0 {
            kept.push_back(e);
        }
    }
    mac.events = kept;
    mac.cpu.registers.d[0] = 0;
    Ok(())
}

/// The region kept while a window is between `BeginUpdate` and `EndUpdate`.
pub type Saved = std::collections::BTreeMap<u32, Region>;

/// `diskEvt`.
const DISK_EVT: u16 = 7;

/// `osEvt` and its mouse-moved message.
const OS_EVT: u16 = 15;
const MOUSE_MOVED: u32 = 0xFA00_0000;

/// `WaitNextEvent(eventMask, VAR theEvent, sleep, mouseRgn): Boolean`
/// (`$A860`), as System 6 gives it without MultiFinder: `GetNextEvent`'s
/// event -- and, where there is none and the mouse is outside `mouseRgn`, a
/// mouse-moved `osEvt` [documented: Inside Macintosh VI, "The Event
/// Manager"]; no other program to sleep for.
pub fn wait_next_event(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let mask = args.word(mac);
    let at = args.long(mac);
    let _sleep = args.long(mac);
    let region = args.long(mac);
    let (got, mut e) = mac.next_event(mask, true)?;
    if got {
        mount_inserted(mac, &mut e);
    }
    if got && mac.system_event(&e)? {
        mac.write_event(at, &e);
        return Ok(Answer::Boolean(false));
    }
    if !got && region != 0 && mask & (1 << OS_EVT) != 0 {
        let (v, h) = ((mac.long(0x830) >> 16) as i16, mac.long(0x830) as i16);
        if !mac
            .region(region)
            .contains(crate::quickdraw::rect::Point { v, h })
        {
            e = mac.event_now(OS_EVT, MOUSE_MOVED, mac.modifiers());
            mac.write_event(at, &e);
            return Ok(Answer::Boolean(true));
        }
    }
    mac.write_event(at, &e);
    Ok(Answer::Boolean(got))
}
