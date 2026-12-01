# The Toolbox oracle

WinLoom's oracle turned "is our Windows right" from an opinion into a number.
This is the same machinery for the Macintosh, and it rests on the same
principle: **the expected answers come from the real thing, not from another
implementation that might share our misconceptions.** The pipeline boots a
real ROM and a real System under an emulator of the *hardware*, runs small
probe applications on it that record what the Toolbox does, and replays the
identical applications against MacLoom.

Stages 1 to 6 run for the Mac Plus and System 6.0.8, and the first fixture,
`fixtures/rectops.json`, is recorded (2026-11-30): three recordings, byte for
byte the same. The replay (stage 7) waits on the 68000 core; until then
`crates/macloom-toolbox/tests/rectops.rs` holds the rules to the records.

```shell
node scripts/oracle/check-roms.mjs          # name and check the ROM dumps in oracle/roms
node scripts/oracle/fetch-system.mjs 6.0.8  # Apple's disks, checked by SHA-256 and MD5
node scripts/oracle/install-system.mjs      # -> build/plus-6.0.8.dsk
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
volume's root and in the System Folder both). The probe writes its records
beside itself, ends with `probe end ok`, and calls `ShutDwnPower`; the Plus,
having no soft power, says "You may now switch off your Macintosh safely"
and waits there. (On System 7 a probe can also be put in Startup Items,
behind the Finder, for the probes that measure the Finder's world.)

### 5. Probes

A probe is a small application in `probes/<name>.c`, with `probes/<name>.r`
for its resources, that calls one area of the Toolbox with known inputs and
writes what it got to a file beside itself (`probe.h`). The record format is
WinLoom's, field for field, so the tools that read fixtures read both.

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
and writes the floppy back as it exits, with a screenshot of the last frame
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

Then `record.mjs` reads the probe's file out of the disk image with hfsutils
(MacLoom's own HFS reader, when there is one, held to it), checks the last
record is `probe end ok`, and writes the fixture without it.

### 7. Replay

The replay runs the probe's own binary on MacLoom: the resource fork read,
`CODE` 0's jump table laid out above A5, the segments loaded as the Segment
Loader loads them, the 68000 core running them, each trap answered by
MacLoom's dispatcher, and the records written through MacLoom's own File
Manager onto its own volume. The file is read back, and each function's
records are held to the fixture's (`crates/macloom-toolbox/tests/conformance.rs`,
one trial a fixture, as WinLoom's).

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
| `rectops`  | QuickDraw's rectangle arithmetic at its edges (written)                     |
| `lowmem`   | The low-memory globals as a launched application finds them                 |
| `trapsurv` | Every trap number's address: which the ROM and System implement (the survey)|
| `trapdisp` | What the trap dispatcher saves and restores, by trap kind and flag          |
| `memmgr`   | Handles and pointers: sizes, flags, `MemErr`, purging and compaction        |
| `rsrcmgr`  | `GetResource` and friends across the System's and the application's maps   |
| `regions`  | `RectRgn`, `UnionRgn`, `SectRgn`… and each region's bytes as stored         |
| `drawing`  | Lines, frames, fills and patterns into an off-screen `BitMap`, bit for bit  |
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
