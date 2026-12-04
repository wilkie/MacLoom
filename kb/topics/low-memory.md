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
  Mac's, now 86 [[observed]] -- MacLoom neither purges nor compacts.
- [[measured]] Master pointers: 64 to a block, given out from the block's
  top down; `MoreMasters` adds a block (264 bytes of the heap) whose top
  one is given next, before any left in the older blocks; a disposed
  handle's master pointer is the next given [[probe:moremasters]]. Where
  the Mac puts the block -- low, moving relocatable blocks up -- MacLoom
  does not follow: it goes at the heap's end. AutoLaunch Pro calls
  `MoreMasters` four times and later jumps to an address a heap pointer
  makes [[observed]].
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

Not yet read.

## Implementation

`crates/macloom-machine/src/lowmem.rs`.
