# The corpus

Macintosh programs MacLoom is tried against, beyond the probes. They find what
the probes do not think to ask. As WinLoom's corpus, nothing of theirs is
stored here.

`manifest.json` says where each is published -- the Info-Mac archive's mirrors,
an archive.org item, the Macintosh Garden -- with the SHA-256 of what is
fetched, how it is packed (MacBinary, BinHex, StuffIt, a DiskCopy 4.2 or raw
HFS image), the application inside it, the machine and System it wants, and
what it exercises. That is enough to fetch the same bytes again, anywhere.
Programs of your own go in `manifest.local.json`, never committed.

A program from the Internet Archive -- the Macintosh Garden's collections
(`Macintosh_Garden_Games_Collection_A` ... `_Z`, the `Apps` the same) -- is
named by item, file, checksum, and the disk image inside a zip:

```json
{
  "id": "centipede",
  "title": "Centipede (1987), its first screen",
  "source": {
    "archive": {
      "item": "Macintosh_Garden_Games_Collection_C",
      "file": "centipede.dsk_.zip",
      "sha256": "516b1aa9…",
      "member": "centipede.dsk"
    },
    "path": ":Centipede "
  },
  "machine": "plus",
  "system": "6.0.8",
  "screen": { "seconds": 90, "ticks": 600, "mouse": "330,500" }
}
```

`screen.mjs` fetches it once into `corpus/downloads/<item>/` (not
committed), checks its SHA-256, takes the image out of the zip, pads it to
800K (hfsutils will not mount less; the volume's own size is in its
header) and copies the program out. Names are exact: Centipede's has a
space at its end.

A StuffIt archive names its file instead (`"sit": "Banzai!:Banzai!"`, the
path in the archive), read by `macloom-stuffit` (`cargo run -p
macloom-stuffit --example sit -- ARCHIVE [PATH OUT.bin]` lists it, or
writes one file as MacBinary). Where the entry gives a `path` too, the
file is a disk image -- raw, or DiskCopy 4.2 -- and the program is there.

The reader takes both StuffIt formats, the classic (`SIT!`) and StuffIt 5,
and the methods the Macintosh Garden's archives use: of 31 small game
archives, the classic all use 0 and 13, StuffIt 5's 0, 13 and 15
(Arsenic). Every fork's check agrees in all 31 (`cargo test -p
macloom-stuffit`, over whatever `corpus/downloads/` holds).

## The survey

`node scripts/corpus/survey.mjs [--only SUBSTRING]` takes many programs at
once: every application in the StuffIt archives under `corpus/downloads/`
(BinHexed or in MacBinary too, `.hqx` and `.bin`, and a program so wrapped
by itself)
(type `APPL` with `CODE` resources -- a PowerPC program has none) is given
a manifest entry once (`"exercises": ["third-party", "survey"]`, its first
screen after 600 ticks), recorded on the real Mac and run on MacLoom
(`screen.mjs`), and the outcomes put in one table,
`corpus/reports/survey.md` (not committed): the same, the same but for the
caret, how many pixels differ, and the trap MacLoom stopped at, the stops
most common first. A program over 170K is recorded from the hard disk.

Of what is left apart, some is not MacLoom's to match: ZTerm's on-line
clock and cursor, YellowView's dialogs (the Mac's screen taken before they
come up), Hexnake's and Humpback's animation, BackBay's loading time; and
Azimuth's status line, X 0.000001" and Y 204.372256" on the Mac, 0.000"
both on MacLoom -- numbers the program shows before it has set them,
leftovers in the Mac's memory where MacLoom's is clear. Absynth's manual
loses its heading's last descender row in its own offscreen copy (New
York's glyphs themselves draw as the Mac's, probed: `descender`); Apple
Personal Diagnostics' Director projector fails a colour check the Mac's
fails another way. Virtus VR comes down with an address error on both, but
the Mac's comes earlier, in the Memory Manager with the program's frame
pointer odd; MacLoom runs on to a screen-to-screen copy over the menu bar
before its own (the picture it draws then, an 8-bit pixmap, draws on the
Mac too: `pixbig`). AppDisk tests a bit of a local it never set, a
leftover byte on the Mac's stack ($59) and nought on MacLoom's, and goes
another way. AutoCat unpacks its globals from a `DATA` resource of 28
bytes as three blocks, though it holds two: the third is read from the
heap past the resource, and on both machines its runs overwrite memory --
the Mac's ending in an address error, stray bytes on its desktop, and
MacLoom's in a jump into its own trap stubs -- each from what lies after
the resource in its own heap. AutoLaunch Pro and Apple RAID's SimpleText
call System 7's `DialogDispatch` ($AA68) from a dialog filter; on a Plus
it wraps to `FixMul`, which multiplies a heap pointer by a stack address,
and the program later jumps to the product -- on the Mac to a
coprocessor's instruction, on MacLoom into the System file's map, an
illegal one -- an address only the Mac's own heap layout gives (MacLoom's
dialog is 2782 bytes above the Mac's, its master pointer blocks fewer).
NetTrek seeds `Random` from `TickCount` as it starts, and its stars fall
where that tick puts them.

Of the first 53 (three batches of the Macintosh Garden's games), 27 are
the same as the Mac every pixel (one but for the caret) -- five of them
the Mac's own system error alert, which MacLoom draws from the System's
`DSAT` as the Plus does ("unimplemented trap", "out of memory" for a
missing package, "address error"). Of the rest: five call a Color
QuickDraw trap whose number wraps, on a Plus, into its table and runs what
is there -- an address error or a coprocessor's on the Mac, which MacLoom
does not reproduce; Hexnake, Humpback, 3 in Three and Indy run on, their
animation or timing apart; a few are PowerPC games behind a 68000
cracker's wrapper. Kaz's Checkers, once SANE's sine was in (`PACK 5`,
`kb/topics/sane.md`), is the same as the Mac. Reports are local,
never committed.

## First screens

`scripts/corpus/screen.mjs <id>` takes a program from where the manifest
says, records its screen on the real Mac once (the oracle's recorder with
`--app`: the Plus boots straight into the program, the mouse kept at
`screen.mouse`, the screen read out of RAM after `screen.seconds`), runs it
on MacLoom to `screen.ticks` on its clock with the mouse in the same place,
and compares the two pixel for pixel, the cursor drawn on both. A text
caret's blink is caught on or off by the moment, so a column a line high
that differs is said to be the caret, apart.

| Entry            | What is done                                  | The screen                              |
| ---------------- | --------------------------------------------- | --------------------------------------- |
| `teachtext`      | launched                                      | the same but for the caret's blink      |
| `teachtext-open` | Command-W, Command-O: Standard File's dialog  | **the same, every pixel**               |
| `teachtext-menu` | its File menu held down                       | the same but for the caret's blink      |
| `teachtext-notes`| Notes opened: Return into the System Folder, Return on Notes | **the same, every pixel** |
| `teachtext-save` | "a a" typed, Command-S, saved as "n"          | **the same, every pixel; the file too** |
| `teachtext-apple` | its Apple menu held: the desk accessories    | the same but for the caret's blink      |
| `teachtext-calculator` | Calculator chosen from it               | **the same, every pixel**               |
| `teachtext-calculate` | 7 + 8 = pressed on it: 15                | **the same, every pixel** (SANE)        |
| `teachtext-calculator-close` | closed by its close box           | the same but for the caret's blink      |
| `teachtext-calculator-drag` | dragged by its title, let go       | **the same, every pixel**               |
| `teachtext-calculator-dragging` | dragged, the button held: its outline | **the same, every pixel**       |
| `teachtext-da-battery` | Battery opened                          | the same but for the caret's blink      |
| `teachtext-da-keycaps` | Key Caps opened                         | the same but for the caret's blink      |
| `teachtext-da-findfile` | Find File opened                       | **the same, every pixel**               |
| `teachtext-da-scrapbook` | the Scrapbook opened                  | **the same, every pixel**               |
| `teachtext-da-control` | the Control Panel: its alert (no cdevs) | the same but for the caret's blink      |
| `teachtext-da-alarm` | the Alarm Clock opened                    | the same but for a digit of the seconds (14 pixels: its redraw's period) |
| `teachtext-da-chooser` | the Chooser opened                      | the same but for its AppleTalk buttons (289 pixels: no LAP Manager) |
| `centipede`      | Centipede (Ricardo Batista, 1987), its first dialog | **the same, every pixel**          |
| `battlemac`      | BattleMac (1991), its board and first dialog | **the same, every pixel**               |
| `banzai`         | Banzai!, from a StuffIt 5 archive            | **the same, every pixel**                |
| `crystalraider`  | CrystalRaider, from a StuffIt 5 archive      | **the same, every pixel**                |
| `aspirin`        | Aspirin 1.0, from a classic archive          | the same scene, a moving sprite elsewhere (396 pixels: its time) |
| `deserttrek`     | Desert Trek (325K), from the hard disk       | **the same, every pixel**                |
| `500cards`       | 500 - Cards 1.0.1, from a classic archive    | the same table, another deal (it seeds `Random` from `TickCount` as it starts, which on the Mac waits on its floppy) |

Programs run from the very disk their recording booted (record.mjs keeps
it). A manifest entry may give `documents` (copied beside the program, of
our own writing: `corpus/documents/`) and `input`, a timeline of steps
`tick,kind,a,b` played on the hardware by the recorder's Lua and on
MacLoom's clock, each from the program's launch (kinds as `probe.h`'s:
1 the mouse to v,h; 2 and 3 its button; 4 and 5 key a, by `probe.h`'s
numbers). TeachText's New and Open are disabled while its one window is
open -- its File menu held down shows it -- so its Open is Command-W,
then Command-O. Its Standard File dialog is the System's own `PACK` 3, the
List Manager's `PACK` 0 and their definition procedures, run as guest
code over MacLoom's File Manager. Opening Notes took: `GetFileInfo` (which
must write no more than its 80-byte block: TeachText's glue keeps just that
on its stack, and the rest was its frame), `SetVol`, `OpenResFile` and the
Resource Manager's chain (Notes has no resource fork: -1), and `TECalText`
taking the text's length from its handle (TeachText reads into `hText` and
never sets `teLength`). The held menu's last three pixels were the frame:
`MenuSelect` clips the `MDEF` to the menu's rect, so a separator's dotted
line stops inside it.

Each call TeachText first needed is now measured by a probe of its own --
the window calls by `wincalls`, TextEdit's drawing by `tedisplay` -- and the
two probes corrected what Inside Macintosh alone had given (`MoveWindow`
copies, invisible windows have no regions, `TEActivate` draws no caret,
Booleans are a word's high byte). TeachText's took: `SysEnvirons`
(measured, `environs`), `GetMenu`,
`SetItem`, the window calls a program makes beyond the probes'
(`GetNewWindow`, `SetWTitle`, `SizeWindow`, `MoveWindow`, `ShowWindow`,
`BringToFront`, `DrawGrowIcon`), the cursor (drawn as the ROM draws it),
TextEdit's activation, update, selection and caret, `WaitNextEvent`,
`SystemTask`, the Scrap Manager's start, the Printing Manager's `PrGlue`
with no printer, and the Toolbox Utilities' bit arithmetic.

## Choosing programs

For variety rather than taken whole: small programs spread over what they
exercise -- QuickDraw only; TextEdit; the Sound Manager and the Sound Driver;
Color QuickDraw and the Palette Manager; custom `WDEF`s and `CDEF`s; trap
patching; programs that write to the screen directly; HyperCard stacks
(HyperCard itself as a program); MacApp and THINK Class Library programs;
System 7's Apple events. Classic shareware and freeware first, as their
redistribution is clearest.

## Files a program writes

An entry's `files` (paths from the volume's root) are compared as well as
its screen: the Mac's, on the disk as its run left it (record.mjs keeps it,
`oracle/build/disks/<id>.after.raw`), and MacLoom's, as its run left the
volume (`run --dump-file`) -- type, creator, Finder flags, both forks.
`teachtext-save`'s "n" is the same: `TEXT`/`ttxt`, "a a", no resource fork,
at the root -- where Standard File starts, as it did for Open. TeachText
saved it by `Create`, `GetFileInfo`, `SetFileInfo`, `Open`, `Write`,
`SetEOF` and `FlushVol`, and keeps it open; MacLoom needed `FreeMem`
besides (what the heap has left; inferred).

## Time on the real Mac

MacLoom's disk is instant; the Plus's floppy is not. Opened at tick 330,
the Calculator is still being read when a press comes at 400 on the real
Mac -- its update comes after the press, its keys not yet drawn
(`teachtext-calculator-dragging` first showed this). An entry's input
leaves the Mac time for what it reads from the disk before it is pressed.

## The clock

The Plus's clock is the host's. As a screen is taken the recording keeps
it beside the screen (`corpus/reports/<id>.time`): `Time`, how many ticks
before it last went on, and the ticks from the program's launch.
`screen.mjs` gives it to MacLoom (`run --time`), whose clock is then the
same at the same moment from the launch, and goes on at the same ticks.

## The first programs from outside Apple

Centipede and BattleMac, both THINK C programs, from the Macintosh Garden's
disk images. What they took: `SizeRsrc`, `GetResAttrs` (THINK C's
segment loader checks a segment's size and attributes); `LoadSeg` called
through its trap address (the stub's return made the PC before the trap
runs, so `LoadSeg` sees its jump table entry); `QDExist` and `WWExist`
$FF at launch, as the real Mac leaves them (THINK C's start-up calls
`InitGraf` only so); `GetNewMBar` and `SetMenuBar`; `SetStdProcs`;
`AddPt`, `SubPt`; `MapRgn`, `MapRect`, `MapPt`; `FixRatio`, `FixMul`,
`FixRound`; and `ModalDialog` letting time pass on an event it does not
take -- an update for a window behind the dialog, which `GetNextEvent`
gives again until it is drawn -- where it had spun, the clock stopped.

## What the survey's programs took

Each the first a program stopped at, then the next: `Gestalt`'s `te  `
(styled TextEdit, which Big Race USA's patcher then uses: laid out run by
run, its `styl` scrap's every style); `CNTL` and `PICT` dialog items, and
the window's other controls drawn with its dialog; version-2 pictures (a
1-bit pixmap drawn, a direct pixmap passed over as the Plus passes it);
pictures' bits unpacked on the stack, not the heap (Blockade); SANE's
decimal strings (`PStr2Dec`, `Dec2Str`, `CStr2Dec`, probed: `decstr`);
`HideDItem`, `ShowDItem`, `ErrorSound`, `Munger`; the dialog's own TE
record holding its first edit item (probed: `dlgte`; Apple's Campus
Installer measures a text by it) and `ParamText`'s strings in `DAStrings`;
`Control` and `Status`; lines drawn into an open region and polygons
(probed: `rgnlines`; Hexnake, Humpback); `UnloadSeg`, and `LoadSeg` working
on the jump table in memory and returning six bytes back (a program's own
loader, Labyrinth's; one unpacking itself); the Resource Manager's indexed
calls; `NewEmptyHandle`, `MaxMem`, `GetZone`, `HandleZone`, `SetGrowZone`;
`RealFont`, `CmpString`, `RelString`, `UprString`, `GetAppParms`,
`InsMenuItem`, `ShowHide`, `TEAutoView`, `GetOSEvent`, `OSEventAvail`; and
a heap that reuses what is disposed once its end is reached (the Labyrinth
readme makes and disposes regions all its life). Then: the System's error
alert and the 68000's exceptions leading to it; vertical retrace tasks
(Labyrinth's game); the Sound Manager's calls, silent; `Lo3Bytes` and
`FSFCBLen` (measured); the boot's screen and arrow under a program that
draws nothing yet; `NewString`, `GetWVariant`, `GetItemCmd`,
`InitResources`, `SetZone`, `KillIO`, `StackSpace`, `StdBits`,
`CalcMask`, `SeedFill`; pictures' mask regions (Mystery Box); System 7's
`_HFSDispatch` selectors refused as 6.0.8 refuses them (measured); and a
full path's volume taken from its name.

## Too big for the oracle's floppy

The oracle boots the Plus from an 800K floppy that System 6.0.8 mostly
fills: a program of more than about 300K does not fit beside it (Desert
Trek, 325K; the survey takes 170K as its line, an archive's forks being
smaller than the file the oracle's disk tools copy). Such an entry says
`"disk": "hd"`, and is recorded from the
oracle's SCSI hard disk (`oracle/README.md`, "The hard disk").

## What the StuffIt programs took

`GetNewControl`, `SetFontLock`, `ReserveMem`, `Gestalt` (probed:
`gestalt`), `MovePortTo`, `GetFNum`, `GetFontName`, `Random` (probed:
`random`), `GetFCBInfo`, `PBHGetVolParms` (probed: `volparms`, which
System 6.0.8 refuses), `OpenRFPerm`, `IsDialogEvent`, `StuffHex`; version-1
pictures whole (`DrawPicture` makes each recorded call again); the VIA's
registers (MPW's `SetSoundVol` glue writes register A itself); and a
machine as a program finds it: `Ticks` 2400 at the launch and `Time` a
date, not nought -- a program seeding `Random` from either got nought for
ever.
