# Architecture

MacLoom is a **high-level emulator**, as WinLoom is. It does not emulate a
Macintosh's hardware. It emulates enough of a 68000 to run a Mac program's
own machine code, and it takes control the moment that program calls into
the Toolbox or the Operating System, where MacLoom's own implementation, in
Rust, runs instead.

The split is the same as WinLoom's, and the Mac makes it simpler: there is no
linker to fool. Every system call on a Mac is already a trap.

```
   Guest program (real 68000 machine code, from its CODE resources)
        |
        |  an A-line instruction, $A8AA (_SectRect)
        v
   Trap dispatcher  ..................................  macloom-toolbox, traps.rs
        |
        |  the trap table in guest memory: the address of the routine
        v
   MacLoom's stub for the trap, in the ROM's space  ..  emulated 68000 (macloom-m68k)
        |
        |  an F-line word: the core stops, Exit::FLine
        v
   The run loop  ......................................  native or wasm
        |
        |  arguments off the stack (Pascal) or out of A0/D0 (OS traps)
        v
   The trap's function: at once (Sync), or a future (Async)
        |
        |  may call back into guest code: a WDEF, a filterProc, a
        |  completion routine, a VBL task
        v
   Callback thunk -> JSR -> guest code -> its RTS lands on a stop word
```

The crates, each the counterpart of WinLoom's:

| Crate              | What it holds                                                                    | WinLoom's        |
| ------------------ | -------------------------------------------------------------------------------- | ---------------- |
| `macloom-m68k`     | The 68000 core (68020/030 to come); all 317,500 of its vectors pass              | `winloom-cpu`    |
| `macloom-machine`  | Memory, big-endian and 24- or 32-bit; low-memory globals; heap zones; the clock  | `winloom-machine`|
| `macloom-rsrc`     | Resource forks read: the map, `CODE` 0's jump table, the segments                 | `winloom-ne`     |
| `macloom-hfs`      | Volumes: HFS read (MFS, writing, the archive formats to come); checked against hfsutils | (`files/fat.rs`) |
| `macloom-sane`     | SANE: IEEE 754 extended arithmetic and decimal conversion, as a Plus's `FP68K`    | (none)           |
| `macloom-stuffit`  | StuffIt archives read: classic and StuffIt 5, methods 0, 1, 13, 15 (Arsenic)      | (none)           |
| `macloom-quickdraw`| QuickDraw's pixels: bitmaps, regions, patterns, `CopyBits`, bitmap fonts          | `winloom-raster` |
| `macloom-toolbox`  | The Mac itself: the trap dispatcher, and every manager                            | `winloom-win16`  |
| `macloom-web`      | The engine built for WebAssembly, run a step at a time by the page               | `winloom-web`    |
| `macloom-native`   | The engine in a window of the host's                                             | `winloom-native` |

`macloom-m68k`, `macloom-machine`, `macloom-rsrc`, `macloom-hfs`,
`macloom-sane`, `macloom-stuffit` and `macloom-toolbox` exist (QuickDraw is in the toolbox crate for now); the
rest are to come (`ROADMAP.md`).

## Taking control

A 68000 meeting an opcode `$Axxx` raises the Line 1010 Emulator exception,
and the Mac's ROM handles it: its trap dispatcher decodes the word, looks the
trap up in one of two tables, and jumps to the routine
(`crates/macloom-toolbox/src/traps.rs` says how a word decodes). MacLoom's
core does not raise the exception; it stops with `Exit::ALine(word)`, and the
dispatcher is MacLoom's, in Rust.

It still keeps **real trap tables in the guest's memory** (`launch.rs`,
`mac.rs`), where the Mac keeps them -- on a Plus under System 6.0.8, 256 OS entries from `$0400` and
512 Toolbox entries from `$0C00`, measured (`kb/topics/trap-tables.md`) --
because Mac programs use them: `GetTrapAddress` and `SetTrapAddress` are how INITs, many
games, debuggers and copy protection patch the system, and how glue checks
whether a trap is there at all (comparing it with `_Unimplemented`'s
address). So every kept trap's table entry is the address of a stub of
MacLoom's own, in the ROM's address range:

```asm
DC.W  $Fxxx        ; F-line: the core stops, Exit::FLine; xxx names the trap
RTS                ; or the OS trap's return, as the dispatcher's
```

The dispatcher looks up the table entry and jumps there, as the ROM's does.
Unpatched, the entry is MacLoom's stub, and the run loop runs the trap's
function. Patched, the program's own code runs first, and calls on through
the address it saved -- MacLoom's stub, reached exactly as it would reach
the ROM's routine. A tail patch, a head patch and a program that never
returns to the original all behave as they do on a Mac. (Retro68's own
start-up code patches five traps this way, and `rectops` runs through them.
An OS trap's patch is not called yet: the ROM's dispatcher saves registers
around it, which MacLoom does not do yet.)

Each trap the Mac lacks -- by the survey of the real Plus, written into
`crates/macloom-toolbox/src/survey.rs` by `scripts/kb/traps.mjs` -- has
`_Unimplemented`'s stub as its entry, as on the Plus, so a program that asks
`GetTrapAddress` whether a trap is there gets the Mac's answer. Retro68's
runtime asks for `_FlushCodeCache` (`$A0BD`) so, and calls it only where it
is there; given a stub of its own, it would have called it on a Plus that
has none. `_Unimplemented` itself ends the run with SysError 12, as the bomb
box ends it on the Mac.

`KEPT` (`traps.rs`) is the table of traps MacLoom answers: trap word, name,
convention, and whether only a stub answers it -- WinLoom's `kept.rs`.

## The calling conventions

There is no ABI layer, as in WinLoom: a function reads its arguments in the
order it declares them.

- **Toolbox traps** take Pascal's convention: room for the result pushed
  first, then the arguments left to right, the callee popping them. A
  `Boolean` is a byte in the high half of a word; a `Point` is pushed by
  value as a long, `v` in the high word; a `Rect` by address. A function is
  given `Args`, a cursor over the stack, as WinLoom's are, and `KEPT`
  says how many bytes it pops.
- **OS traps** take their arguments in registers, A0 (a parameter block,
  usually) and D0, and answer a result code in D0, which the dispatcher
  tests, setting the condition codes. Bits 9 and 10 of the trap word are
  flags the call reads (`,ASYNC`, `,SYS`, `,CLEAR`); the dispatcher saves
  D1-D2/A1, and A0 unless bit 8 says the call answers in it.
- **Selector traps** (`_Pack0`-`_Pack15`, `_HFSDispatch`, `_Gestalt`,
  `_ShutDown`, `_SoundDispatch`, …) are read per selector, each a function
  of its own in the tables.

## Memory

The Mac's memory model is the part a high-level emulator cannot fudge,
because programs look at it directly.

- **Low memory.** Hundreds of globals live at fixed addresses below `$1000`
  -- `Ticks`, `CurrentA5`, `TheZone`, `MemErr`, `WindowList`, `CurApName`
  -- and programs read and write them by address
  (`crates/macloom-machine/src/lowmem.rs`). MacLoom keeps them in the
  guest's memory and reads them from there: the memory is the truth, not a
  Rust field mirrored into it. The `lowmem` probe records what a launched
  application finds in each.
- **Heap zones and handles.** The Memory Manager's zones -- the System heap,
  the application heap -- are laid out in guest memory as the real one lays
  them out: zone headers, block headers, master pointer blocks. Programs walk
  them, read a block's size from its header, and, in 24-bit mode, test and
  set a handle's locked and purgeable bits in its master pointer's high byte
  (which is why `Memory` masks addresses to 24 bits there). Compaction moves
  unlocked relocatable blocks, as it does, so a program that kept a
  dereferenced handle across a call that may move memory breaks as it broke
  on a Mac -- or doesn't, where the Mac didn't move it. Which calls move
  memory, and when compaction runs, is measured.
- **The A5 world.** The Segment Loader lays out the application's globals
  below A5 and its parameters and jump table above, from `CODE` 0
  (`crates/macloom-rsrc/src/code.rs`), and loads each `CODE` segment into a
  locked handle when its first jump table entry's `_LoadSeg` runs.

## Resources and files

Applications are resource forks. The Resource Manager's chain of open maps
(the System file's, the application's, documents') is kept in guest memory as
its own structures, as `TopMapHndl` and `CurMap` point at them, since
programs walk those too. Files have two forks and Finder info (type, creator,
flags, icon position); MacLoom's volumes are HFS images, or host folders with
AppleDouble sidecars, and programs arrive as MacBinary, BinHex, StuffIt
archives, or disk images (DiskCopy 4.2, raw HFS) -- `macloom-hfs`.

## QuickDraw and the screen

The whole screen is one raster, as it is on a Mac: QuickDraw draws into
`BitMap`s and `PixMap`s in guest memory, and the screen is a `BitMap` at
`ScrnBase` that programs may write to directly (many games do). So, unlike
WinLoom's device bitmaps held by the host, **MacLoom's pixels live in guest
memory**, where QuickDraw puts them; the host turns the screen's bytes into
colours once a frame.

Regions are QuickDraw's packed format, byte for byte (`rgnSize`,
`rgnBBox`, then scan lines of inversion points), because programs read
`rgnBBox` and some read the rest. Patterns, pen modes, `CopyBits`' transfer
modes and scaling, and bitmap text from the `FONT`/`NFNT`/`FOND` resources
are each measured against off-screen drawing on the real ROM, bit for bit.

## Definition procedures, and what comes from the System

A Mac draws its windows, controls, menus and lists through **definition
procedures**: 68000 code in `WDEF`, `CDEF`, `MDEF` and `LDEF` resources,
called by the Window, Control, Menu and List managers. Programs ship their
own (a custom `WDEF` is common), so MacLoom must call guest definition
procedures in any case. For the System's own, MacLoom has two answers, the
same two WinLoom has for COMMDLG and the drivers:

1. **Run the System's.** Where the person has a System file -- installed,
   or from their own disks -- its `WDEF` 0, `CDEF` 0 and 1, `MDEF` 0 run as
   guest code, through MacLoom's managers. The look is then the System's
   own, pixel for pixel. `Mac::call_guest` calls one: Pascal's arguments
   pushed, the return address an F-line word in MacLoom's ROM where the run
   loop stops. The Window Manager does so now (`kb/topics/windows.md`).
2. **MacLoom's own**, in Rust, for the free asset bundle: a System-6-like
   look drawn from free fonts and MacLoom's own chrome, held to the real
   ones where the rules are the same (sizes, regions, hit-testing), never
   claiming their pixels.

The rest of what lives in the System file is handled the same way: fonts,
`PACK`s (Standard File, SANE, the International Utilities), the patterns, the
cursors, `KCHR` keyboard layouts. Each is used from the person's System
where they have one, and MacLoom's own where they do not, with the boundary
recorded per resource in `kb/topics/asset-bundle.md` (to write).

## Time, events and tasks

Time is the machine's clock: virtual -- instructions run at a fixed rate, and
`Ticks` advanced from it -- so that a run is the same whatever the host's
speed, as the replay and the corpus need; or real, the host's sixtieths.
The vertical retrace interrupt runs VBL tasks, and the Time Manager's tasks,
between two slices of the program's instructions, as WinLoom runs
MMSYSTEM's timer events.

System 6 runs one application (or several under MultiFinder); System 7's
Process Manager gives each its own partition and A5 world, switched
cooperatively in `WaitNextEvent`. That is WinLoom's scheduler, nearly as it
is: one task runs at a time and gives up the processor only where it waits.

## The engine in a page, and natively

As WinLoom's: the engine built for WebAssembly, run a step at a time between
the page's frames, handing over the screen's RGBA bytes and the sound, taking
the mouse and keyboard; and a native front end. And a mirror of the
Window Manager's window list, the menu bar and each dialog's items for
screen readers, beside the canvas, as WinLoom mirrors USER's windows.

## CPU accuracy

Measured, not estimated, as WinLoom's is. `macloom-m68k` is held to
[SingleStepTests/m68000](https://github.com/SingleStepTests/m68000): 127
files, one an instruction, 2,500 tests each, run one instruction from an
initial state and compared, registers and memory, with the final
(`crates/macloom-m68k/tests/conformance.rs`; `node scripts/fetch-cpu-tests.mjs`
fetches them, pinned to a commit). Each file's count is held to
`tests/baseline68000.json` and may not fall.

**All 317,500 pass** (2026-11-30). What the vectors are matters to what that
means: unlike WinLoom's 80286 and 80386 vectors, captured from real parts,
these were generated by MAME's microcoded 68000 -- an emulator built from the
chip's own microcode, the most faithful there is, but an emulator. It is also
the 68000 the oracle's Mac Plus runs on, so the core and the Toolbox
recordings rest on one reference. Where MAME is wrong, MacLoom is wrong with
it; the vectors' own README says as much.

They decide more than the documented behaviour. The undocumented flags of
ABCD, SBCD and NBCD (V the top bit the decimal correction turned on or off),
of CHK (N the value's sign whether it traps), and of DIVU and DIVS when they
overflow are all theirs. So is the address error, a word or long at an odd
address: its 14-byte frame as the microcode writes it -- the status word's
top bits the opcode's and its I/N bit clear; PC-relative operands read in
program space; and the PC pushed where the prefetch queue had got to, the
instruction's start plus 2 for each refill the microcode had made before the
faulting access (`Cpu::refill`), which differs by addressing mode, by read or
write, and by instruction (`-(An)` prefetches the next opcode early, a
displaced operand refills after its access, MOVE to an absolute long from a
register twice; a long to `-(An)` goes low word first; MOVE.l's flags stand
part-set at its write, by a table of source and destination in
`move_flags_before_write`). A Mac program does not rely on any of it, but a
core that agrees with the part everywhere it can be measured leaves nothing
to wonder about when a program misbehaves.

Not modelled: the prefetch queue itself (code written just ahead of the PC
is read as written), bus cycles and their timing, interrupts (to come, with
the VIA's), and the 68020 and later.
