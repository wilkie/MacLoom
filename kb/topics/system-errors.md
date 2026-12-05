---
kind: topic
name: System errors, retrace tasks and sound
probes: []
source: crates/macloom-toolbox/src/managers/syserror.rs
---

What happens to a program between its traps: the System Error Handler's
alert, the 68000's exceptions that lead to it, the tasks the retrace
interrupt runs, and the Sound Manager's channels.

## The system error alert

Grounded by the corpus, the Mac Plus under System 6.0.8:

- [[observed]] A trap the Plus lacks (`_Unimplemented`, `SysError` 12)
  shows "Sorry, a system error occurred." and, below it, "unimplemented
  trap", a bomb and a Restart button, and the Mac waits there
  [corpus: `macbrickout-...`, `megasimpsonhomer-...`, the same every pixel].
- [[read out]] The alert comes from the System file's `DSAT` 2: records of
  an ID, a length and data -- alerts (by error, $7FFF any other: two texts,
  an icon, a procedure, buttons), texts (where they begin, a C string, `/`
  a new line), icons (a rectangle and 32 by 32 bits), procedures (68000
  code) and buttons (a count; each a title's record, a rectangle, a
  procedure). The procedure the generic alert names reads `DSErrCode`
  ($AF0) and draws the error's name from its own table at (130, 122):
  1 bus error, 2 address error, 3 illegal instruction, 4 divide by zero,
  5 CHK error, 6 numeric overflow, 10 coprocessor not installed, 12
  unimplemented trap, ... -- "error type" and the number otherwise.
- [[measured]] The box is `DSAlertRect`, (64, 32, 190, 480): erased,
  framed, framed again three pixels in with a pen two square.
- [[read out]] A button's title is drawn from 4 right of its rectangle's
  left and 14 below its top -- not centred -- then the rectangle framed
  round (16 by 16) (the ROM at `$4013B0`). Where `ResumeProc` ($A8C) is
  set (`InitDialogs`' argument), the alert takes the buttons of the record
  after its own (`$4012BE`): the System's adds Continue beside Restart.
  Then the arrow is set and `ShowCursor` called -- a hidden cursor shows
  -- and the ROM waits for the mouse button (`$4013DC`) [observed:
  Analytica's unimplemented trap, the same every pixel].
- MacLoom draws the box, texts, icon and buttons itself, and runs the
  System's procedure as guest code (no ROM code). The run ends at the
  alert. Not yet: a text's further lines' spacing (16 pixels, inferred).
- [[observed]] The handler draws though the program has no QuickDraw yet,
  with globals of its own (the Fallout character editor's address error,
  before its `InitGraf`), over the screen as the boot left it: the desktop
  pattern inside the screen's rounded rectangle, black outside, no menu
  bar, the arrow cursor showing (hidden at launch, shown by the alert's
  `ShowCursor`) -- which MacLoom now paints at launch.
- [[read out]] The handler always draws with its own QuickDraw globals,
  never the program's (the Plus ROM, $401234). It points A5 just under SP
  and calls `InitGraf` there, keeping `QDExist` ($8F3) as it was. It
  draws in a port of its own. AutoCat's address error comes after its
  start-up has filled its A5 world but before its `InitGraf`, so the
  program's globals there are garbage. MacLoom now draws the alert the
  same way.
- [[observed]] A package the System has not (`_Pack8`, Apple events, on
  6.0.8) is the handler's error 17 and the package's number: 25, whose
  text is "out of memory" (Slippy). MacLoom answers 4, 5 and 7 itself, as
  the Plus keeps them in ROM.

## The 68000's exceptions

- [[observed]] A Plus shows the alert for an exception, its error the
  vector's number less one: "address error" (Kye, Adventure Island,
  Country House), "coprocessor not installed" for an F-line instruction
  (Consecutive Four). MacLoom's vectors 2 to 9 lead to the alert, and an
  F-line word anywhere but at its own stub's address is error 10 -- a
  68881 instruction ($F2xx) falls among the stubs' numbers, and ran one.
- [[read out]] On a Plus a trap from $AA00 up (Color QuickDraw's) wraps
  into the 512-entry table and runs the trap there with the wrong
  parameters, as MacLoom now does: `NewCWindow` ($AA45) is `Frac2X`,
  which writes an extended where the program's `wStorage` points --
  Kye's and iPuzzle's an odd address, the address error -- and
  `GetNewCWindow` ($AA46) is `X2Frac`; `GetGDevice` ($AA32) is
  `FlushEvents`' own code (Tara) [measured: `fixmath`, the conversions];
  `GetCTable` ($AA18) is `FixATan2` [measured: `fixatan2`].
- [[observed]] Adventure Island and Country House call `GetCTable(128)`,
  then `StdRect` ($AAA0) with its answer for the rectangle's address.
  `FixATan2` pops eight bytes for `GetCTable`'s two, its x's low word a
  stale word of the stack left by an earlier trap's own pushes -- the
  ROM's dispatcher's on the Mac, an exception frame's SR in MacLoom
  ($2002). The Mac's angle came out odd, and `StdRect` met the address
  error; MacLoom's is even, and the programs run on to their own call of
  `_Unimplemented`, error 12. Not repeatable without the ROM's stack.
- [[measured]] Consecutive Four's `GetNewCWindow` leaves its stack six
  bytes off, and returns to $800000, the SCC's read space, which reads
  as harmless instructions to $BFFFFF (`iospace`); at $C00000 the IWM's
  reads are the floppy's bytes as they pass the head, each read another
  ($9A, $D5, $FA, $FF ... two recordings apart), which no run can repeat.
  The Mac met an F-line word among them. MacLoom reads $FF throughout
  the IWM's space, and shows the Mac's alert [measured: `iospace` `far`].
- [[measured]] A write anywhere from the ROM to the VIA's space --
  $400000 to $DFFFFF: the ROM and its copies, the space past it, the
  SCC's read and write spaces, the IWM's -- is lost, with no fault
  [[probe:iowrite]]. AutoCat's start-up adds into the longs a table it
  misreads names, these among them, and runs on to its address error;
  MacLoom stopped at the first.
- [[observed]] Unicycle's `NewPixPat` ($AA07) and `MakeRGBPat` ($AA0D) are
  `SndNewChannel` and `Count1Resources` on a Plus, called with its colour
  and saved registers for arguments: its return goes to $340002, the
  heap's free space. Run on, it went to $0E500002 in MacLoom -- $500002,
  past the ROM, which reads nought to $7FFFFF but for $420000's $FFFF and
  $440000's $AAAA [measured: `iospace` `far`] -- and through the SCC's
  spaces to the IWM's, "coprocessor not installed" as on the Mac.

- A program's own runtime may call `SysError` as Pascal would, its error
  pushed where the trap takes D0 (Kognix's installer, MPW's start-up code
  unpacking its jump table, takes that branch in MacLoom and not on the
  Mac: something it reads differs, not yet found).

## Vertical retrace tasks

- [[documented]] `VInstall` and `VRemove` keep tasks in `VBLQueue` ($160);
  each tick every task's `vblCount` not nought is counted down, and one
  reaching nought runs, A0 the task -- again only if it sets its count
  again [Inside Macintosh II-349]. MacLoom runs them at the tick between
  the guest's instructions, not while interrupts are masked or a task is
  running. Labyrinth's game runs on them, the same as the Mac every pixel.

## Sound

- [[documented]] The Sound Manager's calls (`SndNewChannel`,
  `SndDoCommand`, `SndDoImmediate`, `SndPlay`, `SndControl`,
  `SndAddModifier`, `SndDisposeChannel`) as Inside Macintosh V-473 gives
  them, channels real records in the program's memory. Silent: MacLoom
  makes no sound yet, so a sound is over as it begins, and a callback
  command calls its routine at once.
- [[measured]] `SysBeep(n)` keeps the program waiting n ticks and three
  more, the same every time (`beeptime`, 0 to 120).
- [[measured]] A channel of `waveTableSynth` (3) hangs the Plus: the
  `sndchannels` probe's run of it never reaches its next record, and Indy
  PPC, which makes four, never draws its menu bar -- the bare desktop for
  as long as the oracle runs. Its registers and RAM read out at the end
  (`STATE_OUT`, `scripts/oracle/dump-records.lua`): 2,684 VBL interrupts
  nested on the stack, one a tick, each caught at $401B20 just after it
  lowers the mask, `Ticks` going on. What catches them is not seen; most
  likely Timer 2's interrupt, never cleared, which `Lvl1DT` gives the
  System's Time Manager [[inferred]]. MacLoom stops there,
  `Stop::Hang`, the screen as it is.
- [[observed]] "Welcome to Macintosh." -- the startup alert, `DSAT` 0's
  alert 40 (its text -20101, its icon -16396, the happy Mac) -- is still
  on the screen as a program begins, until its `InitWindows` paints the
  desktop: Cluster Works and Tic-Tac-Mac, which find the Plus wanting and
  quit at once, leave it there on the Mac. MacLoom draws it at launch as
  it draws the error alerts, and puts back all but the screen.
- [[measured]] A program starts with the cursor hidden once (`CrsrState`
  -1, `CrsrVis` 0), after a floppy's boot or the hard disk's; `InitWindows`
  shows it [[probe:crsrlaunch]] [[probe:crsrlaunchhd]]. The error alert's
  `ShowCursor` so shows it for a program that crashes before
  `InitWindows` -- but not for Apple Media Tool, which hid it once more
  (`$AA52`, `HideCursor` wrapped) and stays at -1 under its Segment
  Loader error, no arrow, on the Mac as on MacLoom.
- [[measured]] `ExitToShell` and the relaunch leave the level as the
  program left it: -2 stays -2, 0 stays 0 [[probe:crsrrelaunch]]
  [[probe:crsrrelaunch0]]. Cluster Works and Tic-Tac-Mac, quitting before
  `InitWindows`, never show it; SimRabbit, anarcho, Joliet Volume Access
  and Make Absynth, after, keep it up between launches.

## Implementation

`managers/syserror.rs`, `managers/vbl.rs`, `managers/sound.rs`; the
exception vectors and their F-line word in `mac.rs` and `launch.rs`.
