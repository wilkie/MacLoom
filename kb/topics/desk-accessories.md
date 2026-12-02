---
kind: topic
name: Desk accessories
probes: []
source: crates/macloom-toolbox/src/managers/device.rs
---

The desk accessories of the Apple menu: drivers (`DRVR` resources in the
System file), opened by the Desk Manager and given their events by it.

## Observed behaviour

Not yet probed on their own; grounded by the corpus, TeachText on a Mac
Plus under System 6.0.8:

- [[measured]] The Apple menu, held down: "About TeachText...", a line,
  then the System's desk accessories by name, sorted -- Alarm Clock,
  Battery, Calculator, Chooser, Control Panel, Find File, Key Caps,
  Scrapbook (`AddResMenu`; its `.`-names left out) [corpus:
  `teachtext-apple`, the same but for the caret].
- [[measured]] Calculator chosen: `OpenDeskAcc` opens its driver, whose
  open routine makes its window (rounded, `rDocProc`) and draws its keys;
  TeachText's window is deactivated, the Calculator's activated and
  updated -- through `GetNextEvent`, which gives a desk accessory's window's
  events to it (`SystemEvent`) [corpus: `teachtext-calculator`, the same
  every pixel].
- [[measured]] The Calculator asks the Script Manager (`_ScriptUtil`,
  `$A8B5`) for `IntlScript` and `GetScript(Roman, 16)`.
- [[measured]] A press in it: TeachText's `FindWindow` says `inSysWindow`,
  and `SystemClick` gives the press to it (`accEvent`) [corpus:
  `teachtext-calculate`]. Its arithmetic is SANE's (`PACK 4`), which a Plus
  keeps in ROM, not the System file: MacLoom's own ([[sane]]); 7 + 8 = shows
  15 as on the Mac, every pixel.

## The others

Each opened from TeachText's Apple menu and compared [corpus:
`teachtext-da-*`]:

- [[measured]] Battery, Key Caps and Find File: the same as the Mac, every
  pixel (Battery and Key Caps but for TeachText's caret). The Control
  Panel: the same -- its stop alert, the oracle's disk having no Control
  Panel files.
- [[measured]] The Scrapbook: the same. It makes its file (`CreateResFile`
  -- an empty map, 286 bytes) and adds a resource to it (`AddResource`).
  Its window is invisible in its `WIND`, as the Alarm Clock's is, and it
  shows neither: `OpenDeskAcc` shows a desk accessory's window after its
  open routine [measured: both appear on the Mac].
- [[measured]] The Alarm Clock: the same but for one digit of the
  seconds. MacLoom's clock is the Mac's -- the recording keeps its `Time`
  and its phase, and MacLoom's goes on at the same ticks -- but the Alarm
  Clock redraws on its own period from when it was opened, and the Mac
  opened it later, reading it from its floppy. It needs `PACK 7`
  (`NumToString`, MacLoom's own: the Plus keeps it in ROM),
  `SecondsToDate`, `DrawPicture`.
- [[measured]] The Chooser: the same but for its AppleTalk buttons. It
  calls the AppleTalk LAP Manager through `LAPMgrPtr` ($B18), which the
  System installs as it boots; MacLoom has none, says so (-1), and the
  Chooser leaves its Active/Inactive buttons off the window.

## Implementation

`managers/device.rs`: the unit table (`UTableBase`, made when first
wanted), a DCE per driver, its routines run as guest code -- A0 the block,
A1 the DCE, `jIODone` MacLoom's return address. [[inferred]] from Inside
Macintosh I ("The Desk Manager", "The Device Manager"): `SystemTask`'s
`accRun`, `SystemEdit`, `SystemMenu`, `SEvtEnb` $FF, 48 unit table
entries. `SystemClick` drags a desk accessory's window (within the screen
4 pixels in, below the menu bar) and closes it by its close box
(`ChangedResource`, by which the Calculator saves its place, keeps the
change in memory, the file not yet written). `Control` and `Status` (`$A004`, `$A005`) run an open
driver's routine; to the ROM's own drivers, which MacLoom does not have
(the Campus Installer asks `.Sony`, -5, for its media icon), and any
driver not open, `notOpenErr`. Not yet: the ROM's own drivers in the
unit table.
