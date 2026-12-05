---
kind: topic
name: Controls
probes: [controls]
source: crates/macloom-toolbox/src/managers/control.rs
---

Buttons, check boxes, radio buttons and scroll bars, drawn and hit-tested
by the System's own control definition procedures run as guest code.

## Observed behaviour

On a Mac Plus under System 6.0.8, [[probe:controls]]: twelve controls in
one window -- push buttons, check boxes and radio buttons on and off, a
title too long for its button, scroll bars across and down, one with its
value past its maximum, one with no range -- drawn; with parts highlighted;
inactive; after values set; after moving, sizing, hiding and retitling.
`TestControl` at points along each, `FindControl` across the window. 164
records, every one agreeing, the whole screen at each step.

- [[measured]] `NewControl` keeps the value given, even outside the range
  (150 of 0..100). `SetCtlValue` holds it to the range (-5 is 0, 20 of
  0..10 is 10). `SetCtlMin` and `SetCtlMax` leave the value as it is.
- [[measured]] A control made visible has `contrlVis` $FF; hidden, 0.
- [[measured]] An inactive control (`contrlHilite` 255), or a hidden one, has
  no parts: `TestControl` answers 0, and `FindControl` passes over it.
- [[measured]] A scroll bar whose maximum is not above its minimum answers
  0 everywhere, and is drawn without a thumb.
- [[measured]] Part codes from `CDEF` 1 along a bar of 0..100 at 30: the
  up arrow its first 16 pixels, the page-up area to the thumb, the thumb
  (129) 16 pixels, the page-down area, the down arrow its last 16.
- [[read out]] `CDEF` 1 calls `SetCtlValue` and `GetPattern` itself.

- [[read out]] `UpdtControl` ($A953) is `DrawControls`' loop with a test:
  only the controls whose rectangle `RectInRgn` finds in the region are
  drawn (the ROM's $41324E).

- [[measured]] `GetCVariant` ($A809), like `GetWVariant` ($A80A), is the
  high byte of the definition procedure's field, the procID's low four
  bits [[probe:variant]].

## TrackControl

On the same System, [[probe:trackcontrol]]: eight gestures played on the
hardware -- a button clicked, and pressed then slid off; a check box; an
up arrow; a page; the thumbs dragged, one let go far outside its slop.
Each found as applications find it (`GlobalToLocal`, `FindControl`), then
`TrackControl` with no action procedure. 16 records, every one agreeing,
the screen too.

- [[measured]] A button, check box, arrow or page: the answer is the part
  if the button comes up in it (10, 11, 20, 23), else 0; the value is the
  application's to change -- a check box's stays 0, a page's 30.
- [[measured]] A thumb dragged answers 129, and its value follows: 40
  pixels down a bar 180 long, of 0..100 at 30, makes 61; 30 across one of
  0..10, 2. Let go outside its slop rect, it answers 0 and the value stays.
- [[inferred]] The thumb's limits and slop come from `CDEF` 1's `thumbCntl`
  given the point pressed; the offset, pinned to the limits along the axis,
  goes to its `posCntl`, which sets the value itself (`SetCtlValue`).

- [[read out]] The Control Manager locks a control's `CDEF` only while
  it runs, reading it in again first if it was purged ($412E42-$412E68,
  `LoadResource` with `ROMMapInsert`) [observed: the Mac's heap under Disk
  Copy, `CDEF` 0 unlocked].

## Implementation

`crates/macloom-toolbox/src/managers/control.rs`. The definition procedure
is called in the owner's port: `(varCode, theControl, message, param)`,
messages 0 draw, 1 test, 3 init, 4 dispose. A change redraws the whole
control; a change of place erases its rectangle and adds it to the update
region [inferred: the screens agree]. `DisposeWindow` disposes of its
window's controls. Not yet: `TrackControl` and `DragControl` (the mouse),
`GetNewControl` from `CNTL` resources, colour tables.
