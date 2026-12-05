---
kind: topic
name: Low memory
probes: [lowmem]
source: crates/macloom-machine/src/lowmem.rs
---

Below the System heap lie the exception vectors, the system globals and the
trap tables, which programs read and write by address.

## Observed behaviour

On a Mac Plus (ROM v3, 4 MiB) under System 6.0.8, as an application's `main`
begins:

- [[measured]] Low memory is `$0000`-`$13FF`: `SysZone`, the System heap, is
  `$00001400`. [[probe:lowmem]] keeps every byte of it, twice -- as `main`
  begins and after the Toolbox is started -- and every byte repeats from one
  recording to the next but `Time`'s (`$020C`), which comes from the host's
  clock under MAME.
- [[measured]] `MemTop` `$00400000` (4 MiB), `ROMBase` `$00400000`, `ROM85`
  `$7FFF`, `ScrnBase` `$003FA700`, `CurrentA5` `$003FA6C8`, `ApplZone` and
  `TheZone` `$00023A4C`, `CurApName` and `FinderName` "Probe". Each global's
  value is in `crates/macloom-machine/src/lowmem.rs`.
- [[measured]] Booted from the hard disk, `ApplZone` is `$00025196`: the
  boot leaves 5962 bytes more in the System heap [[probe:sysmaphd]].
- [[measured]] What the boot leaves in the System heap, not the
  application's zone: the File Manager's drive queue ($1822, $1864, the
  hard disk's $316A), FCB buffer ($1DC4; $350E from the hard disk), WDCB
  table ($2C88; $43D2) and VCB ($5CCA; $7414) [[probe:fsdata]]
  [[probe:fsdatahd]]; the System file's map ($1FF76, its master pointer
  $1498; $216C0 and $1494) and every resource with `resSysHeap`
  [[probe:sysmap]]. MacLoom puts the first two at the Mac's addresses and
  the rest past $8000 [[inferred]]. Disk Copy 4.2 shows `CompactMem`'s
  answer as its "Total available space": once 17190 bytes short of the
  Mac's, now 86 [[observed]]. MacLoom's stretch of the System heap is a
  zone of its own, compacted and reused as the Mac's is; `,SYS`
  allocations and MacLoom's own scratch room come from it.
- [[measured]] Master pointers: 64 to a block, given out from the block's
  top down; `MoreMasters` adds a block (264 bytes of the heap) whose top
  one is given next, before any left in the older blocks; a disposed
  handle's master pointer is the next given [[probe:moremasters]]. The
  block goes low, relocatable blocks moved out of its way, as any
  nonrelocatable block does. AutoLaunch Pro calls
  `MoreMasters` four times and later jumps to an address a heap pointer
  makes [[observed]].
- [[measured]] As `main` begins, the application zone ends $4BF4 above
  `ApplZone`, from floppy and hard disk alike ($28640 from a floppy), and
  `zcbFree` is $FC2 [[probe:sysmap]] [[probe:sysmaphd]]: the zone the
  Segment Loader makes, grown once for the code it loads. That growth is
  the probe's own, not a size every program starts with: `InitApplZone`
  makes 6K ($1800), and AutoCat's zone ends at $2698A until its 67K
  CODE 1 grows it by just that, rounded to a kilobyte, to $3718A
  ($41087C, its `bkLim` written) [observed]. MacLoom no longer grows
  the zone at launch; a program's code grows it as it is read in. `SegHiEnable`
  ($BB2) is $FF, so `LoadSeg` moves each unlocked segment high
  (`MoveHHi`) before it locks it ($40F456); CODE 1 then lies at $2544C on
  both machines. `UnloadSeg` only unlocks ($40F4E0).
- [[measured]] Compaction, purging and growth: a nonrelocatable block is
  made low, the movable ones in its way moved up; a locked block stays
  [[probe:compact]].
  [[read out]] `MaxMem` compacts and purges without growing and answers
  in A0 the room the zone can still grow by ($41003C); `StackSpace` is the
  stack pointer less the zone's end ($41009E); `NewPtr` and `NewHandle`
  make no size check -- a huge request is refused only once the zone is
  grown, purged and compacted ($4106FE). [[observed]] Jam Session asks
  for $7FFFFFFF bytes and goes on when told there is no room.
- [[observed]] What MacLoom moves under a program it must find again:
  programs unlock running code (Labyrinth), keep the item list a
  `CheckLoad` patch moves (the Anubis installer), make TextEdit records in
  zones of their own (Apple Personal Diagnostics) and regions on the stack
  (Virtus VR). A handle's zone is its master pointer less the relative
  handle in its block's header ($410470), never assumed to be the
  application's.
- [[measured]] Every block the Toolbox makes counts: where a program's
  handles land follows from it [[probe:compact]] [[probe:moremasters]].
  Before the program's map is read, the launch makes seven empty
  handles: the System's `proc` -16497 and -16498, then `InitAllPacks`'s
  packages 0, 2, 3, 6 and 12, kept in `AppPacks` ($AB8, 0 to 7) and at
  $BC8 (8 to 15) [[read out]] ($40FF2E, $416FB2). 4, 5 and 7 are the
  ROM's on a Plus; MacLoom leaves their places nought and answers them
  itself. `InitGraf` makes `wideOpen` inside the QuickDraw globals, not
  the heap ($4087C4). `OpenRgn` takes a 256-byte buffer until
  `CloseRgn` ($40BD7A); a region operation worked out in full takes a
  handle twice the two regions' sizes ($40C08E). System 6.0.8's
  `InitWindows` calls `InitMenus`, which makes the menu list; the
  program's own `InitMenus` keeps it ($ABC0, $11AFE in the Mac's RAM).
- [[measured]] A probe's RAM dump is taken after it ends: `ShutDown`
  ($6374 in the System heap) has moved and changed the heap by then
  (the Window Manager port's clip opened wide among them).
- [[measured]] `WindowList` is `$FFFFFFFF` before `InitWindows`, not nil, and
  0 after; `MenuList` is 0 before `InitMenus`.
- [[measured]] The exception vectors: the ROM's handlers ($401128 on for
  2 to 11, $40113C for most of the rest, $401140 for interrupt levels 4
  to 7), level 1's the System's own in RAM ($8D96), level 2's and 3's the
  VIA's and SCC's ($401A84, $401AB4) [[probe:lowmem]]. [[observed]] Jam
  Session reads nil plus 108 -- level 3's high word, $0040 -- as a
  window's kind when none is open, and puts the arrow back when it is
  above nought. MacLoom writes the Mac's values but for the exceptions
  it catches itself (2 to 9) and the TRAP instructions' (32 to 47).
- [[measured]] `HWCfgFlags` ($B22) is $C000: a SCSI port (bit 15) and the
  clock chip (14). Apple HD SC Setup tests the SCSI bit before it looks
  for drives; with nought it said the Mac had no SCSI connector.
- [[measured]] `Ticks` is 795 as `main` begins and 837 once the Toolbox is
  started: the emulated machine's own count.
- [[read out]] At power-on the ROM fills all of RAM with $FF before it
  sizes it ($400352). [[observed]] In every Mac RAM dump taken under a
  program (20 of them), its heap above what has been used is still $FF;
  below its stack, the space the boot used before it mostly is not.
  MacLoom fills the application heap so, not the stack: Tara's
  unanswered `$AA32`, which reads a result never written from the stack,
  is the Mac's only so. No program's first screen changes by it.
- [[refused]] `MemTop` as "the size of the application's stack": written
  first from memory; its value, 4 MiB, is the end of RAM.

## Nuances

- What a probe finds as `main` begins is not quite what the Segment Loader
  left: Retro68's start-up code runs first, and what it changes is not yet
  known.

## Inside the ROM

The Memory Manager lies at $40FE00-$410E00. Read so far: `Compact`
($4107B2), `MakeSpace` ($410662; no growth and no grow-zone call when D2
is nought), `BkAlloc` ($4106FE), `MaxMem` ($41003C), `StackSpace`
($41009E), `MoveHHi` ($41028C; it compacts the whole zone, $41045A) and
the Segment Loader's `LoadSeg` and `UnloadSeg` ($40F456, $40F4E0).
MacLoom's zone (`crates/macloom-toolbox/src/managers/memory.rs`) is a
fresh implementation of what these do, cited by address.

- [[read out]] [[measured]] `MoveHHi` works in the stack. System 6.0.8's
  patch ($8E4E in the System heap) calls the ROM's code at $410290, so it
  runs 80 bytes below its caller's SP: the exception's frame and the OS
  dispatcher's saves (32), the patch's (8), and its own registers (40).
  Below that it makes a buffer: the room down to `HiHeapMark` ($BAE),
  capped at the block's size plus 1024, less 896. Under the buffer go 18
  bytes of its own. If the block can't go straight into the free block at
  the top, it goes through the buffer a piece at a time, last piece
  first, so the block's own bytes stay in the stack. `LoadSeg` calls it
  from 24 bytes below the segment number it was given. On the Mac,
  AppDisk's CODE 1 is left 3 KiB under its stack base, where an
  uninitialized local of AppDisk's has bit 3 set. That skips AppDisk's
  "requires System 7.0" alert.

- [[read out]] The allocator's walk for a free block ($4106A2) joins each
  free block to the free ones after it by their headers' sizes: a free
  block whose header is nought is joined to itself for ever, and the Mac
  hangs. MacLoom stops there (`Stop::Hang`) rather than spin. Virtus VR
  reaches it in MacLoom: a block's header is nought after its first
  picture is drawn. The Mac never gets that far [observed: its trap log].
  Its `DrawPicture` (tick 701) plays a version 2 `PackBitsRgn` ($99): an
  8-bit pixmap, 360 by 188, with a 256-entry table. The picture goes into
  an offscreen port (`SetPortBits`: 48 bytes a row, 188 by 360). The
  System unpacks it row by row (`UnpackBits`) into an 8,648-byte buffer
  (46 bytes a row), then calls `StdBits`, and an address error follows
  (tick 745). The same picture drawn to a window does not fail
  [[probe:pixbig]]. What faults inside `StdBits` is not yet found.

## Implementation

`crates/macloom-machine/src/lowmem.rs`.
