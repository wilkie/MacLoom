---
kind: topic
name: Events
probes: [events, launchevents, launcheventshd, flushdiskhd]
source: crates/macloom-toolbox/src/managers/event.rs
---

Which events `GetNextEvent` gives, in what order, and what update events
leave behind.

## Observed behaviour

On a Mac Plus under System 6.0.8, [[probe:events]]: `GetNextEvent` polled
before any window, after a window is made, after `InvalRect` and
`ValidRect`, after a second window over the first, after `SelectWindow`,
with application events posted and flushed, and after the front window is
disposed of. 47 records, every one agreeing.

- [[measured]] The order: a deactivate event, then an activate event, then
  the queue's first event the mask takes -- even past earlier ones it does
  not (`GetNextEvent(app2Mask)` takes `app2` from behind `app1`) -- then an
  update event for the frontmost visible window whose update region is not
  empty, else a null event and `GetNextEvent` false.
- [[measured]] A window made in front: an activate event for it (modifiers
  $00F1, `activeFlag`), then its update. A second over it: deactivate the
  first, activate the second, update the second. `SelectWindow` of the one
  behind: deactivate, activate, and an update of only what was covered.
  The front window disposed of: the next activated, and updated where it
  was covered.
- [[measured]] Every event's modifiers are $00F0 with no key down and the
  button up; the mouse is at (15, 15), where the ROM leaves it
  (`MTemp`, `RawMouse`, `Mouse`).
- [[measured]] A null event's message is 0.
- [[measured]] Booted from a floppy, no event waits when a program
  starts [[probe:launchevents]]. Booted from the SCSI hard disk, a
  disk-inserted event for it waits -- message 8, the drive, posted some 84
  ticks before; `GetNextEvent` takes it and mounts the drive's volume,
  already there, `volOnLinErr` (-55, $FFC9) in the message's high word
  [[probe:launcheventshd]]. `FlushEvents(everyEvent, 0)` leaves it: the
  ROM's ands the mask with the word at $25E, $FF7F, every kind but
  `diskEvt` [[probe:flushdiskhd]] [[probe:lowmem]]. Art Importer flushes,
  then waits on its splash screen for an event other than an update: on
  the Mac this one, at once. `WaitNextEvent` calls `GetNextEvent`, and
  mounts it the same (Virtual's, seen in the Mac's trap log).
- [[read out]] With no event, `GetNextEvent` looks for an update as the
  ROM's `CheckUpdate` ($4114E8) does: each window's `visible` byte, then
  its update region or the next window read as longs. Before
  `InitWindows`, `WindowList` is -1 [[probe:lowmem]]: a window at
  $FFFFFF, an odd address, and the 68000's address error. Virtual waits
  in `WaitNextEvent` for its notification before any `Init` call, and on
  the Mac comes down so ([[observed]], its screen the alert).
- [[measured]] `BeginUpdate` makes the visible region its intersection with
  the update region, made local, and empties the update region;
  `EndUpdate` puts the visible region back.
- [[measured]] `InvalRect` and `ValidRect` take local rectangles to the
  update region, which is global.
- [[measured]] `PostEvent` answers `noErr`; `EventAvail` gives the event
  and leaves it; `FlushEvents` takes only the kinds its mask names.
- [[inferred]] `CurActivate` and `CurDeactive` hold the windows to
  report, -1 for none (`lowmem` has -1 after the `Init` calls).

- [[measured]] `NMInstall` ($A05E) queues a request of `qType` 8
  (`nmType`) and sets its `nmReserved` word to -1; another `qType` is
  `nmTypErr` (-299). `NMRemove` ($A05F) takes it out; one not queued is
  `qErr` (-1) [[probe:notify]]. A request with no mark, icon, sound or
  string shows nothing.

## Implementation

`crates/macloom-toolbox/src/managers/event.rs` and the Window Manager
(`window.rs`) for activation and update regions. The queue is MacLoom's,
not the OS queue in low memory. Not yet: the mouse and keyboard, disk
events, `SystemEvent` and desk accessories, `WaitNextEvent`, time passing
(`Ticks` stands still).
