//! How long the disk takes to read: the time a read of the volume's blocks
//! costs, passed on the clock as the Mac passes it waiting for its driver.
//!
//! A floppy is 80 cylinders of two sides (one, on a 400K disk), in five
//! zones of sixteen cylinders, each holding a sector fewer a track than the
//! one before (12 down to 8) and turning faster (394, 429, 472, 525 and 590
//! revolutions a minute). A track's sectors lie two apart, 0, 6, 1, 7, ...
//! for eleven: a read of the next sector waits for the one between to pass.
//! The driver keeps the sectors it saw go by on the way to those it wanted,
//! the last track's alone, and a read of one of those costs nothing; a
//! sector it delivered is not kept, and reading it again waits a whole
//! turn. Seeking costs little beside the turn it then waits for: some 0.01
//! tick a cylinder, and 2 ticks more to change speed for another zone, the
//! disk's angle carried on through the change [measured: `disktime`,
//! `disktime2`; the model fitted to their records].
//!
//! Single reads turn on where the disk is in its turn, and the model is
//! off by up to 13 ticks in one, 23 in a fixture's sum of twenty; its sums
//! come within 4 and 5 percent of the Mac's, which is what the conformance
//! test holds it to (`TIMED`). Known misses: reads of one block after
//! another on the 11-sector tracks take the Mac 1.1 ticks each, the model
//! 1.6 (`disktime2` `seq 400 44`: 48 ticks, MacLoom 71); and the first read
//! after the boot took the Mac 1 tick, the model 9.
//!
//! The SCSI hard disk: some 0.21 tick a read, and 0.085 a block more past
//! its first [measured: `disktimehd`, `disktime2hd`, each within a tick].
//!
//! The File Manager: a read of part of a block goes through its cache, and
//! costs nothing where the block is there -- ten reads of a file's first
//! 100 bytes take 1 tick on either disk; whole blocks it reads straight
//! from the disk [measured: `filetime`, `filetimehd` `read`]. Its calls
//! that write take as long as the probes found them to, by the call, not
//! by the blocks they write: on a floppy `PBCreate` 0.95 ticks (the
//! `Create` glue's `SetFInfo` 0.65 more), `SetFInfo` 0.65, `Open` 0.25, a
//! write within a block 0.75 and one of whole blocks 0.6 and 1.4 a block,
//! `Close` 5 where a write left part of a block held, `FlushVol` 15.5
//! where anything changed since the last, 0.3 where not, `Delete` 1.4; on
//! the hard disk a good deal less but for `Create` and `Delete`, the File
//! Manager's own work, and its `FlushVol` 1.8 after a change to the
//! catalog, 0.4 after one to a file's data alone [measured: `filetime`,
//! `filetimehd`, held to their sums as `disktime`'s].
//!
//! Not modelled: how many blocks the cache holds (16 here, unmeasured);
//! what it reads of the catalog and extents trees to find a file; the
//! time the ROM's own routines take beside the driver's wait.

use std::collections::VecDeque;

use crate::devices::TICK;
use crate::mac::Mac;

/// The 68000's clock, cycles a second.
const CLOCK: u64 = 7_833_600;
/// A floppy read's own time, beside the disk's.
const FLOPPY_CALL: u64 = TICK / 20;
/// A floppy seek's, a cylinder.
const SEEK_CYLINDER: u64 = TICK / 100;
/// The drive's change of speed, from one zone to another.
const SPEED_CHANGE: u64 = 2 * TICK;
/// A hard disk read's time, and a block's past its first.
const HD_CALL: u64 = TICK * 21 / 100;
const HD_BLOCK: u64 = TICK * 85 / 1000;
/// Revolutions a minute, by zone.
const RPM: [u64; 5] = [394, 429, 472, 525, 590];

/// Where the floppy's head is, how far round the disk has turned, and what
/// its driver kept of the last track.
#[derive(Debug, Default, Clone)]
pub struct DiskClock {
    cylinder: u32,
    zone: usize,
    /// The disk's angle, in turns, at the cycle `since`: it turns on from
    /// there at its zone's speed, its angle carried through a change.
    angle: f64,
    since: u64,
    /// The track (cylinder, side) the driver last read, and the sectors of
    /// it kept, by bit.
    track: Option<(u32, u32)>,
    kept: u16,
    /// The File Manager's cache: the volume's blocks it holds, the latest
    /// last.
    cache: VecDeque<u32>,
    /// Written since the last `FlushVol`: a fork's data (1), or the
    /// catalog -- a file made, deleted or its information set (2).
    dirty: u8,
}

/// The blocks the File Manager's cache holds (unmeasured).
const CACHE_BLOCKS: usize = 16;

/// A File Manager call that writes, for its time (`Mac::file_time`).
#[derive(Debug, Clone, Copy)]
pub enum FileOp {
    Create,
    Delete,
    SetInfo,
    Open,
    /// A fork's bytes from `at` to `end` written.
    Write {
        at: u32,
        end: u32,
    },
    /// A fork closed with part of a block held.
    Close,
    Flush,
}

/// Hundredths of a tick, in cycles.
const fn hundredths(n: u64) -> u64 {
    TICK * n / 100
}

/// A floppy block's cylinder, side, sector and the track's sector count and
/// zone; `None` past the disk's end.
fn place(block: u32, sides: u32) -> Option<(u32, u32, u32, u32, usize)> {
    let mut b = block;
    for zone in 0..5 {
        let n = 12 - zone as u32;
        let per = 16 * sides * n;
        if b < per {
            let cylinder = zone as u32 * 16 + b / (sides * n);
            let r = b % (sides * n);
            return Some((cylinder, r / n, r % n, n, zone));
        }
        b -= per;
    }
    None
}

/// The sector under the head in slot `slot` of a track of `n`: two apart,
/// the first half's in the even slots.
fn sector_in(slot: u32, n: u32) -> u32 {
    if slot.is_multiple_of(2) {
        slot / 2
    } else {
        n.div_ceil(2) + slot / 2
    }
}

impl DiskClock {
    /// The cylinder the floppy's head is over.
    pub fn cylinder(&self) -> u32 {
        self.cylinder
    }

    /// The disk's angle at `t`, in turns. (Cycles to a double lose
    /// nothing short of 2^53, some 36 years of them.)
    #[allow(clippy::cast_precision_loss)]
    fn angle_at(&self, t: u64) -> f64 {
        let turns = (t - self.since) as f64 * RPM[self.zone] as f64 / (60 * CLOCK) as f64;
        (self.angle + turns).fract()
    }

    /// The cycles at which a floppy read of `count` blocks from `first`,
    /// begun at `now`, ends.
    /// (A wait, a fraction of a turn: its cycles fit a double and back.)
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn floppy(&mut self, now: u64, first: u32, count: u32, sides: u32) -> u64 {
        let mut t = now + FLOPPY_CALL;
        let mut block = first;
        let end = first + count;
        while block < end {
            let Some((cylinder, side, sector, n, zone)) = place(block, sides) else {
                break;
            };
            // The blocks of this track the read wants.
            let mut want: u16 = 0;
            let mut s = sector;
            while block < end && s < n {
                want |= 1 << s;
                s += 1;
                block += 1;
            }
            if self.track == Some((cylinder, side)) {
                want &= !self.kept;
            } else {
                self.track = Some((cylinder, side));
                self.kept = 0;
            }
            if want == 0 {
                continue;
            }
            if cylinder != self.cylinder {
                t += SEEK_CYLINDER * u64::from(cylinder.abs_diff(self.cylinder));
                self.cylinder = cylinder;
            }
            if zone != self.zone {
                self.angle = self.angle_at(t);
                self.since = t;
                self.zone = zone;
                t += SPEED_CHANGE;
            }
            let each = 60 * CLOCK / (RPM[zone] * u64::from(n));
            let mut seen: u16 = 0;
            while want != 0 {
                // To the start of the next sector, and through it.
                let at = self.angle_at(t) * f64::from(n);
                let slot = (at - 1e-9).ceil();
                t += ((slot - at) * each as f64) as u64;
                let s = sector_in(slot as u32 % n, n);
                t += each;
                if want & (1 << s) != 0 {
                    want &= !(1 << s);
                } else {
                    seen |= 1 << s;
                }
            }
            self.kept |= seen;
        }
        t
    }
}

impl Mac {
    /// A read of the volume's blocks by its driver: `count` from `first`,
    /// its time passed. Nothing where no volume is mounted.
    pub(crate) fn disk_read_time(&mut self, first: u32, count: u32) {
        if count == 0 {
            return;
        }
        let now = self.cpu.cycles;
        let Some(disk) = self.disk.as_mut() else {
            return;
        };
        self.cpu.cycles = if disk.is_hard_disk() {
            now + HD_CALL + HD_BLOCK * u64::from(count - 1)
        } else {
            let sides = if disk.volume.image_len() <= 400 * 1024 {
                1
            } else {
                2
            };
            disk.clock.floppy(now, first, count, sides)
        };
    }

    /// A read of a fork's bytes, `len` from `at`, through the File Manager:
    /// a block it reads part of through its cache, where it may be already;
    /// whole blocks by a driver read for each run of them on the volume.
    pub(crate) fn fork_read_time(
        &mut self,
        file: macloom_hfs::Id,
        fork: macloom_hfs::Fork,
        at: u32,
        len: u32,
    ) {
        if len == 0 || self.disk.is_none() {
            return;
        }
        let end = at + len;
        let (first, last) = (at / 512, (end - 1) / 512);
        let (whole_from, whole_to) = (at.div_ceil(512), end / 512);
        let mut partial = Vec::new();
        if !at.is_multiple_of(512) || end < (first + 1) * 512 {
            partial.push(first);
        }
        if !end.is_multiple_of(512) && last != first {
            partial.push(last);
        }
        for block in partial {
            self.cached_read_time(file, fork, block);
        }
        if whole_to > whole_from {
            let runs = self
                .disk
                .as_ref()
                .map(|d| {
                    d.volume.fork_blocks(
                        file,
                        fork,
                        whole_from * 512,
                        (whole_to - whole_from) * 512,
                    )
                })
                .unwrap_or_default();
            for (first, count) in runs {
                self.disk_read_time(first, count);
            }
        }
    }

    /// One block of a fork read through the File Manager's cache.
    fn cached_read_time(&mut self, file: macloom_hfs::Id, fork: macloom_hfs::Fork, block: u32) {
        let Some(disk) = self.disk.as_mut() else {
            return;
        };
        let Some(&(volume_block, _)) = disk
            .volume
            .fork_blocks(file, fork, block * 512, 512)
            .first()
        else {
            return;
        };
        let cache = &mut disk.clock.cache;
        if let Some(i) = cache.iter().position(|&b| b == volume_block) {
            cache.remove(i);
            cache.push_back(volume_block);
            return;
        }
        if cache.len() == CACHE_BLOCKS {
            cache.pop_front();
        }
        cache.push_back(volume_block);
        self.disk_read_time(volume_block, 1);
    }

    /// The time a File Manager call that writes takes (`FileOp`).
    pub(crate) fn file_time(&mut self, op: FileOp) {
        let Some(disk) = self.disk.as_mut() else {
            return;
        };
        let hard = disk.is_hard_disk();
        let clock = &mut disk.clock;
        let pick = |floppy: u64, hd: u64| hundredths(if hard { hd } else { floppy });
        let time = match op {
            FileOp::Create => {
                clock.dirty = 2;
                pick(95, 110)
            }
            FileOp::Delete => {
                clock.dirty = 2;
                pick(140, 140)
            }
            FileOp::SetInfo => {
                clock.dirty = 2;
                pick(65, 50)
            }
            FileOp::Open => pick(25, 40),
            FileOp::Write { at, end } => {
                clock.dirty = clock.dirty.max(1);
                let blocks = u64::from((end / 512).saturating_sub(at.div_ceil(512)));
                match (blocks, hard) {
                    (0, false) => hundredths(75),
                    (0, true) => hundredths(20),
                    (n, false) => hundredths(60 + 140 * n),
                    (n, true) => hundredths(30 + 10 * (n - 1)),
                }
            }
            FileOp::Close => {
                clock.dirty = clock.dirty.max(1);
                pick(500, 60)
            }
            FileOp::Flush => match std::mem::take(&mut clock.dirty) {
                2 => pick(1550, 180),
                1 => pick(1550, 40),
                _ => pick(30, 20),
            },
        };
        self.cpu.cycles += time;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places() {
        assert_eq!(place(0, 2), Some((0, 0, 0, 12, 0)));
        assert_eq!(place(12, 2), Some((0, 1, 0, 12, 0)));
        assert_eq!(place(384, 2), Some((16, 0, 0, 11, 1)));
        assert_eq!(place(1599, 2), Some((79, 1, 7, 8, 4)));
        assert_eq!(place(1600, 2), None);
        assert_eq!(place(799, 1), Some((79, 0, 7, 8, 4)));
    }

    #[test]
    fn interleaves() {
        let order: Vec<u32> = (0..11).map(|k| sector_in(k, 11)).collect();
        assert_eq!(order, [0, 6, 1, 7, 2, 8, 3, 9, 4, 10, 5]);
        let order: Vec<u32> = (0..12).map(|k| sector_in(k, 12)).collect();
        assert_eq!(order, [0, 6, 1, 7, 2, 8, 3, 9, 4, 10, 5, 11]);
    }
}
