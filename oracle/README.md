# The Toolbox oracle

WinLoom's oracle turned "is our Windows right" from an opinion into a number.
This is the same machinery for the Macintosh, and it rests on the same
principle: **the expected answers come from the real thing, not from another
implementation that might share our misconceptions.** The pipeline boots a
real ROM and a real System under an emulator of the *hardware*, runs small
probe applications on it that record what the Toolbox does, and replays the
identical applications against MacLoom.

Every stage runs for the Mac Plus and System 6.0.8 (2026-11-30). Three
fixtures are recorded, each the same byte for byte on every recording; the
replay runs `rectops`' own binary on MacLoom, and all 26 of its records
agree (`cargo test -p macloom-toolbox --test conformance -- --nocapture`).

```shell
node scripts/oracle/check-roms.mjs          # name and check the ROM dumps in oracle/roms
node scripts/oracle/fetch-system.mjs 6.0.8  # Apple's disks, checked by SHA-256 and MD5
node scripts/oracle/install-system.mjs      # -> build/plus-6.0.8.dsk
node scripts/oracle/install-hd.mjs          # -> build/plus-6.0.8-hd.hdv (optional: programs too big for the floppy)
node scripts/oracle/build-probes.mjs        # -> build/probes/*.bin
node scripts/oracle/record.mjs rectops      # -> fixtures/rectops.json
```

Needs Node 22, Docker (for Retro68, and for hfsutils where it is not
installed) and MAME (`apt install mame`).

## The pipeline

Each stage is a script under `scripts/oracle/`, runnable on its own and
cached, as WinLoom's are.

| Stage        | Script                 | Produces                               |
| ------------ | ---------------------- | -------------------------------------- |
| 1. ROMs      | `check-roms.mjs`       | the dumps in `roms/`, checked          |
| 2. Media     | `fetch-system.mjs`     | `.cache/system/<version>/*.img`        |
| 3. Toolchain | `retro68.mjs`          | the Retro68 image, pinned by digest    |
| 4. Install   | `install-system.mjs`   | `build/<machine>-<system>.dsk`         |
| 4b. Hard disk | `install-hd.mjs`      | `build/<machine>-<system>-hd.hdv`      |
| 5. Probes    | `build-probes.mjs`     | `build/probes/<probe>.bin` (MacBinary) |
| 6. Record    | `record.mjs`           | `fixtures/*.json`                      |
| 7. Replay    | the conformance test   | pass or fail per function              |

### 1. ROMs

The one thing the pipeline cannot fetch. A Mac's ROM holds most of the
Toolbox, it is Apple's, and it is not distributed. The person recording
supplies their own dumps in `oracle/roms/` (never committed), and
`check-roms.mjs` names each by its checksum -- the first four bytes of the
ROM, which Apple's own ROM test checks -- and refuses one it does not know.
The machines the oracle starts with:

| Machine        | ROM           | Why                                                 |
| -------------- | ------------- | --------------------------------------------------- |
| Mac Plus       | 128K, v3      | The classic 512x342 1-bit Mac; System 6 and 7.0-7.5 |
| Mac II (IIci)  | 512K          | Color QuickDraw, a 68030, 640x480 at 1 to 8 bits    |
| Quadra 650     | 1M            | System 7.1 to 7.6 as most programs of the day saw it|

A dump is checked by that sum, so a table of names that is wrong can name a
ROM wrongly but never pass a bad one. A file a little longer than a ROM
whose ROM-sized start checks is taken as that ROM, the rest ignored and said
so (a Plus ROM seen with 7,504 bytes after it). Some ROMs' checksums do not
cover the whole file (the Classic's carries a ROM disk); those are said to be
"not confirmed", not bad.

MAME wants each ROM as the chips its driver names (the Plus's two, even and
odd bytes, `342-0341-c.u6d` and `342-0342-b.u8d` for v3). `record.mjs`
reads them from `mame -listroms` and makes each from the dump by CRC.

### 2. Media

The System software. Apple gave System 6.0.8, 7.0.1 and 7.5.3 away as free
downloads in their day. `fetch-system.mjs` fetches a named version by URL,
checked by SHA-256 and MD5, from `media/systems.json`, and keeps the images
in `.cache/`. Pinned by hash: an oracle that changes underneath you is not
an oracle. 6.0.8 is archive.org's `mac_MacOS_6.0.8`, Apple's 1.4MB System
Startup and System Additions disks as DiskCopy 4.2 images; their MD5s are
those Gryphel publishes for Apple's own `SSW_6.0.8-1.4MB` archives, decoded.

The versions are the parallel of WinLoom's 3.0, 3.1 and 3.11: **6.0.8**
first (the last System 6, the Plus's), then **7.0.1** and **7.1**, then
**7.5.x**. Each fixture names the one it was recorded on.

### 3. Toolchain

[Retro68](https://github.com/autc04/Retro68): GCC cross-compiling to the 68k
Mac from Linux, with Apple's Universal Interfaces or the free Multiversal
ones, and its own `Rez` for resources. It is to MacLoom what Open Watcom is
to WinLoom: the only maintained compiler for the target with a Linux-hosted
build, so probes cross-compile here instead of inside an emulated Mac. Pinned
by the digest of its published Docker image (`scripts/oracle/retro68.mjs`),
so nothing is built here; the image carries hfsutils too.

A probe built by Retro68 is a genuine application: a resource fork with
`CODE` 0's jump table, its `CODE` segments, `SIZE` and the rest, so the
Segment Loader, the Resource Manager and the A5 world are under test too,
not just the traps a probe means to ask.

### 4. Install

For System 6 on a Plus, the volume is an 800K floppy, which the Plus's own
drive takes: a blank HFS volume given the System Startup disk's `System` and
`Finder`, both forks and their Finder info, its System Folder blessed, and
the Startup disk's boot blocks copied over it whole -- Apple's boot code and
names. (Not a SCSI disk: a volume `hformat` makes has no driver partition,
and the Plus cannot start from it. Not the whole System Folder: the Startup
disk is the Installer's, and its folder does not fit 800K.) For System 7, the
Installer's own run onto a SCSI disk image is still the plan.

**Starting a probe with no one at the keyboard.** A Mac's boot blocks name
two applications, both `Finder` on Apple's disks: the shell (`bbShellName`,
`$1A`) and the startup program (`bbHelloName`, `$5A`). `record.mjs` copies
the probe into the System Folder as `Probe` and names it in both. It is the
startup program's name that System 6.0.8 launches first: with the shell's
alone, the Plus still starts the Finder (found 2026-11-30, the probe at the
volume's root and in the System Folder both). The probe gathers its records
in its own memory, ends with `probe end ok`, and calls `ShutDwnPower`; the Plus,
having no soft power, says "You may now switch off your Macintosh safely"
and waits there. (On System 7 a probe can also be put in Startup Items,
behind the Finder, for the probes that measure the Finder's world.)

### 5. Probes

A probe is a small application in `probes/<name>.c`, with `probes/<name>.r`
for its resources, that calls one area of the Toolbox with known inputs and
writes down what it got (`probe.h`). The record format is WinLoom's, field
for field, so the tools that read fixtures read both.

### 6. Record

The emulator of the hardware is the oracle's host, as DOSBox is WinLoom's.
The choice matters: **an emulator that patches the ROM is not an oracle.**

- **MAME** (`macplus`, `maciici`, `macqd650`) is the first choice. It runs the
  ROM as it is, emulating the hardware beneath it; it runs headless
  (`-video none -sound none -nothrottle`) and takes a Lua script that can
  wait for the machine to shut down, take a snapshot of the screen, and type
  keys and move the mouse at set times -- what the `launch` probe's corpus
  recordings need.
- **Mini vMac** is the fallback for the Plus and the II: also unpatched, and
  fast, but scripted only from outside.
- **Basilisk II** is *not* used for recording: it replaces the ROM's disk,
  serial and video drivers with its own, and runs no System earlier than
  7.0. Its `extfs`, a host folder as a volume, is a convenience the oracle
  gives up on purpose.

MAME runs for a set number of *emulated* seconds (`--seconds`, 120 by
default: booting a Plus from a floppy and running `rectops` takes between 40
and 60), unthrottled -- 60 emulated seconds take under three on the host --
and takes a screenshot of the last frame as it exits
(`--keep` keeps it, under `.cache/record-*/snap/`). Each run gets fresh
configuration and NVRAM directories, so the parameter RAM the Mac starts with
is the same every run. Three things it needs that were found the hard way:

- **No display.** MAME's SDL connects to the X display even to list a
  driver's ROMs, and under WSLg that display may never answer: MAME waits
  forever. `record.mjs` runs it with no `DISPLAY` and SDL's dummy drivers.
- **No configuration of the person's** (`-noreadconfig`).
- **The keyboard's ROM.** The Plus's keyboard has a microcontroller of its
  own, whose ROM (`341-0332-a.bin`, the M0110A's) MAME requires before it
  starts a keyboard. `record.mjs` takes it from `oracle/roms` by its CRC, as
  it takes every chip MAME names; without it the keyboard port is left empty
  (`-kbd ""`), said so as it runs and in the fixture's `source.keyboard`, and
  a probe that types cannot run. With it or without, `rectops`' records are
  the same.

**What differs between recordings.** A probe whose records are not the same
each time is not yet an oracle. Each new probe is recorded twice and the two
compared; whatever differs is found, named with its reason, and written as
`..` by the probe itself, so the fixture repeats. So far only `Time`
(`$020C`), which MAME sets from the host's clock, has needed it (`lowmem`).

**Records through memory.** The probe keeps its records in a block of its
own memory and tells of them in low memory -- `ApplScratch` (`$0A78`), the
twelve bytes kept for applications, holds `'PRBE'`, the records' address and
their length, written afresh after every record (`probe.h`). As MAME stops,
`scripts/oracle/dump-records.lua`, its autoboot script, copies them out of
the emulated Mac's RAM. `record.mjs` checks that they are text and end with
`probe end ok`, and writes the fixture without that last record.

They went through a file on the floppy at first, and were lost there: MAME
0.264's Mac Plus floppy loses the last sector of some tracks the Mac writes
-- sector 11 of 12, or 7 of 8, of the same few tracks every run -- which
the Mac never knows of. `shapes` lost 512 bytes of its 120K so, the
damaged record identical in two recordings; a probe written to check the
disk (300 numbered blocks, on the boot disk and on an empty second disk)
lost one or two blocks wherever it wrote. No fixture was kept from those
runs: all seven were recorded again through memory, and every record
agreed with its earlier recording but `shapes`' damaged one, repaired, and
the two it had swallowed. The File Manager will be measured by probes of
its own, as any manager is, not relied on by all of them.

**The disk kept.** Each recording keeps the volume it booted -- the
installed System with the probe copied in, as MAME was given it -- in
`oracle/build/disks/<probe>.raw`, never committed. The conformance replay
launches the probe from it where it is there, so the File Manager sees the
same volume the Mac did (`kb/topics/files.md`).

**A corpus program's screen.** With `--app FILE`, the recorder boots the
Plus straight into a program of the corpus instead of a probe; the mouse is
kept at (330, 500) from 20 emulated seconds on -- not before: the ROM tests
RAM as it starts, and a write into the middle of that fails the test -- and
as MAME stops, the screen is read out of RAM from `ScrnBase` into
`corpus/reports/<name>.screen` and `.png`, never committed
(`scripts/corpus/screen.mjs`).

**Input on a timeline.** A probe that needs a hand -- clicks, drags, keys --
writes a timeline into its memory: steps, each at its tick after the start,
moving the mouse, pressing or letting go its button or a key (`probe.h`,
`ProbeTimeline`). While it plays, `ApplScratch` holds `'PRBI'` and the
timeline's address. `dump-records.lua` polls it every frame: the mouse is
placed by writing where the Mac keeps it (`MTemp`, `RawMouse`, `Mouse`, and
`CrsrNew` set), as the Plus's axes are relative and MAME's are analog; the
button and keys are pressed through MAME's input ports (`:MOUSE0`, the
keyboard microcontroller's `:kbd:usp:ROW0`..`ROW9` and `P2`), so the
System makes its events from them as from a hand. The player stamps
`start` with `Ticks`, and sets `state` to 2 when it is done; MacLoom plays
the same timeline from its own clock (`crates/macloom-toolbox/src/
devices.rs`). `LIST_PORTS=<file>` lists the machine's ports and fields.

A corpus program's timeline is given by the manifest (`input`) and played
by the same Lua, from the tick `CurApName` first reads "Probe" -- its launch;
`--add HOST:NAME:TYPE:CREATOR` puts a document beside it. When a gesture
seems to do nothing, look at the program before the input: TeachText took
Command-O every time, and did nothing because its Open is disabled while a
window is open -- holding its File menu down showed it.

One lesson in MAME's Lua: a notifier lasts only as long as the subscription
`add_machine_*_notifier` returns. The stop notifier's was dropped at first,
and lived only because nothing ran Lua's collector; the input player's
garbage did, and the records went unwritten. Both are kept in globals now.
`PROBE_DEBUG=1` shows MAME's output and writes what became of a probe that
told of no records.

### 7. Replay

The replay runs the probe's own binary on MacLoom: the resource fork read,
`CODE` 0's jump table laid out above A5, the segments loaded as the Segment
Loader loads them, the 68000 core running them, each trap answered by
MacLoom's dispatcher. Its records are read out of MacLoom's guest memory as
the recorder reads them out of MAME's, and each function's records are held
to the fixture's (`crates/macloom-toolbox/tests/conformance.rs`, as
WinLoom's). `cargo test --release`: in the debug profile the slow probes are
left out (`SLOW`), as WinLoom's debug runs keep to a sample.

`KNOWN_GAPS` names what MacLoom is known to get wrong, by `probe:function`,
each with its reason and count; a gap fails its trial the moment every one of
its records agrees, so the list only shrinks. A full run writes
`kb/data/conformance.json`.

## Fixtures

```json
{
  "probe": "rectops",
  "machine": "plus",
  "source": {
    "system": "System 6.0.8",
    "systemSha256": "…",
    "rom": "Mac Plus v3",
    "romChecksum": "…",
    "host": "mame 0.264 (unknown), macplus",
    "ram": "4M",
    "probeSha256": "…"
  },
  "records": [{ "function": "sect", "args": "overlap", "result": "1,5:5:10:10" }]
}
```

A fixture is named `<probe>.json`, or `<probe>-<machine>.json` and
`<probe>-<machine>-<depth>.json` where a probe is recorded on several, as
WinLoom names `-ega`, `-vga`, `-vga256`. Fixtures are committed: small, the
whole point, and the only part of the pipeline that cannot be regenerated
without the ROMs and media. **A fixture is only ever written by `record.mjs`
from a run on the real ROM.** Nothing in `fixtures/` is typed by hand or
derived from MacLoom.

## The first probes

In the order they are worth having, each the counterpart of a WinLoom probe
where there is one:

| Probe      | Asks                                                                        |
| ---------- | --------------------------------------------------------------------------- |
| `rectops`  | QuickDraw's rectangle arithmetic at its edges (recorded: 26 records)        |
| `lowmem`   | Low memory, `$0000`-`$13FF`, as a launched application finds it (recorded)  |
| `trapsurv` | Every trap number's address: which the ROM and System implement (recorded)  |
| `trapdisp` | What the trap dispatcher saves and restores, by trap kind and flag          |
| `memmgr`   | Handles and pointers: sizes, flags, `MemErr`, purging and compaction        |
| `rsrcmgr`  | `GetResource` and friends across the System's and the application's maps   |
| `qdglobals`| QuickDraw's globals after `InitGraf`, and a fresh GrafPort (recorded)        |
| `regions`  | Every region call, each region's bytes as stored (recorded: 64 records)     |
| `drawing`  | Rectangles, modes, patterns, clips, lines, ovals, regions, bit for bit (recorded) |
| `shapes`   | 590 ovals and 366 lines, swept, to pin their rules down (recorded)          |
| `copybits` | CopyBits: modes, alignment, clipping, edges, stretching, overlap (recorded) |
| `stretch`  | CopyBits' stretching, one axis at a time, every size (recorded: 104)        |
| `fonts`    | Font metrics, widths and drawn text, nine families at nine sizes (recorded) |
| `styles`   | Every text style alone and together, five fonts: 400 records (recorded)     |
| `windows`  | The desktop and every window kind, whole screens and regions (recorded)     |
| `events`   | Activate, update and application events as windows come and go (recorded)   |
| `controls` | Every kind of control, its states and parts, by the System's `CDEF`s (recorded) |
| `textbox`  | TextEdit's `TextBox`: breaking, justification, three widths, two fonts (recorded) |
| `tebreaks` | TextEdit's line starts, nine texts at 101 widths, two fonts (recorded)       |
| `dialogs`  | A dialog of every item kind, `ModalDialog`, a stop alert, from its own `DLOG`/`DITL`/`ALRT` (recorded) |
| `input`    | Clicks, a drag and keys on a timeline, played on the hardware (recorded)     |
| `menuselect` | `MenuSelect` by a hand, seven gestures; `FindWindow` (recorded)            |
| `trackcontrol` | `TrackControl` by a hand: buttons, check box, arrows, pages, thumbs (recorded) |
| `dialogclick` | `ModalDialog` by a hand: a check box, typing, Backspace, Tab, OK (recorded) |
| `environs` | `SysEnvirons`, versions 1 and 2 (recorded)                                  |
| `wincalls` | `SetWTitle`, `ShowWindow`/`HideWindow`, `SizeWindow`, `MoveWindow`, `BringToFront`, `DrawGrowIcon` (recorded) |
| `tedisplay` | TE records drawn: update, activate, selections, caret, typing, justification (recorded) |
| `files`    | The File Manager's view of the boot disk: volume, working directories, catalog, reading (recorded) |
| `fsdata`   | The File Manager's structures in memory: VCB, drive queue, FCBs, WDCBs (recorded) |
| `writes`   | Writing to the volume: create, write, SetEOF, delete, rename, DirCreate; lengths and free blocks (recorded) |
| `sane`     | SANE (`_FP68K`, in a Plus's ROM): every operation, rounding and precision, conversions, binary/decimal; 6118 records |
| `wmglobals` | The Window Manager's patterns after InitWindows: DragPattern, DeskPattern |
| `gestalt`  | Gestalt's answers on the Plus under 6.0.8, 45 selectors |
| `random`   | QuickDraw's Random from seven seeds: Park and Miller's generator |
| `volparms` | PBHGetVolParms on the boot volume: refused (paramErr) |
| `testyle`  | Styled TextEdit: TEStylNew's records, TEGetHeight, TEGetPoint, TEStylInsert |
| `menus`    | Menus, the bar, `MenuKey`, each menu drawn by the System's `MDEF` (recorded) |
| `text`     | `StringWidth`, `CharWidth`, `GetFontInfo`, and glyphs drawn, by font & size |
| `windows`  | `NewWindow`'s structure and content regions, and the screen after           |
| `menus`    | The menu bar and a menu drawn, `MenuSelect` driven by the mouse             |
| `dialogs`  | `Alert`s and modal dialogs, their items, `ModalDialog` driven by keys       |
| `events`   | `GetNextEvent`/`WaitNextEvent`, the queue, `Ticks` and `TickCount`          |
| `launch`   | A corpus program started, screens taken at set times (`corpus/README.md`)   |

## Reading the binaries

Some answers are tables, not rules -- a font's widths, the patterns of the
System's `PAT#`, the regions a `WDEF` builds -- and some rules are subtle
enough that guessing at them wastes more time than reading them. Then the
code is read: a ROM routine is found through the trap table the `trapsurv`
probe records, and a System patch through the System file's `PTCH` and
`ptch` resources. What is read is cited as `Plus ROM $41A3C` or
`System 6.0.8 PTCH 117 +$1F2`, and **every reading is confirmed by a probe
whose records it reproduces**, as WinLoom's "read out" findings are.
Refused readings are kept too, with their scores (`KNOWLEDGE_BASE_SPEC.md`,
"Evidence model").

## The hard disk

The Plus boots from an 800K floppy, which System 6.0.8 mostly fills: a
program over about 300K does not fit beside it. `install-hd.mjs` makes a
20 MB SCSI disk instead, the way an owner in 1990 would have: Apple's HD
SC Setup (from the System Startup disk) runs in MAME as the startup
program, and a timeline presses Initialize, Init, and Return for the
volume's name -- its driver and partition map are Apple's own, written by
Apple's tool. Then hfsutils gives the HFS partition the System Folder,
blesses it, and Apple's boot blocks go on from the floppy.
`record.mjs --disk hd` boots from it, no floppy inserted (`-hard`); the
HFS partition alone is kept for MacLoom's replay, as the floppy's volume
is. The formatted disk is kept (`build/hd/formatted.hdv`); Apple's
software, never committed.
