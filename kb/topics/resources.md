---
kind: topic
name: The Resource Manager's maps
probes: [resinfo]
source: crates/macloom-toolbox/src/managers/resmap.rs
---

How resources are kept in memory, for the programs that look: the maps,
`ResLoad`, empty handles, and `CheckLoad`.

## Observed behaviour

- [[documented]] Each open file's map is read into a handle: the file's
  header copied into its first 16 bytes, the next map's handle at 16, the
  file's reference number at 20, attributes at 22, the type and name lists'
  offsets at 24 and 26; each reference 12 bytes -- ID, name offset,
  attributes, a 3-byte data offset, and the resource's handle in memory.
  The maps are chained from `TopMapHndl` ($A50), the System's in
  `SysMapHndl` ($A54) [Inside Macintosh I-128]. MacLoom keeps them so,
  from each file's own map bytes (the data offsets the file's own), the
  handles it makes written into them.
- [[measured]] A resource with `resSysHeap` (64) is read into the System
  heap; a loaded resource's master pointer flags are the resource bit
  ($20), locked ($80) for `resLocked` and purgeable ($40) for
  `resPurgeable` -- MBDF 0's $A0, KCHR 0's $60 [[probe:sysmap]].
- [[read out]] Before it reads in a locked resource, the Resource Manager
  calls `ReserveMem` for its size, in the System heap or `TheZone`
  ($414136-$414176), so the block is made low and what is in the way is
  moved up. AutoCat's locked CODE 1 (67K) lies just above the master
  pointers on the Mac, its resource map moved above it; MacLoom put it
  above the map until it did the same [observed].
- [[read out]] Opening a file preloads, where `ResLoad` is true, each
  resource its map marks `resPreload` (4), in the map's order, each
  through `CheckLoad`'s table entry ($4134AE, $414130) -- so a program's
  patch sees them. The application's own file is opened so as it
  launches: SimpleText's locked CODE 1 is read in, reserved low, before
  the program runs (the Mac's `ReserveMem` from $414176 comes before its
  first `LoadSeg`) [observed: its trap log].
- [[read out]] The ROM's `CheckLoad` reads the reference's attributes:
  a locked resource's room reserved, `resSysHeap` in the System heap, the
  master pointer's flags its attributes'. `ReserveMem` may move the map,
  so it hands A2 and A3 back moved with it ($414154, $4141A6, $4141B0):
  BBEdit Lite's patch calls it, then reads the handle through A2.
- [[measured]] A new window's standard definition procedure, `WDEF` 0, is
  the ROM's (its master pointer's flags $20, not locked), not the System
  file's [[probe:sysmap]] -- `ROMMapInsert` puts the ROM's map ahead of the
  System's [Inside Macintosh IV-19]. MacLoom has none of Apple's ROM: it
  reads the System file's `WDEF` 0 into its ROM space, past its stubs,
  where it is read and run but takes nothing from the heap; a trap reads
  the ROM as the Mac's do (the WDEF's patterns are in its code).
- [[measured]] `ResLoad` ($A5E) is $FF at launch [[probe:lowmem]]. While a
  program sets it false, a resource not yet in memory is given as an empty
  handle -- its master pointer nil, flags and all: they are set when the
  data is read. `LoadResource`, or `GetResource` with `ResLoad` true again,
  reads it into that handle [read out: the Plus ROM's `CheckLoad`].
- [[read out]] Every resource is loaded through `CheckLoad`, the OS trap
  table's entry $FC ($414130 jumps through $7F0): A2 the resource's
  reference in its map, A3 its type's entry, A4 the map's handle; it reads
  the data where `ResLoad` allows, makes an empty handle where it does not,
  sets the handle's flags, and gives the handle in A0 and the reference.
- [[observed]] A program may patch it: Kognix's installer (Aladdin's
  decompressor, "ALADDCMP") reads each resource's first bytes itself, from
  the file, at the map's data offset and the reference's, and decompresses
  what it finds compressed ("ADCR") into the handle; the rest it passes to
  the original. Where $FC is patched MacLoom loads each resource by calling
  the patch so; the patch's call to the original reaches MacLoom's own.
  Kognix's first dialog is then the same as the Mac's, every pixel. Its
  decompression, run as 68000 code, takes some 1,000 ticks on MacLoom's
  clock (`kb/topics/clock.md`), so its entry runs 3,000 ticks, not the
  usual 600 -- within the Mac's 90 seconds less its boot.
- [[measured]] `SetResInfo` ($A9A9) changes a resource's ID and name in
  its map; a nil name leaves the name. A protected resource is left
  alone, `resAttrErr` (-198); a handle no resource's, `resNotFound`
  [[probe:resinfo]].
- [[measured]] `SizeResource` of a resource added or changed, not yet
  written, is its handle's size; `MaxSizeRsrc` ($A821) answers as
  `SizeResource` does, -1 and `resNotFound` for a handle no resource's
  [[probe:resinfo]].

- [[measured]] A resource asked for by ID that is not there --
  `GetResource` or `Get1Resource`, its type there or not, `ResLoad` true
  or false -- is nil with `ResError` 0, not `resNotFound`; by name
  (`GetNamedResource`, `Get1NamedResource`) it is -192
  [[probe:resmissing]]. Vision's code loader goes on past a `CCOD` it
  lacks so.

- [[read out]] Opening a resource file clears every reference's handle
  in the map read into memory, whatever the file kept there ($4134A6),
  before the preloaded resources are read. Artlantis's file kept a stale
  handle in each; its `CheckLoad` patch followed one where MacLoom had
  copied the map as it was.

## Implementation

`managers/resmap.rs` (the maps, `CheckLoad`, loading through a patch);
`managers/resource.rs` (the calls).
