---
kind: topic
name: The trap tables
probes: [trapsurv, lowmem]
source: crates/macloom-toolbox/src/traps.rs
---

Every Toolbox and Operating System call is an A-line trap, and the trap
dispatcher finds each trap's routine in a table in low memory. Programs read
and write those tables through `GetTrapAddress` and `SetTrapAddress`, so
MacLoom keeps them where the Mac does.

## Observed behaviour

On a Mac Plus (ROM v3, 4 MiB) under System 6.0.8:

- [[measured]] There are two tables of four-byte addresses: the OS traps'
  256 from `$0400` to `$07FF`, and the Toolbox traps' 512 from `$0C00` to
  `$13FF`, where the System heap begins. Every entry of both agrees between
  [[probe:trapsurv]], which asked for each address, and [[probe:lowmem]],
  which read the memory: 768 of 768.
- [[measured]] A Toolbox trap number is taken modulo 512: `$AA00`-`$ABFF`
  answer as `$A800`-`$A9FF`, for `GetTrapAddress` and `GetToolTrapAddress`
  alike.
- [[measured]] `GetTrapAddress` (`$A146`) reads the OS table for numbers
  below `$50` and the Toolbox table for the rest, as one table of 512 would
  be read. `GetOSTrapAddress` (`$A346`) and `GetToolTrapAddress` (`$A746`),
  the same trap with flag bits 9 and 10, read each table by its own numbers:
  so OS `$AD`, `_Gestalt`, is at `$0000CF20` in RAM, while `GetTrapAddress`
  of `$AD` is the Toolbox's `PtInRect`.
- [[measured]] `_Unimplemented` is `$00400806`, in ROM; 96 OS numbers and 16
  Toolbox numbers lead to it. 656 traps are implemented: 475 in ROM and 181 in
  RAM, the System file's patches (`SectRect`, `_LoadSeg`) and additions
  (`_Gestalt`). `kb/data/traps-plus-6.0.8.json` lists each.
- [[measured]] The Line 1010 vector (`$0028`) is `$00401F52`, the ROM's
  dispatcher: the System has not replaced it.

## Nuances

- Whether two tables, and 512 Toolbox entries, are the Plus ROM's own layout
  or what System 6.0.8 sets up is not yet known. A probe run without the
  System, or a reading of the ROM's dispatcher at `$00401F52`, would settle it.
- Inside Macintosh's own account of the 64K and 128K ROMs' tables is not yet
  checked against this.

## Inside the ROM

Not yet read.

## Implementation

`OS_TABLE`, `TOOLBOX_TABLE` and `TOOLBOX_ENTRIES` in
`crates/macloom-toolbox/src/traps.rs`; the dispatcher that lays the tables
out is to come (`ROADMAP.md`, phase 2).
