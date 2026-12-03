---
kind: topic
name: The SCSI Manager
probes: [scsi, scsihd]
source: crates/macloom-toolbox/src/managers/scsi.rs
---

The SCSI bus as the oracle's Plus has it, and the SCSI Manager
(`_SCSIDispatch`, `$A815`) a program asks of it.

## Observed behaviour

- [[measured]] MAME's Plus has an Apple CD-ROM, no disc, at ID 3; its hard
  disk at 6 where it boots from one (a Seagate ST225N, 40,960 blocks of 512
  -- the 20 MB disk `install-hd.mjs` makes), else nothing at 6; the Mac at
  7. No other ID answers [[probe:scsi]] [[probe:scsihd]].
- [[measured]] `SCSIGet` takes the bus; again before a select,
  `scMgrBusyErr` (7). `SCSISelect` of an ID nothing answers fails,
  `scCommErr` (2), 14 or 15 ticks on, the bus free again.
- [[measured]] The CD-ROM: `INQUIRY` "SONY CD-ROM CDU-8002 1.8g"; `TEST
  UNIT READY` status 2; `REQUEST SENSE` not ready; `READ CAPACITY` no data
  (the read `scPhaseErr`, 5) and status 2. The hard disk: its `INQUIRY`,
  ready, no sense, its capacity. Both refuse `READ DEFECT DATA` alike: no
  data, status 2. `SCSIComplete` gives the status and message 0.
- [[measured]] `MODE SENSE`: both devices give every page ($3F); the hard
  disk its page 3 too; page $20 both refuse, and page 3 the CD-ROM --
  status 2, no data (the read `scPhaseErr`) [[probe:scsi]]
  [[probe:scsihd]]. Vision asks the boot disk for page $20.
- [[measured]] `INQUIRY` of 96 bytes, as Vision asks: the CD-ROM gives
  all 96, its 36 and 15 more, then noughts; the hard disk 56, as its
  additional length ($34) says, then one byte more, nought -- taken to be
  its status, read as the bus turns -- and the read is `scPhaseErr` (5),
  the rest of the buffer as it was. With EVPD set, page $80 (the serial
  number): neither has it -- no data, status good, the read `scPhaseErr`
  [[probe:scsi]] [[probe:scsihd]].
- [[observed]] Vision 3.0.3J asks the hard disk these as its copy
  protection starts (code of its own, `CCOD` -123 and -122, its dialogs
  "ME: ..."): it looks for "Key.Vision 3.0 0" to "50" on each volume,
  writes "xtern MSF 0" (824 bytes on the Mac, two fields its clock's), and
  asks the floppy drive's `DriveStatus`. In MacLoom it ends in "this copy
  is not authorised, insert the master disk" (a negative error at its
  switch) and quits, to start again; on the Mac it went on to the
  program's own code (CODE 1, 53, 15) and 68020 code, an illegal
  instruction on a Plus, by 45 seconds. The SCSI and drive answers are
  the Mac's; where the two part is not yet found.
- [[measured]] `SCSIStat`: $1800 free after a floppy's boot or a reset,
  $1000 after a transaction or the hard disk's boot, $40 more while taken.
- [[observed]] ZipIt's SoftLock selects the boot disk and asks its defect
  list, refused: "Your SoftLock ID is none" -- the same as the Mac's,
  every pixel.

- [[observed]] A selector past the SCSI Manager's (0 to 12) -- viahttp's
  readme calls 63 -- is the System's "unimplemented trap", error 12.

## Implementation

- MacLoom keeps the bus's state between calls and answers the commands
  above from tables of the Mac's bytes; the transfer blocks' `scInc`,
  `scNoInc`, `scAdd`, `scLoop`, `scNop` and `scStop` are run. The hard
  disk's reads and writes, other commands, and the other selectors stop
  MacLoom by name.
