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
- [[measured]] More exactly, with bit 9 clear the Trap Manager reads no
  other flag: bit 10 alone (`$A546`, `$A447`) is the same call. The
  number's low nine bits name the OS table up to `$4F` and at `$54` and
  `$57`, the Toolbox table otherwise -- `$A055`, `StripAddress`, reads the
  Toolbox's [[probe:trapflags]]. The Apple Installer, patching System 7's
  traps so, puts `AliasDispatch` ($A823) over `DisposHandle` and its own
  dispatcher over `CopyBits` on a Plus.
- [[measured]] An OS routine reads its flag bits from D1, where the
  dispatcher puts the trap word: called by its address, as a patch calls
  the original, it reads whatever D1 holds [[probe:trapflags]].
- [[measured]] A patched OS trap is called with D1's low word the trap
  word (its high word kept), D2's low word the entry's offset (the number,
  bit 8 cleared, times 4), A2 the routine, and on the stack above its
  return A0 and A1 (A1 alone where bit 8 makes A0 a result), D1, D2 and A2,
  a spare word -- left as whatever was there -- the SR, and the caller's
  PC. Back from it, those registers are as they were and the condition
  codes are `TST.W D0`'s [[probe:trapflags]].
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

- [[read out]] The dispatcher at `$401F52`: a Toolbox trap's entry is
  pushed and returned to (the auto-pop bit dropping the caller's return);
  an OS trap's routine is called with `JSR` between the saves and restores
  above, and returned from by `RTS` after `TST.W D0`, the exception's SR
  discarded. The Trap Manager's table choice is at `$401FBA` and
  `$401FE4`.
- [[read out]] [[measured]] `Enqueue` (`$A96F`) and `Dequeue` (`$A96E`)
  are in the Toolbox's table, at $4019CA and $4019F0, though they take
  registers: A0 is the element and A1 the queue's header.
  - `Enqueue` clears the element's link and puts it at the tail.
  - `Dequeue` unlinks the element, moving the head or tail past it. It
    leaves the element's own link alone, and answers 0 or −1 (`qErr`) in
    D0.
  - Both run with interrupts off and restore the caller's SR, so the
    condition codes don't show D0 [[probe:queues]].

  Vision 3J calls `Enqueue` itself.

## Implementation

`OS_TABLE`, `TOOLBOX_TABLE` and `TOOLBOX_ENTRIES` in
`crates/macloom-toolbox/src/traps.rs`; the dispatcher that lays the tables
out is to come (`ROADMAP.md`, phase 2).
