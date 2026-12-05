---
kind: topic
name: Dialogs
probes: [dialogs, updtdialog]
source: crates/macloom-toolbox/src/managers/dialog.rs
---

Dialogs and alerts made from their `DLOG`, `ALRT` and `DITL` resources:
their items drawn, `ModalDialog`'s loop, and an alert's icon and outline.

## Observed behaviour

On a Mac Plus under System 6.0.8, [[probe:dialogs]]: a dialog of every
kind of item -- two buttons, static text with `^0` to `^2`, two edit texts,
a check box, a radio button, an icon, a user item -- drawn; an item's text
set; the screen from inside `ModalDialog`, by its filter; a Return key
posted; a stop alert, from inside by its filter. 42 records: every screen,
item, event and answer agreeing.

- [[measured]] `GetNewDialog`: no edit item current (`editField` -1), the
  default item 1, the TE record empty. `SelIText` makes an edit item
  current and selects the range, held to its text (0 to 32767 of "Edit
  me" is 0 to 7).
- [[measured]] `GetDItem`: a disabled item's type is 128 more; buttons 4,
  check boxes 5, radio buttons 6, static text 8, edit text 16, icons 32,
  user items 0.
- [[measured]] Drawn: controls by their `CDEF`s; static text as `TextBox`
  draws it, left justified, with `ParamText`'s strings in for `^0` to `^3`;
  edit text in a frame three pixels out, its text as `TextBox`, the current
  one's selection inverted to the item's right edge; icons copied in
  32 by 32. All in the dialog's port, the system font.
- [[measured]] `SetIText` draws the item again at once.
- [[measured]] `ModalDialog` gives its filter the dialog's activate event,
  then its update -- the dialog drawn on it -- then a null; `ModalDialog`
  draws nothing more. Return gives the default item.
- [[measured]] `StopAlert`: the stop icon (`ICON` 0) at (20, 10), the
  default button outlined by a round rect three pixels thick, four out;
  its filter sees activate, update, null, as `ModalDialog`'s.
- [[inferred]] `editOpen` reads 339 on the Mac: an internal field left as
  the heap left it, since `GetNewDialog` without storage takes an uncleared
  block. Not copied (`KNOWN_GAPS` `dialogs:dlg`).

- [[measured]] `FindDItem` ($A984) gives the first item in the list
  whose rectangle holds the point, top and left edges in, bottom and right
  out, disabled items as any other, as its number less one; -1 for none,
  an empty rectangle or a hidden item never (`finditem`, 36 of 36).

- [[read out]] `ModalDialog` (the ROM's $414BDA) calls `SystemTask`,
  `TEIdle` for an edit item, then `GetNextEvent` with mask $017F -- null,
  mouse, key, auto-key, update and activate events, never a disk's or the
  program's own (`app1Evt` to `app4Evt`) -- then the filter (the ROM's
  own where none is given). Black Night posts an `app3Evt` that its filter
  would act on, opening its terminal window; on the Mac it waits in the
  queue while the registration dialog is up.
- [[read out]] The room for the filter's Boolean is never cleared. The
  ROM reserves six bytes, `GetNextEvent`'s answer in the lowest two, then
  calls `FrontWindow` into the lowest four: the filter's room is the low
  word of the front window's pointer. A filter that leaves its answer
  alone says true when that word's high byte is not 0. YellowView's
  filter calls System 7's `DialogDispatch` ($AA68), which on the Plus is
  `FixMul` (the Toolbox number taken mod 512). Each call leaves the stack
  2 bytes off, so the filter writes its answer 6 bytes too high, and its
  "requires System 7" alert goes at once on the Mac (`ModalDialog` at
  $414BF2-$414C18).
- [[read out]] `CouldDialog` and `CouldAlert` ($414D5A, $414D68) get the
  `DLOG` or `ALRT`, unlocked and unpurgeable; then the `DITL` it names
  (word 18, word 8), unpurgeable. Then each item's resource is made
  unpurgeable ($415098):
  - a control's `CDEF` (a resource control's `CNTL` first, then the
    `CDEF` of the `CNTL`'s `procID`; otherwise the ID the item type's low
    two bits give);
  - an icon's `ICON`;
  - a picture's `PICT`.

  Last comes `GetResource('WDEF', 0)`, for which the System's
  `GetResource` ($90A6) sets `ROMMapInsert`, so the ROM's is used.
  `FreeDialog` and `FreeAlert` ($414DB4, $414DC2) set each one purgeable
  again where its attributes say so ($415126) [observed: Disk Copy's five
  `ALRT`s, two `DLOG`s and their `DITL`s kept through its `PurgeMem` on
  the Mac, the System's `WDEF` 0 never read]. `InitPack` and `InitAllPacks`
  ($A9E5, $A9E6) keep a package's resources in memory; MacLoom finds a
  package at its call, so there is nothing to do.
- [[read out]] `NewDialog` disposes the text handle `TENew` gave its
  record at once ($414B2E-$414B32). The record keeps the stale handle
  until an edit item's text takes its place. `CloseDialog` disposes the
  record alone, not its `hText` ($414CB4-$414CBE) [observed: the Mac's
  heap under Disk Copy, no empty handle beside any dialog's record].

- [[read out]] `ParamText` (the ROM's $414E0E) works from `^3` to `^0`:
  a nil text leaves that handle in `DAStrings` as it was, and any other
  `DisposHandle`s it and stores a new string's handle. `InitDialogs`
  ($4148B6) clears the four handles, `ACount` and `DlgFont`, and sets
  `ANumber`'s high byte to $FF. A program that skips `InitDialogs` still
  has -1 in each, so its first `ParamText` is an address error -- Apple's
  Patch Bay, putting up its "no MIDI Manager" alert.

- [[measured]] An alert's stage is the one `ACount` names, from nought for
  an alert other than the last; its sound (0 to 3) goes to `DABeeper`
  whether or not the stage draws a box, and `ACount` then goes up one, to
  3. A stage with no box answers -1. `InitDialogs` puts the ROM's own
  beeper in `DABeeper` ($4148E0), which beeps n times, `SysBeep(3)` then
  `Delay(6)` each: 12 ticks a beep. A procedure given to `ErrorSound` is
  called with the number [[probe:alertstage]]. The first beep after a
  while takes a tick more.

- [[measured]] `ModalDialog` calls `SystemTask` and `GetNextEvent` through
  the trap table, so a program's patches of them run: once each before
  the filter's first call, `GetNextEvent` given mask $017F and the very
  record the filter is then passed [[probe:mdpatch]]. Fetch's busy-cursor
  patches rely on it -- without them its watch comes back two seconds into
  a dialog.

- [[measured]] A `CNTL` item's control keeps its `CNTL`'s size, moved to
  the item's top left (`GetNewControl` then `MoveControl`, $41518E): the
  item's own bottom and right are not used [[probe:dlgcntl]]. The Adobe
  Frame installer's scroll bar is 16 wide in an item 17 wide.

- [[measured]] `UpdtDialog(dialog, rgn)` draws the controls the region
  meets (`UpdtControl`), then each other item whose rect, four pixels
  out, meets it -- a user item two pixels below the region is called --
  unclipped: a button met in part is drawn whole [[probe:updtdialog]];
  the ROM's read out at $414C80. An alert's icon is drawn so too
  [observed: Adobe FrameReader's installer, its stop icon].

## Clicks and keys

On the same System, [[probe:dialogclick]]: one timeline through
`ModalDialog` after `ModalDialog` -- a check box clicked, the empty edit
field clicked into, a, q, 1, Backspace and Space typed, Tab, Shift-a, OK.
8 records, every one agreeing, the screen too.

- [[measured]] Every click and key answers an item: the check box 3 (its
  value the application's to change), the edit field 5 on the click and on
  each key typed into it, 4 on Tab, 4 on the key after, OK 1.
- [[measured]] Typing replaces the selection; Backspace takes the character
  before the caret: "aq1", Backspace, Space leaves "aq ".
- [[measured]] Tab makes the next edit item current with all its text
  selected, so the next key replaces it: "Edit me" becomes "A", the caret
  after it (selStart and selEnd 1).
- [[measured]] `SelIText` draws the item again with its selection.
- [[inferred]] A click in an edit item puts the caret at the boundary
  nearest it, a character's own if left of its middle (the probe's click
  falls in an empty field).

- [[measured]] `ModalDialog`'s loop lets time pass -- a tick -- on every
  event it does not take, not only on null events: an update for a window
  behind the dialog comes again and again until it is drawn, and the
  Mac's clock and input go on meanwhile [corpus: `battlemac`].

## Modeless dialogs

Grounded by the corpus (the Chooser and Find File, desk accessories built
on dialogs):

- [[measured]] A new dialog's port is given `DlgFont`'s font ($AFA): the
  Chooser sets it to the application font around its `GetNewDialog`, and
  its text is Geneva [corpus: `teachtext-da-chooser`]. `InitDialogs` sets
  it to the system font [documented: Inside Macintosh I-411].
- [[measured]] `DialogSelect` draws a dialog's update and takes a press or
  a key as `ModalDialog` does; a desk accessory's dialog has its own
  `windowKind` (its reference number), so a dialog is known by its record,
  not by `dialogKind` [corpus: `teachtext-da-findfile`, the same every
  pixel]. Not yet: an activate event's edit text, the caret's blink.

## The dialog's TextEdit record

Probed by [[probe:dlgte]]:

- [[measured]] A new dialog's record (`textH`) holds its first edit item
  from the start, shown or hidden: the item's own handle as its text,
  its rect as the view, its destination as wide again to the right
  (63..250 makes 63..437), its lines worked out. `SetIText` of that
  handle sets its length; of another, nothing. `SelIText` moves the
  record to the item chosen the same way. Programs read it: Apple's
  Campus Installer measures an edit item's text by `nLines` after
  `TECalText`, then makes the item static text that tall [corpus:
  `apple-campus-installer-...`, the same every pixel].
- [[measured]] With no edit item the record's view and destination are
  the port's rect, and its text a handle the Dialog Manager gave up --
  whose master pointer the next item's control took. MacLoom now gives
  it up as the ROM does, and the master pointer is reused the same way:
  20 of 20 records agree.
- [[documented]] `ParamText` keeps its strings as handles in `DAStrings`
  ($AA0), where programs read them (the Campus Installer substitutes
  `^0` itself) [Inside Macintosh I-421]. `HideDItem` and `ShowDItem` add
  and take away 16384 from an item's left and right, erasing and updating
  its place, a control hidden or shown with it [IV-59]. `ErrorSound` keeps
  its procedure in `DABeeper` ($A9C) [I-411]; MacLoom's alerts do not yet
  call it.
- [[observed]] `DrawDialog` draws the window's other controls, made by
  `NewControl` (500 Supreme's scroll bar), as `DrawControls` does; `CNTL`
  items are made from their resource, `PICT` items drawn by
  `DrawPicture` (Big Race USA's patcher) [corpus: the same every pixel].

## Implementation

`crates/macloom-toolbox/src/managers/dialog.rs`. An alert's stage comes
from `ANumber` and `ACount` and its `ALRT`'s stage nibbles (the first in
the low four bits [inferred: every stage in the probe's alert is the
same]). Not yet: the mouse in a dialog, typing into edit text, user item
procedures, alert sounds; `ModalDialog` stops the
run, saying so, when nothing would ever end it.
