---
kind: topic
name: How long the disk takes
probes: [disktime, disktime2, disktimehd, disktime2hd, filetime, filetimehd, sonytrack, sonystatus, sonystatushd, sonytags]
source: crates/macloom-toolbox/src/managers/disktime.rs
---

The time the Mac waits for its disk: on a floppy several ticks a read,
which a program loading its pictures and code from it spends before it
draws; MacLoom passes the same time on its clock.

## Observed behaviour

- [[measured]] From the 800K floppy, a driver `_Read` of 48 blocks takes
  37 to 47 ticks, 96 blocks 76 to 85, the outer zones slower (12 sectors
  a track at 394 rpm) than the inner (8 at 590) [[probe:disktime]].
- [[measured]] One block read twenty times takes a turn of the disk each:
  183 ticks in the outer zone, 168, 151, 137 and 122 inward -- the turn's
  time at 394, 429, 472, 525 and 590 rpm. The driver does not keep a
  sector it has delivered [[probe:disktime2]].
- [[measured]] One block after another, a call each, takes some 1.5 ticks
  a block -- two sectors' time, the sectors lying two apart -- but 1.1 on
  the 11-sector tracks; the next block straight after one read alone, 0
  ticks: the driver keeps the sectors it saw pass on the way
  [[probe:disktime]] [[probe:disktime2]].
- [[measured]] Two blocks on the two sides of one cylinder, read by turns,
  take a turn each (174 for twenty); on cylinders far apart, less (116,
  80): a seek is quick beside the turn [[probe:disktime2]].
- [[measured]] From the SCSI hard disk: 0 to 1 tick a read of one block,
  4 or 5 for twenty, 8 or 9 for 96 blocks at once [[probe:disktimehd]]
  [[probe:disktime2hd]].
- [[measured]] Saving a small file, as a program saving its state after
  every event does -- `Create`, `SetFInfo`, `Open`, a 100-byte `Write`,
  `Close`, `FlushVol` -- takes some 25 ticks on the floppy, most of it the
  close (5) and the flush (15.5); on the hard disk 4.7, of which `Create`
  and `Delete` take as long as on the floppy, the File Manager's own work
  [[probe:filetime]] [[probe:filetimehd]].
- [[measured]] Ten reads of a file's first 100 bytes: 1 tick, the block
  in the File Manager's cache [[probe:filetime]].
- [[measured]] The floppy's head as a program starts: on its own code's
  cylinder (58), moved by `InitWindows` reading the desktop's pattern
  (`PAT ` 16, cylinder 29); `InitMenus` reads nothing -- the System's
  MBDF is in memory from the boot, and the ROM has none of its own; nor
  do `InitGraf`, `InitFonts`, `TEInit`, `InitDialogs`, `InitCursor`
  [[probe:sonytrack]].
- [[measured]] The floppy driver's `Status` csCode 8 (`DriveStatus`)
  gives the drive's `DrvSts`: the head's track (booted from the hard
  disk, $FF00; the empty second drive, 0), then its drive queue element's
  flags and fields; drive 0 `nsDrvErr`, drive 3 "not installed" ($FF)
  and `noErr`; any other csCode `statusErr`. It answers so booted from
  the hard disk too [[probe:sonystatus]] [[probe:sonystatushd]].
- [[measured]] The floppy driver's `Control` takes csCode 8,
  `SetTagBuffer` (csParam the buffer, nil none), and 5 and 9, each
  `noErr`; 99 `controlErr`. Each read leaves the blocks' tags, twelve
  bytes a block, in `BufTgFNum` ($2FC) and in the tag buffer where one is
  set -- nought, the oracle's images having none [[probe:sonytags]].
  Animation Toolkit's copy protection reads block 33 so; MacLoom answered
  `notOpenErr`.
- [[observed]] SimRabbit saves its state on every event: some 110 times
  in its first 3000 ticks on the Mac; untimed, MacLoom saved 65,536 times
  and went on to quit and relaunch, its menu bar blinking.
- [[observed]] BackBay, loading some 106 KB of pictures and code from its
  floppy, drew its screen 445 ticks after MacLoom did; with the disk timed,
  some 160.

## Implementation

`managers/disktime.rs`: a floppy's head, the disk's angle, and the sectors
the driver kept of the last track; each read finds its blocks' tracks,
seeks, and waits for each wanted sector to come round, the time passed by
the cycle. The hard disk: 0.21 tick a call, 0.085 a block past the first.
Charged at the driver's `_Read`, a file's `_Read` (its fork's blocks, by
`macloom_hfs::Volume::fork_blocks`; part of a block through a cache of 16,
its size unmeasured), and a resource read from its file. The File
Manager's calls that write (`FileOp`) are charged by the call, as measured.

The floppy's single reads turn on where the disk is in its turn: the model
is held to its fixtures' sums, within 10 percent (they come within 4 and
5), the hard disk's records each within a tick (the conformance test's
`TIMED`).

Not yet: the File Manager's reads of the catalog and extents
trees, the resource map's read at `OpenResFile`; the ROM's own time.
