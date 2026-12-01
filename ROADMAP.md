# Roadmap

In the order WinLoom's own history suggests: the oracle early, before the
implementation has habits to unlearn; the CPU held to vectors from the start;
one machine and one System until a real program runs, then widen.

## Phase 0 -- the oracle runs once: done (2026-11-30)

`oracle/fixtures/rectops.json`: 26 records from a Mac Plus's ROM (v3) and
System 6.0.8 under MAME 0.264, recorded three times with the same bytes. Its
first finding refused a rule written from memory (`InsetRect` does not empty
a rectangle inset to nothing). How each stage runs, and what had to be found
out to make it run, is in `oracle/README.md`.

Next in the oracle: `lowmem` and `trapsurv`, which every later phase leans
on -- the survey becomes `kb/data/traps-plus-6.0.8.json`, and `KEPT` is held
to it as WinLoom's `kept.rs` is held to its survey. The keyboard's ROM is
in place, so probes that type (menus by key, dialogs) can be recorded too.

## Phase 1 -- the 68000, held to vectors

`macloom-m68k` written behind the `Bus`/`Exit` boundary already in place,
with `test/conformance` fetching the SingleStepTests 68000 vectors (the
suite that began as TomHarte's ProcessorTests `680x0`) and a baseline per
file that can only rise, as `baseline286.json` does for WinLoom. Address
errors (a word at an odd address), the exception frames and the A-line and
F-line exceptions are its tests too.

## Phase 2 -- a probe replays

The smallest engine that runs `rectops` on MacLoom and writes its file:

- `macloom-hfs`: read and write an HFS image (MFS for 400K disks later).
- The Segment Loader: `CODE` 0, the A5 world, `_LoadSeg`.
- The trap dispatcher and the trap tables in guest memory, with the stubs.
- The Memory Manager's zones, enough to launch.
- The File Manager's `_Create`, `_Open`, `_Write`, `_Close`, `_SetEOF`,
  `_FlushVol`.
- QuickDraw's `InitGraf` and the rectangle traps; the other `Init` calls
  answered as stubs.
- `crates/macloom-toolbox/tests/conformance.rs`: every fixture a trial,
  `KNOWN_GAPS`, `kb/data/conformance.json`.

Done when `rectops` replays and every record agrees, or each that does not is
a named gap.

## Phase 3 -- QuickDraw, 1-bit

Regions, patterns, pen modes, lines, frames and fills, `CopyBits`, text from
`FONT` resources; each probed into an off-screen `BitMap` and compared bit
for bit. The Plus's screen, presented by the native front end.

## Phase 4 -- the first real program

The Window, Menu, Control and Dialog managers, TextEdit, the Event Manager,
running the System's own `WDEF`/`CDEF`/`MDEF` as guest code. The corpus
manifest and survey begin, with a handful of small System 6 programs. Done
when one runs to its first screen and that screen matches the real one.

## Phase 5 -- the page

`macloom-web` and the run page: drop a disk image or a StuffIt archive and a
System, run a program in the browser; the accessible mirror of the window
list, menus and dialog items.

## Later

Color QuickDraw and the Mac II's ROM; System 7 (the Process Manager,
Apple events, Gestalt, the Alias and Edition managers); the Sound Manager;
68020/030 and 32-bit addressing; the free asset bundle; HyperCard as a corpus
target.

## Open decisions

| Decision                         | Proposal                                                                                     |
| -------------------------------- | -------------------------------------------------------------------------------------------- |
| Licence                          | AGPL-3.0-or-later, as WinLoom (set in `Cargo.toml`, no `LICENSE` file yet)                    |
| Write the 68000 core or adopt one| Write it, as WinLoom wrote its x86 core: it is the boundary everything else is built against, and the vectors make it cheap to get right |
| Shared code with WinLoom         | None at first. Once both stand, candidates for shared crates: the fixture reader and conformance harness, the knowledge base's builder, the page's shell and launcher |
| Recording host                   | MAME (settled: it runs the Plus headless and unthrottled); never Basilisk II (it patches the ROM) |
| First machine and System         | Mac Plus, 4 MB, System 6.0.8, from an 800K floppy (settled)                                     |
| Repository                       | Its own, not a directory of WinLoom's: the two share ideas, not an engine                     |
