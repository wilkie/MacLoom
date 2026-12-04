---
kind: topic
name: The environment
probes: [environs, gestalt, xpram, initzone, hugealloc]
source: crates/macloom-toolbox/src/managers/trap_manager.rs
---

What a program is told of the machine and System it runs on.

## Observed behaviour

On a Mac Plus under System 6.0.8, [[probe:environs]]: `SysEnvirons` asked
for versions 1 and 2. 2 records, both agreeing.

- [[measured]] The record: the version asked for, back; machine type 2
  (`envMacPlus`); System version $0607 -- 6.0.8 reports itself as 6.0.7;
  processor 1 (68000); no FPU; no Color QuickDraw; keyboard type 3 (the
  Plus's); no AppleTalk driver (0); the System's folder as working
  directory $8023. The result is `noErr`.

## Gestalt, and the machine at launch

- [[measured]] `Gestalt` on the Plus under 6.0.8 [[probe:gestalt]]: `sysv`
  $0607 (6.0.8 says 6.0.7), `mach` 4, `proc` 1, no FPU or MMU, `qd` 0,
  `ram` 4 MB, `kbd` 3, `hdwr` $3891; an unknown selector -5551, A0 an
  address in the System heap whatever it held before: $6626 booted from
  the floppy, $7D70 from the hard disk [[probe:gestalta0]]
  [[probe:gestalta0hd]]. A program that reads the response anyway sees
  its bits: Absynth's manual takes $7D70 for an `'os  '` without
  temporary memory, where $6626 would have sent it to `TempNewHandle`.
  `tabl` and `xttt` are the Mac's own table addresses (a known gap);
  `te  ` 4 (styled TextEdit, which Big Race USA's patcher then uses),
  `tmgr` 3, `ser ` 0; `sysa`, `pcmc`, `fold`, `fndr`, `expm`, `cmnu`,
  `mbar`, `dlog`, `ctbx`, `evnt` unknown.
- [[measured]] `Random` is Park and Miller's: the seed times 16807 modulo
  2^31 - 1, read unsigned; the low word answered [[probe:random]].
- [[inferred]] A launch leaves `Ticks` at 2400 (a Plus has counted forty
  seconds by then) and `Time` a date (1 January 1990): never nought, which
  a program seeding `Random` from them takes for ever (500 - Cards).
  `WWExist` and `QDExist` $FF [measured: `lowmem`].

- [[documented]] The Memory Manager's smaller calls, each as Inside
  Macintosh II gives it: `MaxMem`, `GetZone`, `HandleZone` (always the
  application's zone, where MacLoom keeps every block), `SetGrowZone` (kept,
  not yet called), `NewEmptyHandle`, `ReallocHandle`, `EmptyHandle`.
  MacLoom's heap gives blocks from its end while there is room, then from
  the first gap disposed blocks left -- a program that makes and disposes
  regions all its life (the Labyrinth readme) runs on. `UnloadSeg` makes a
  segment's jump table entries unloaded again; `LoadSeg` returns six bytes
  before its return, which is a jump table entry's `JMP` -- or wherever a
  program's own segment loader pushed it (Labyrinth's). The table it
  patches is above the A5 of the moment, not the launch's: the ROM's adds
  `CurJTOffset` to the A5 register ($40F47A), and Apple Personal
  Diagnostics' demo makes itself another world, A5 $8004C1B0, before its
  first call through it -- MacLoom's, patching the launch's table, looped.
- [[documented]] The Resource Manager's indexed calls: `CountResources`,
  `GetIndResource`, `CountTypes`, `GetIndType`, and their `1` forms for the
  current file alone [Inside Macintosh I-118, IV-15]: the files from the
  current one down, each file's resources in its map's order. `RealFont`:
  whether the family has the size itself. `GetAppParms`, and
  `AppParmHandle` made at launch: message 0, no files. `CmpString` and
  `UprString`, folding ASCII only, not yet probed. `NewString` and
  `SetString`. `GetWVariant`: a window's variation code, the high byte of
  its `windowDefProc`.
- [[measured]] `FSFCBLen` ($3F6) is 94 [[probe:lowmem]]: runtimes divide
  a reference number by it (Mechanical Anarchy's divided by nought).
  `StackSpace` is the room from the stack pointer down to the heap's top;
  `SetZone` sets `TheZone`; `InitResources` answers the System file.
- [[measured]] `Lo3Bytes` ($31A) is $00FFFFFF [[probe:lowmem]]: programs
  strip addresses with it (Labyrinth, whose mask was nought until MacLoom
  set it, and its windows' definition handles with it). `GetOSEvent` and
  `OSEventAvail` take from the event queue alone.
- [[documented]] `Munger` (`$A9E0`) searches a handle's bytes for a
  target and replaces the first found, its special cases (no target: the
  bytes at the offset; no replacement: where it was found) as Inside
  Macintosh I-468 gives them; not yet probed.
- [[measured]] `HeapEnd` ($114) is $28640 as a program begins
  [[probe:lowmem]]: the application zone's end, which its header's
  `bkLim` holds too. MacLoom keeps the zone's 52-byte header before its
  first block, its end there, further as blocks reach it, and at
  `ApplLimit` after `MaxApplZone` [[documented]] (Inside Macintosh II-30).
  Super Munchers measures its heap from `bkLim` and `PurgeSpace` before it
  starts. `PurgeSpace` and `PurgeMem` purge nothing: what is free is what
  there is.
- [[measured]] `SetPtrSize` ($A020) shrinks a block where it is and grows
  it only into free room after it: a block with another just after it
  stays as it was, `memFullErr` (-108) in D0 and `MemErr` [[probe:trapflags]].
  The Apple Installer's resource decompressor sizes its buffers so.
- [[measured]] `SoundDispatch` ($A800) is there on the Plus: System 6.0.8
  installs it [[probe:trapsurv]], and answers the Sound Manager 2.0, MACE
  1.0, sound input 1.0 final, and no input device (`siBadSoundInDevice`,
  -221); `SPBOpenDevice` of any name, nil too, `siBadDeviceName` (-228),
  the reference number left as it was [[probe:snddispatch]]. Acta 7 asks
  it at start.
- [[read out]] Its dispatcher (in RAM, from the System) takes D0's low
  word for a manager -- a table of nine through `ExpandMem`, 0 to 32: its
  own (0), the MIDI Manager's (4, unset), the Sound Manager's (8), MACE's
  (16), sound input's (20) -- and the high word for the routine, which
  pops its own arguments: the glue's count in the top byte is never read.
  An unset manager answers routine 0, its version, with nought and does
  nothing at all for any other, its arguments left on the stack. The
  dispatcher's routine 0 answers the version of the manager its word names
  (its own, $01002001, for 0) -- Apple's Patch Bay asks so for the MIDI
  Manager's. The Sound Manager's routines go by the low byte through a
  table of 13 without a bound: past it ($20 on), a wild jump
  [[probe:sndbeep]].
- [[measured]] The system beep's state starts at 1. `SndSetSysBeepState`
  ($1C) takes 0 or 1, and anything else is `paramErr`; AutoMask's Krack
  Notes calls it without the argument count ($001C0008) and on the Mac it
  works the same [[probe:sndbeep]].
- [[measured]] `DAStrings` ($AA0 to $AAF) are -1 when a program starts,
  until `InitDialogs` clears them [[probe:lowmem]].
- [[documented]] `MountVol` on the mounted drive answers `volOnLinErr`
  (Inside Macintosh II-103); the empty drive's `offLinErr` is
  [[inferred]], not yet probed.
- [[read-out]] The ROM's version word, at `ROMBase` + 8, is $0075 on the
  Plus (the ROM's bytes 8 and 9); MacLoom's ROM space carries it, the one
  word of its header. Trivia Bingo looks for it, then patches `CheckLoad`
  to decompress its own resources (`dcmp` 128) by calling the Plus ROM's
  internal Resource Manager routines at fixed addresses ($414250, $4141DA,
  $41487A, $4136B4): MacLoom runs no ROM code, so it stops there.
- [[measured]] `Gestalt('a/ux')` is known but answers `gestaltUnknownErr`
  (-5550), A0 nought [[probe:gestalt]]; any undefined selector's -5551
  leaves A0 a System heap address, which Apple Personal Diagnostics took
  for A/UX running, and refused to run.
- [[measured]] The Plus has the clock chip's 256 bytes of parameter RAM:
  `HWCfgFlags` ($B22) is $C000, and `ReadXPRam`/`WriteXPRam` ($A051,
  $A052; D0 count and start, A0 the buffer) read and write them, the
  ROM's answering -87 without that bit ($40FE18). They hold nought but
  `SysParam`'s twenty bytes -- its last four at $08, its first sixteen at
  $10 -- and "Bugs" at $0C [[probe:xpram]].
- [[measured]] `InitZone` ($A019) makes a program's block a heap zone and
  the current one: a 52-byte header, `bkLim` twelve bytes short of the
  limit, a block of `cMoreMasters` master pointers next, the last of them
  the first given out (`hFstFree`), `zcbFree` what is left; a handle then
  made in it has its master pointer and block there, and `FreeMem` answers
  the zone's free bytes [[probe:initzone]]. The System's patch puts a
  routine of its own in the header's `sparePtr`, which MacLoom leaves
  nought; the probe leaves it out.

- [[measured]] `NewHandle` and `NewPtr` refuse a size no heap could
  hold -- -11424 ($FFFFD360), $80000000, $800000, half the machine --
  `memFullErr` and nil; $FFFFFFFF, rounded up past the top, is a block of
  nothing and given [[probe:hugealloc]]. Animation Toolkit asks for
  -11424: MacLoom's sum wrapped, gave a block reaching round memory, and
  the program wrote over everything. (A refused request grows and
  compacts the Mac's zone, `FreeMem` after it more or less than before,
  which MacLoom's heap does not do.)
- [[observed]] Afterburner's start-up code reads exception vector $38
  ($40113C, in the ROM) and compares the word there with `$487A`, a
  debugger's signature. MacLoom has none of Apple's ROM code: the ROM's
  128K past its own stubs reads as nought, so the check fails as it does
  on the Mac, and the program comes down with the Mac's address error; an
  instruction fetched there still stops the run.
- [[measured]] A jump into low memory runs what is there. At nought the
  booted Plus has $00F8, illegal on a 68000, and the System's alert says
  "illegal instruction": Aaron's, BeView's and Virtual's Register, their
  code jumping through a nil pointer, show it on the Mac. MacLoom, whose
  first long is the Plus's, does the same; the first such jump is noted
  (`cpu.wild_jump`, the run tool's `wild jump:` line) for finding what
  sent it there.

## Launching, and returning from main

- [[read out]] The Plus ROM's Segment Loader calls the program's first
  jump-table entry, at its second word, by `JSR` ($40F6D6), D0 to D7 nought
  and A0 to A2 $F80000. A program whose main returns by `RTS` goes back
  into the ROM ($40F6D8), which sets the volume to `BootDrive` and
  launches `FinderName`, as `ExitToShell` does -- not by the trap table.
  BirthAlert, ZipIt Drop Box and Suitcase Launcher return so; MacLoom had
  nothing pushed and jumped to 0.
- [[measured]] Quitting and launching again take 6.83 ticks on the Plus
  once the program is in the disk's cache -- 7 ticks five times in six,
  then 6 -- for Suitcase Launcher, which opens a desk accessory and
  returns: 450 launches, logged by the oracle's `LAUNCH_LOG` (each write
  to `CurrentA5`). The first relaunch took 133. MacLoom charges each
  relaunch the steady time and not the first's.
- [[read out]] The Segment Loader copies the jump table with `BlockMove`
  ($40F69A), the length `CODE` 0's header gives, whatever the resource's
  size. BBEdit Lite 3.0's says 9,184 bytes and holds 1,534, and runs on the
  Mac [observed]. The rest is whatever the heap had after the resource;
  MacLoom gives zeros.
- [[measured]] A program launching its own name with `_Launch`'s
  configuration word negative -- Vanlandingham, for its page flipping --
  is launched again with the alternate screen: `CurPageOption` ($936)
  -1, the VIA's page bits as they were ($48, the main screen and sound
  shown), `BufPtr`, `ScrnBase` and `screenBits` still $3FA700, but its A5
  world below the alternate screen, $8000 lower (`CurrentA5` $3F26C8)
  [measured: `altscreen`]. `SoundBase` is $3FFD00, the main sound buffer.
  A positive word, the alternate sound buffer alone, puts the A5 world
  below that buffer [inferred: Inside Macintosh II-11's layout]. The
  launch leaves TextEdit's hooks as they were [measured: `altscreen`
  `hook`].
- [[observed]] Vanlandingham never calls `TEInit`, and its `TextBox` meets
  the hooks as the boot left them, -1: the Mac's system error 2, "address
  error", over a white screen (see textedit.md). MacLoom shows the same.

## Implementation

`sys_environs` in `crates/macloom-toolbox/src/managers/trap_manager.rs`.
TeachText asks it first thing.
