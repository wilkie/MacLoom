# MacLoom

A clean-room, high-level implementation of the classic Macintosh Toolbox and
Operating System -- System 6 and System 7, on the 68000 Macs -- held to the
real thing by measurement. It is the sibling of
[WinLoom](https://github.com/wilkie/WinLoom), which does the same for
Windows 3.1, and it is built on the same ideas:

1. **Run the program's own code, answer its calls ourselves.** A 68000 core
   runs the application's machine code; every Toolbox and OS call, each an
   A-line trap, is answered by MacLoom's implementation in Rust
   (`ARCHITECTURE.md`).
2. **The real system is the oracle.** Small probe applications call the
   Toolbox with known inputs and record what comes back, on a real ROM and
   System under an emulator of the hardware; the same binaries are replayed
   on MacLoom and every record is compared (`oracle/README.md`).
3. **No regressions.** What MacLoom is known to get wrong is a list, each
   entry with its reason and count, that can only shrink; the CPU is held to
   a baseline of hardware vectors that can only grow.
4. **Read the binaries where measuring is not enough, and prove the
   reading.** Tables and subtle rules are read out of the ROM and the System
   file, cited by address, and confirmed by a probe whose records they
   reproduce.
5. **Write down what is known, and how.** A knowledge base, a page for every
   trap, every claim labelled Documented, Measured, Read out, Inferred or
   Refused (`KNOWLEDGE_BASE_SPEC.md`).
6. **Try it on real programs.** A corpus of Mac software, fetched from where
   it is published, surveyed on MacLoom and on the real ROM
   (`corpus/README.md`).

The goals are WinLoom's: compatibility with the programs of the day,
preservation quality, accessibility (a screen reader is given the window
list, the menus and the dialogs' items, not the pixels), and running in a
browser.

## Status

A draft. What exists:

- this design, parallel to WinLoom's documents: `ARCHITECTURE.md`,
  `oracle/README.md`, `KNOWLEDGE_BASE_SPEC.md`, `kb/README.md`,
  `corpus/README.md`, and the plan in `ROADMAP.md`;
- a Rust workspace with the engine's boundaries in place: the 68000 core's
  `Bus` and `Exit` (`crates/macloom-m68k`), memory and the low-memory
  globals (`crates/macloom-machine`), a resource fork reader and `CODE` 0's
  jump table (`crates/macloom-rsrc`), the trap word decoder and the first
  `KEPT` table, and QuickDraw's rectangle arithmetic (`crates/macloom-toolbox`);
- the probe harness (`oracle/probes/probe.h`) and the first probe,
  `rectops`, the counterpart of WinLoom's;
- the oracle's pipeline, run end to end (`oracle/README.md`): a real Mac Plus
  ROM and System 6.0.8 under MAME, probes built by Retro68;
- the first fixture, `oracle/fixtures/rectops.json`, QuickDraw's rectangle
  arithmetic at its edges, 26 records, and MacLoom's rules held to it
  (`crates/macloom-toolbox/tests/rectops.rs`): all agree;
- the survey of the trap tables and low memory (`trapsurv`, `lowmem`);
- the 68000 core, every one of SingleStepTests/m68000's 317,500 vectors
  passing (`ARCHITECTURE.md`, "CPU accuracy");
- the engine running a probe: real trap tables and their dispatcher, the
  launch, and the start of the Memory, Resource, File and Segment managers --
  `rectops`' own binary replayed, all 26 of its records agreeing with the Mac
  Plus's (`cargo run -p macloom-toolbox --example run -- APP.bin` runs any
  application as far as MacLoom goes, and says where it stopped);
- 1-bit QuickDraw begun: regions byte for byte, ports, rectangles, patterns
  and modes, clipping, frames, lines, `CopyBits` and plain text, every
  record agreeing but a few, each a known gap (`kb/topics/`); text in every
  style, bold to shadow, alone and together, every pixel;
- the Window Manager begun, the System's own `WDEF`s run as guest code:
  the desktop and every kind of window, whole screens, every pixel; the
  Event Manager's order of events; the Menu Manager, the System's `MBDF` and
  `MDEF` drawing the bar and each menu, every pixel; the Control Manager,
  the System's `CDEF`s drawing every kind of control; TextEdit's line
  breaking and `TextBox`, every break and every pixel; the Dialog Manager,
  dialogs and alerts from their resources; the mouse and keyboard, played on
  a timeline on the real hardware and MacLoom's clock alike;
- **TeachText, from System 6.0.8's disk, runs to its first screen, the same
  as the real Plus's every pixel** (`scripts/corpus/screen.mjs teachtext`).
  Text takes
  its fonts from the System file, `oracle/build/system-6.0.8.bin`, made from
  Apple's disks by `install-system.mjs` and never committed; the run
  example takes one with `--system`.

## WinLoom and MacLoom, side by side

| WinLoom                                          | MacLoom                                                                 |
| ------------------------------------------------ | ----------------------------------------------------------------------- |
| x86 (286/386) core, SingleStepTests 80286/80386  | 68000 core (68020/030 later), SingleStepTests 68000 (MAME-generated)    |
| `INT 80h` in a module's stub segment             | The A-line trap itself; MacLoom's stubs behind real trap tables         |
| NE executables, segments and relocations         | Resource forks: `CODE` 0's jump table, `CODE` segments, the A5 world    |
| KERNEL, USER, GDI, MMSYSTEM…                     | Memory, Resource, File, Segment managers; QuickDraw; Window, Menu, Control, Dialog managers; TextEdit; the Event Manager… |
| GDI's device bitmaps, held by the host           | QuickDraw's `BitMap`s and `PixMap`s, in guest memory                    |
| FAT drives, 8.3 names                            | MFS and HFS volumes, two forks and Finder info                          |
| Windows 3.1 retail disks, WinWorld               | System 6.0.8 / 7.0.1 / 7.5.3, freely distributed by Apple in their day  |
| *(no ROM)*                                       | The machine's ROM: supplied by the person, never distributed            |
| DOSBox runs real Windows                         | MAME (or Mini vMac) runs the real ROM and System                        |
| Open Watcom builds probes                        | Retro68 builds probes                                                   |
| `SETUP.EXE` with an unattended script            | Apple's Installer; boot blocks naming the probe as the shell            |
| Display variants: EGA, VGA, SVGA, 256 colours    | Machine and depth variants: Plus 1-bit; II-class at 1, 2, 4, 8 bits     |
| Windows 3.0, 3.1, 3.11                           | System 6.0.8, 7.0.1, 7.1, 7.5 -- on each ROM                            |
| Read out: `GDI.EXE seg22 0cfb`                   | Read out: `Plus ROM $41A3C`, `System 6.0.8 PTCH 117 +$1F2`              |
| COMMDLG and drivers from the installation        | `WDEF`/`CDEF`/`MDEF`, `PACK`s, fonts from the person's System file      |
| The free asset bundle                            | The free asset bundle: free fonts, MacLoom's own chrome                 |

## Development

Rust, pinned in `rust-toolchain.toml`:

```shell
cargo test --workspace
cargo clippy --workspace --all-targets
node scripts/fetch-cpu-tests.mjs        # the 68000's vectors, about 130 MiB, once
cargo test --release -p macloom-m68k --test conformance -- --nocapture
```

The page (TypeScript, Vite, pnpm) and the oracle's scripts (Node) come with
the phases that need them (`ROADMAP.md`).

## Prior art

Others have taken the high-level road to the Mac: ARDI's **Executor** (later
open-sourced), Josh Juran's **Advanced Mac Substitute**, and Kelvin
Sherlock's **mpw**, which runs MPW's tools on trap-level emulation. They are
worth reading for what the hard parts are. MacLoom differs in method -- every
behaviour held to recordings from the real ROM -- and stays clean-room: their
code is not copied, and their licences are checked before anything is so much
as consulted closely.
