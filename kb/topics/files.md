---
kind: topic
name: Files
probes: [files]
source: crates/macloom-toolbox/src/managers/disk.rs
---

The File Manager's view of the disk a program was launched from: the
default volume, the volume's description, working directories, the
catalog, and a file opened and read.

## Observed behaviour

On a Mac Plus under System 6.0.8, booted from the oracle's own disk
("Oracle": a System Folder with the System, the Finder and the probe),
[[probe:files]]. 31 records; 27 agree, the rest a known gap.

- [[measured]] The default volume is a working directory, $8023, on the
  System Folder (folder 16), its owner 'ERIK' -- the Finder's, though the
  Finder never ran: `GetVol` gives it and the volume's name. The volume
  itself is -1, on drive 1, its driver -5.
- [[measured]] Open files show in the catalog: the System file's resource
  fork is FCB 2, the probe's -- the program running -- $11C, three FCBs of
  94 bytes on (the two between, the volume's extents and catalog files);
  `ioFlAttrib` has bit 7 (open) and bit 2 (resource fork open) for each.
- [[measured]] `PBGetCatInfo` by index walks a folder in the catalog's
  order, `fnfErr` past its end, nothing written; index -1 is the folder
  itself (the root's name is the volume's); by name it takes a name in a
  working directory, a full path from the volume's name, or a partial one
  from a colon, without regard to case, and leaves the name as given.
- [[measured]] `GetFileInfo` by index (`$A00C` with a working
  directory, `$A20C` with a directory ID) counts the folder's files alone,
  its folders passed over, `fnfErr` past the last; nothing is written past
  the block's 80 bytes [[probe:finfoindex]]. Jam Session keeps an 80-byte
  block below its frame: a folder's 104-byte record wrote over its return
  address.
- [[measured]] `GetFileInfo` with an index of 0 or below looks up the name.
  Only files are found: a folder's name, or an empty one, gives `fnfErr`
  (−43), and nothing in the block is written. `GetCatInfo`'s "−1 means the
  folder" rule does not apply. A name with a colon inside but not in front
  ("FN Neg:f") is a full path: its volume isn't found, so `nsvErr` (−35)
  [[probe:finfoneg]]. A Director projector, Apple Personal Diagnostics'
  demo, asks `GetFileInfo` about "System Folder" at index −1. On the Mac it
  isn't found, and the projector goes on to its movie.
- [[documented]] A full path names its own volume, whatever the reference
  says, and `GetVolInfo` with no index takes a path's volume before the
  reference [Inside Macintosh IV-99, IV-104; observed: Mechanical Anarchy
  passes one with its reference unset].
- [[measured]] `PBHGetVInfo`'s `ioVNmFls` is the files of the folder the
  reference names: three by the working directory, none by the volume or
  by index (the root has no files). Its other fields are the master
  directory block's -- but three: attributes $0060 (the disk's $0100),
  1570 allocation blocks (the disk's 1594), a write count of 6 (the disk's
  4), a booted Mac's own (a known gap, `files:vinfo`).
- [[measured]] Reading: `ioPosMode` at the mark, from the start, from the
  mark; past the end, `eofErr` with what was there and the mark at the end;
  `SetFPos` past the end, `eofErr` and the mark at the end; a missing file
  `fnfErr`; a volume not there `nsvErr`.
- [[measured]] Two dates are the host's, not the disk's, and are written
  nought by the probe: the volume's last modification (the disk is written
  afresh each recording) and the System Folder's (the boot writes into it).

## In memory

[[probe:fsdata]], the File Manager's structures read directly, as
Standard File and other programs read them -- 6 records; the VCB, both
drive queue elements and the working directory table agree byte for byte:

- [[measured]] The VCB holds the master directory block's fields, but:
  attributes 0 (the disk's "unmounted cleanly" cleared while mounted), the
  allocation pointer 0, the write count the disk's and two (the boot's
  writes), the extents and catalog files' sizes in allocation blocks, their
  FCBs $60 and $BE, `qType` $0080, `vcbOffsM` 3. `PBHGetVInfo`'s 1570
  allocation blocks and attributes $0060 are not the VCB's (1594, 0).
- [[measured]] The drive queue: the internal drive (1) with the disk, its
  flag bytes 00 02 01 FF; the external (2) empty, 00 00 01 FF; both driver
  -5. Standard File finds the drives and the volume through it and the VCB
  queue: without them its list was empty and Eject dimmed.
- [[measured]] The FCB buffer holds 40, the WDCB table 40; a working
  directory's reference is $8001 and its WDCB's offset: the boot leaves
  three on the System Folder -- $8003 (owner $1528), $8013, $8023 ('ERIK').
- FCBs agree but for what the Mac's running leaves in them: each fork's
  current position, the B-trees' control block pointers and clump sizes
  (a known gap, `fsdata:fcbs`).

- [[measured]] Booted from the hard disk, a Plus's drive queue has the
  two floppy drives empty (flags $000001FF, size $FF) and a third, the
  SCSI disk: drive 8, the SCSI driver of ID 6 (-39), qType 1, its size in
  blocks, flags $00080100 -- byte 1's $08 not ejectable, which Standard
  File reads to dim its Eject button (BBEdit). MacLoom takes a volume
  over 1440K for the hard disk (`fsdatahd`). `BootDrive` ($210) is the
  boot's working directory, $8023, from either (`fsdata`, `fsdatahd`).

## Writing

[[probe:writes]] changes the boot volume through the File Manager -- 36
records, all agreed:

- [[measured]] `PBHCreate` makes an empty file, no type or creator, the
  volume's next ID its own (IDs are not used again: a folder made after a
  file deleted takes the next); a name taken is `dupFNErr` (-48).
  `DirCreate` gives the new folder's ID in `ioDirID`.
- [[measured]] `PBWrite` puts the bytes where `ioPosMode` says -- at the
  mark, from the start, from the end, from the mark -- grows the fork, and
  gives the mark after them in `ioPosOffset`. A path opened `fsRdPerm` is
  `wrPermErr` (-61). `PBSetEOF` grows or cuts.
- [[measured]] A fork's physical length is its length in whole allocation
  blocks (512 bytes); but while it is open its path holds the volume's
  clump, 4 blocks, at a time: 100 bytes take 4 free blocks, 3000 take 8,
  cut to 40 still 8; closed, the 1 its length needs. The free block count
  shows it.
- [[measured]] `GetCatInfo` of an open file: `ioFRefNum` its first path,
  `ioFlAttrib` $80 and $08 for the data fork open ($04 the resource).
- [[measured]] `PBDelete` of an open file is `fBsyErr` (-47); deleting
  gives the blocks back; deleting again is `fnfErr`. `PBRename` takes the
  new name from `ioMisc`.
- [[measured]] `PBSetFInfo` sets `ioFlFndrInfo` and the dates: TeachText
  sets `TEXT`/`ttxt` by it as it saves, and the Mac's disk and MacLoom's
  agree [corpus: `teachtext-save`, its file compared]. Not yet probed on
  its own.
- [[measured]] The File Manager traps' flag bits: the word's bit 9 is the
  HFS variant (`PBHOpen`, `$A200`), bit 10 asynchronous. (MacLoom read the
  HFS bit as bit 10 until `writes` made a file inside a folder by
  `ioDirID`; the Memory Manager's `,CLEAR` -- bit 9 too -- the same.)

- [[measured]] `GetVolInfo` (`$A007`, before HFS) fills a 64-byte block,
  to `ioVFrBlk`, and nothing past it: written as `PBHGetVInfo`'s 122, it
  overwrote the Scrapbook's return address on its stack [corpus:
  `teachtext-da-scrapbook`]. (So, before it, `GetFileInfo`'s 80.)
- [[measured]] `SetVol` given reference 0 and no folder leaves the default
  as it is [corpus: Key Caps and the Scrapbook].

- [[measured]] `PBSetCatInfo` (`HFSDispatch` 10) finds its file or
  folder by `ioNamePtr` and `ioDirID` alone -- `ioFDirIndex` makes no
  difference, and an empty name with a folder's ID is that folder -- and
  sets bytes 32 to 47 (a file's `FInfo`, a folder's `DInfo`), the three
  dates (72 to 83) and bytes 84 to 99 (the extended info). Nothing else
  in the block is read and none of it is changed; a name not there is
  `fnfErr` [[probe:setcat]]. The AppleFacts installer sets its own Finder
  flags so.
- [[measured]] `PBGetCatInfo` of a folder writes nothing past byte 104,
  where a `DirInfo` ends; of a file, `ioFlClpSiz` at 104 too, to 108
  [[probe:setcat]]. Ballade keeps a 104-byte block on its stack for a
  folder's.

## The driver's blocks

- [[measured]] `_Read` to the volume's driver -- `ioRefNum` the VCB's
  `vcbDRefNum`, -5 for the floppy's Sony driver, -39 for the SCSI disk's
  at ID 6 -- reads the volume's blocks: the position from its start, taken
  to its block; `ioPosOffset` left as given. A count not a whole number of
  blocks is `paramErr` (-50), nothing read; a read past the end the same.
  One crossing the end is `paramErr` as well, the Sony driver having read
  the blocks there are, the SCSI driver none [[probe:drvread]]
  [[probe:drvreadhd]].
- [[measured]] The master directory block reads as the mount wrote it:
  `drAtrb`'s bit 8 (unmounted cleanly) cleared, `drAllocPtr` nought,
  `drWrCnt` one more than the disk had [[probe:drvread]]
  [[probe:drvreadhd]].
- [[observed]] 1st Aid HFS reads the boot blocks, the master directory
  block and its copy at the volume's end so; refused (MacLoom's
  `rfNumErr`), it named the disk "Damaged Disk".

## System 7's selectors

- [[measured]] `_HFSDispatch` with a selector System 7 added -- 20 (file
  IDs), 26 `PBHOpenDF`, 27 `PBHOpenRF`, 48 `PBHGetVolParms`, 63 -- answers
  `paramErr` under 6.0.8, the block untouched [[probe:volparms]]. MacLoom
  answers every selector from 18 up so (Kaz's Checkers asks 26).

## Implementation

`crates/macloom-toolbox/src/managers/disk.rs`, on `macloom-hfs`. Programs
are launched from a volume by `launch_from_disk`; the conformance replay
does so from the disk each recording keeps (`oracle/build/disks/`).
Writes change the volume in memory (`macloom-hfs`'s `create_file`,
`set_fork`, `delete` ...), not the image. Not yet: more volumes,
`SetCatInfo`, `CatMove`, `OpenWD`'s numbering beyond the first (16 on,
inferred).
