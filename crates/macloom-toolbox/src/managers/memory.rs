//! The Memory Manager: heap zones in guest memory, as the Plus ROM keeps
//! them, block for block.
//!
//! A zone is its 52-byte header -- `bkLim`, `purgePtr`, `hFstFree`,
//! `zcbFree`, `gzProc`, `moreMast`, its flags, `purgeProc`, `allocPtr` --
//! then its blocks, one after another to `bkLim`, where a 12-byte trailer
//! ends it. Each block has an eight-byte header: its tag (bits 31 and 30:
//! free, nonrelocatable, relocatable), the bytes its logical size falls
//! short of its physical one (bits 27 to 24), its physical size (the low 24
//! bits, the header's eight among them, even, 12 at the least); then a
//! relocatable block's master pointer less the zone, or a nonrelocatable
//! one's zone. Free master pointers are chained from `hFstFree`, each
//! holding the next.
//!
//! The routines are the ROM's, read out of it and written again here
//! [read out: the Plus ROM, $40FE92 to $410C6C]: a block is found from the
//! zone's rover (`allocPtr`) on, the first that fits, free blocks met
//! along the way joined; where none fits, room is made -- the zone
//! compacted (or only measured, unless its flags say to move blocks), the
//! application's zone grown toward `ApplLimit` a kilobyte at a time,
//! purgeable blocks purged, the grow-zone procedure asked. A nonrelocatable
//! block is made room for as low as the heap allows, relocatable blocks
//! moved out of its way.
//!
//! The System heap MacLoom does not keep as a zone: what the boot leaves
//! there it puts at the Mac's addresses, and what a program puts there it
//! gives out from a stretch of its own, never reused (`system_allocate`).

use macloom_machine::lowmem;

use crate::mac::{Arg, Mac, Stop};

/// `memROZErr`: the zone is read-only.
const MEM_ROZ: i16 = -99;
/// `memFullErr`.
const MEM_FULL: i16 = -108;
/// `nilHandleErr`.
const NIL_HANDLE: i16 = -109;
/// `memWZErr`: a block that is free.
const MEM_WZ: i16 = -111;
/// `memPurErr`: a locked block purged.
const MEM_PUR: i16 = -112;
/// `memBCErr`: a block's master pointer not its own.
const MEM_BC: i16 = -115;
/// `memLockedErr`.
const MEM_LOCKED: i16 = -117;

/// How many master pointers a block of the System heap's holds.
const MASTERS: u32 = 64;
/// A master pointer's flags, its high byte in 24-bit mode.
pub const LOCKED: u8 = 0x80;
pub const PURGEABLE: u8 = 0x40;
pub const RESOURCE: u8 = 0x20;

/// The 24 bits of an address.
const MASK: u32 = 0x00FF_FFFF;
/// A block's least physical size.
const MIN_BLOCK: u32 = 12;
/// "As many bytes as there could be": a request that makes the heap
/// compact and purge all of itself.
const ALL: u32 = 0x0080_0000;

/// A zone header's fields.
const BK_LIM: u32 = 0;
const PURGE_PTR: u32 = 4;
const H_FST_FREE: u32 = 8;
const ZCB_FREE: u32 = 12;
const GZ_PROC: u32 = 16;
const MORE_MAST: u32 = 20;
/// The flags' byte: bit 0 read-only, 4 compaction moves blocks, 5 every
/// search from the zone's start, 6 every purge the whole zone, 7 relocatable
/// blocks made at the top of a free one.
const FLAGS: u32 = 22;
const PURGE_PROC: u32 = 40;
const ALLOC_PTR: u32 = 48;
/// A zone header's size: its first block follows.
const ZONE_HEADER: u32 = 52;

/// Low memory the Memory Manager keeps or reads.
const HI_HEAP_MARK: u32 = 0xBAE;
const MIN_STACK: u32 = 0x31E;
const DEF_FLAGS: u32 = 0x326;
const GZ_ROOT_HND: u32 = 0x328;
const GZ_ROOT_PTR: u32 = 0x32C;
const GZ_MOVE_HND: u32 = 0x330;

/// The System heap's room MacLoom gives out, kept as a zone of its own
/// (`init_system_heap`): past the File Manager's structures
/// (`managers::disk`), short of the System file's map
/// (`managers::resmap`), whose places are the Mac's. Where in the System
/// heap the Mac's own blocks are MacLoom does not keep [inferred]: only
/// that they are not in the application's zone. What goes in the System
/// heap -- a trap's `,SYS`, `SysZone` current, a resource's `resSysHeap`
/// goes here.
const SYS_HEAP: u32 = 0x8000;
const SYS_HEAP_END: u32 = 0x0001_FF00;
/// `SysZone`.
const SYS_ZONE: u32 = 0x1400;

/// What MacLoom keeps of the heap outside guest memory: nothing now --
/// every zone is in guest memory, as the Mac's.
#[derive(Clone, Debug, Default)]
pub struct Heap {}

impl Heap {
    pub fn new() -> Self {
        Self {}
    }
}

/// A block's physical size for a logical one: its header's eight bytes
/// more, even, 12 at the least ($4108CC).
fn physical(logical: u32) -> u32 {
    let p = logical.wrapping_add(9) & !1;
    if p < MIN_BLOCK { MIN_BLOCK } else { p }
}

/// A size no heap could hold: `memFullErr` before any address is worked
/// out from it [measured: `hugealloc`, Animation Toolkit's -11424].
fn too_big(logical: u32) -> bool {
    (logical.wrapping_add(3) & !3) >= ALL
}

// Blocks, by their header's address.
impl Mac {
    fn size_of(&self, b: u32) -> u32 {
        self.long(b) & MASK
    }

    fn is_free(&self, b: u32) -> bool {
        self.byte(b) == 0
    }

    fn is_relocatable(&self, b: u32) -> bool {
        self.byte(b) & 0x80 != 0
    }

    /// A relocatable block's master pointer.
    fn master_of(&self, z: u32, b: u32) -> u32 {
        self.long(b + 4).wrapping_add(z) & MASK
    }

    /// A relocatable block that may move: its master pointer unlocked.
    fn movable(&self, z: u32, b: u32) -> bool {
        self.is_relocatable(b) && self.byte(self.master_of(z, b)) & LOCKED == 0
    }

    /// Free, or relocatable and unlocked: a block compaction may pass.
    fn free_or_movable(&self, z: u32, b: u32) -> bool {
        self.is_free(b) || self.movable(z, b)
    }

    /// A free block of `size` bytes at `b` ($41051C).
    fn set_free(&mut self, b: u32, size: u32) {
        self.set_long(b, size & MASK);
    }

    /// A block's logical size: its physical less its header and the
    /// correction ($4108E0).
    fn logical_of(&self, b: u32) -> u32 {
        self.size_of(b)
            .wrapping_sub(8)
            .wrapping_sub(u32::from(self.byte(b) & 15))
    }

    /// A block's correction set for a logical size ($410748).
    fn set_correction(&mut self, b: u32, logical: u32) {
        let correction = (self.size_of(b).wrapping_sub(8).wrapping_sub(logical) & 15) as u8;
        let tag = self.byte(b) & 0xC0;
        self.set_byte(b, tag | correction);
    }

    fn zcb_add(&mut self, z: u32, n: i64) {
        let free = i64::from(self.long(z + ZCB_FREE)) + n;
        self.set_long(z + ZCB_FREE, free as u32);
    }

    fn bk_lim(&self, z: u32) -> u32 {
        self.long(z + BK_LIM) & MASK
    }

    fn zone_flags(&self, z: u32) -> u8 {
        self.byte(z + FLAGS)
    }

    /// A master pointer let go: first on the zone's free list ($410AD4).
    fn push_master(&mut self, z: u32, m: u32) {
        let next = self.long(z + H_FST_FREE);
        self.set_long(m, next);
        self.set_long(z + H_FST_FREE, m);
    }

    /// The current zone (`TheZone`): the System's, MacLoom's own stretch
    /// of it.
    fn the_zone(&self) -> u32 {
        match self.long(lowmem::THE_ZONE) & MASK {
            SYS_ZONE => SYS_HEAP,
            z => z,
        }
    }

    /// The application's zone (`ApplZone`).
    fn appl_zone(&self) -> u32 {
        self.long(lowmem::APPL_ZONE) & MASK
    }

    /// Whether a zone is one MacLoom keeps as the Mac does -- the
    /// application's, or a program's own (`InitZone`): its first block's
    /// zone pointer its own ($410496).
    fn real_zone(&self, z: u32) -> bool {
        z != 0 && z != SYS_ZONE && self.long(z + ZONE_HEADER + 4) & MASK == z
    }
}

/// Why a run stops where the Mac's allocator would walk a heap for ever.
const ZERO_FREE_BLOCK: &str =
    "the heap has a free block of no size, which the Memory Manager walks for ever";

// The ROM's routines.
impl Mac {
    /// The first free block from the rover on that holds `phys` bytes,
    /// free blocks met joined as it goes; the rover left there ($4106A2).
    fn find_free(&mut self, z: u32, phys: u32) -> Option<u32> {
        if self.zone_flags(z) & 0x20 != 0 {
            self.set_long(z + ALLOC_PTR, 0);
        }
        loop {
            let rover = self.long(z + ALLOC_PTR) & MASK;
            let lim = self.bk_lim(z);
            let mut a = if rover == 0 { z + ZONE_HEADER } else { rover };
            while a < lim {
                if !self.is_free(a) {
                    a += self.size_of(a).max(1);
                    continue;
                }
                let mut size = self.size_of(a);
                if size == 0 {
                    // A free block of no size -- its header written over
                    // with nought -- is joined to itself for ever: the
                    // ROM's walk ($4106D2) never ends, and the Mac hangs
                    // [read out; observed: Virtus VR's heap, nought at a
                    // block's header as it draws its first picture].
                    self.pending.get_or_insert(Stop::Hang(ZERO_FREE_BLOCK));
                    return None;
                }
                loop {
                    let next = a + size;
                    if next >= lim || !self.is_free(next) {
                        break;
                    }
                    size += self.size_of(next);
                    self.set_free(a, size);
                }
                if size >= phys {
                    self.set_long(z + ALLOC_PTR, a);
                    return Some(a);
                }
                a += size.max(1);
            }
            if rover == 0 {
                self.set_long(z + ALLOC_PTR, 0);
                return None;
            }
            self.set_long(z + ALLOC_PTR, 0);
        }
    }

    /// The zone compacted toward a free block of `need` bytes -- its
    /// relocatable, unlocked blocks moved down over the free ones, where
    /// the zone's flags say to move them, or where a stretch would hold
    /// `need` once they were -- else only measured: the free block found,
    /// and the largest there is or would be ($4107B2).
    fn compact(&mut self, z: u32, need: u32) -> (Option<u32>, u32) {
        let lim = self.bk_lim(z);
        let mut largest = 0;
        // The first free block.
        let mut a0 = z + ZONE_HEADER;
        while a0 < lim && !self.is_free(a0) {
            a0 += self.size_of(a0).max(1);
        }
        let mut scan_only = self.zone_flags(z) & 0x10 == 0;
        let mut start = a0;
        let mut to = a0;
        let mut free = 0u32;
        let finish = |mac: &mut Mac, to: u32, free: u32, scan_only: bool, largest: &mut u32| {
            if free != 0 {
                if !scan_only {
                    mac.set_free(to, free);
                }
                *largest = (*largest).max(free);
            }
        };
        loop {
            if a0 >= lim {
                finish(self, to, free, scan_only, &mut largest);
                self.set_long(z + ALLOC_PTR, 0);
                return (None, largest);
            }
            let size = self.size_of(a0).max(1);
            if self.is_free(a0) {
                free += size;
                if free >= need {
                    if scan_only {
                        // Room there would be: made, the stretch compacted.
                        scan_only = false;
                        a0 = start;
                        to = start;
                        free = 0;
                        continue;
                    }
                    finish(self, to, free, scan_only, &mut largest);
                    self.set_long(z + ALLOC_PTR, to);
                    return (Some(to), largest);
                }
                a0 += size;
            } else if self.movable(z, a0) {
                if !scan_only && to != a0 {
                    let m = self.master_of(z, a0);
                    let flags = self.byte(m);
                    let bytes = self.bytes(a0, size as usize);
                    self.set_bytes(to, &bytes);
                    self.set_long(m, to + 8);
                    self.set_byte(m, flags);
                }
                if !scan_only {
                    to += size;
                }
                a0 += size;
            } else {
                finish(self, to, free, scan_only, &mut largest);
                // Past the block in the way, to the next free one.
                a0 += size;
                while a0 < lim && !self.is_free(a0) {
                    a0 += self.size_of(a0).max(1);
                }
                scan_only = self.zone_flags(z) & 0x10 == 0;
                start = a0;
                to = a0;
                free = 0;
            }
        }
    }

    /// The highest the application's zone may reach: `ApplLimit`, or below
    /// the stack, `MinStack` short of it ($410850).
    fn zone_ceiling(&self) -> u32 {
        let below_stack = (self.cpu.registers.sp() & MASK).wrapping_sub(self.long(MIN_STACK));
        below_stack.min(self.long(lowmem::APPL_LIMIT))
    }

    /// The zone's end moved to `end`, the room between a free block, a
    /// trailer there ($410862).
    fn set_bk_lim(&mut self, z: u32, end: u32) {
        let old = self.bk_lim(z);
        self.set_long(end, MIN_BLOCK);
        self.set_free(old, end - old);
        self.zcb_add(z, i64::from(end - old));
        self.set_long(z + BK_LIM, end);
    }

    /// The application's zone grown toward its ceiling by `need` bytes, a
    /// kilobyte at a time ($410884).
    fn grow_zone(&mut self, need: u32) {
        let z = self.appl_zone();
        let grow = need.wrapping_add(1024) & !1023;
        let ceiling = self.zone_ceiling();
        let end = self.long(lowmem::HEAP_END) & MASK;
        if ceiling <= end {
            return;
        }
        let Some(wanted) = end.checked_add(grow) else {
            return;
        };
        let new = if wanted <= ceiling {
            wanted
        } else if ceiling - end >= MIN_BLOCK {
            ceiling
        } else {
            return;
        };
        self.set_long(lowmem::HEAP_END, new);
        self.set_bk_lim(z, new);
    }

    /// A relocatable block purged: the zone's purge procedure told, the
    /// master pointer made nil, the block free ($41055A).
    fn purge_block(&mut self, z: u32, b: u32) {
        let size = self.size_of(b);
        let m = self.master_of(z, b);
        let proc_ = self.long(z + PURGE_PROC);
        if proc_ != 0
            && let Err(stop) = self.call_guest(proc_, &[Arg::Long(m)], 0)
        {
            self.pending.get_or_insert(stop);
        }
        self.set_long(m, 0);
        self.set_free(b, size);
        self.zcb_add(z, i64::from(size));
    }

    /// Purgeable blocks purged toward a free stretch of `need` bytes --
    /// from `purgePtr` on, then from the zone's start, then all of them --
    /// and the zone compacted ($410570).
    fn purge_heap(&mut self, z: u32, need: u32) -> (Option<u32>, u32) {
        let lim = self.bk_lim(z);
        let first = z + ZONE_HEADER;
        let (mut from, to) = 'search: {
            if self.zone_flags(z) & 0x40 != 0 {
                break 'search (first, lim);
            }
            loop {
                let purge_ptr = self.long(z + PURGE_PTR) & MASK;
                let mut run = first;
                let mut a = first;
                let mut free = 0u32;
                while a < lim {
                    let b = a;
                    let size = self.size_of(b).max(1);
                    a += size;
                    if self.is_free(b) {
                        free += size;
                        if free >= need {
                            break 'search (run, a);
                        }
                    } else if !self.movable(z, b) {
                        free = 0;
                        run = a;
                    } else if self.byte(self.master_of(z, b)) & PURGEABLE != 0 {
                        if b < purge_ptr {
                            run = a;
                        } else {
                            free += size;
                            if free >= need {
                                break 'search (run, a);
                            }
                        }
                    }
                }
                if purge_ptr == first {
                    break 'search (first, lim);
                }
                self.set_long(z + PURGE_PTR, first);
            }
        };
        while from < to {
            let size = self.size_of(from).max(1);
            if self.movable(z, from) && self.byte(self.master_of(z, from)) & PURGEABLE != 0 {
                self.purge_block(z, from);
                if size >= need {
                    break;
                }
            }
            from += size;
            self.set_long(z + PURGE_PTR, from);
        }
        self.compact(z, need)
    }

    /// The zone's grow-zone procedure asked for `need` bytes: what it says
    /// it freed ($410642, $410C6C).
    fn ask_grow_zone(&mut self, z: u32, need: u32) -> u32 {
        let proc_ = self.long(z + GZ_PROC);
        if proc_ == 0 {
            return 0;
        }
        let (root, moving) = (self.long(GZ_ROOT_HND), self.long(GZ_MOVE_HND));
        if moving != 0 && moving != root {
            return 0;
        }
        let saved = self.long(lowmem::THE_ZONE);
        self.set_long(lowmem::THE_ZONE, z);
        let freed = match self.call_guest(proc_, &[Arg::Long(need)], 4) {
            Ok(n) => n,
            Err(stop) => {
                self.pending.get_or_insert(stop);
                0
            }
        };
        self.set_long(lowmem::THE_ZONE, saved);
        freed
    }

    /// Room made for a block of `phys` bytes: compacted, the application's
    /// zone grown, purged, the grow-zone procedure asked while it frees
    /// anything -- the last two only where `grow` says ($410662). The free
    /// block, and the largest there is.
    fn make_space(&mut self, z: u32, phys: u32, grow: bool) -> (Option<u32>, u32) {
        let (found, largest) = self.compact(z, phys);
        if largest >= phys {
            return (found, largest);
        }
        if z == self.appl_zone() && grow {
            self.grow_zone(phys);
            let (found, largest) = self.compact(z, phys);
            if largest >= phys {
                return (found, largest);
            }
        }
        let (mut found, mut largest) = self.purge_heap(z, phys);
        if largest >= phys || !grow {
            return (found.filter(|_| largest >= phys), largest);
        }
        loop {
            let freed = self.ask_grow_zone(z, phys);
            (found, largest) = self.compact(z, phys);
            if largest >= phys {
                return (found, largest);
            }
            if freed == 0 {
                return (None, largest);
            }
        }
    }

    /// A block of `logical` bytes given out: relocatable for `master`,
    /// else nonrelocatable; its data's address ($4106FE).
    fn bk_alloc(&mut self, z: u32, logical: u32, master: Option<u32>) -> Option<u32> {
        let phys = physical(logical);
        let b = match self.find_free(z, phys) {
            Some(b) => b,
            None => self.make_space(z, phys, true).0?,
        };
        let have = self.size_of(b);
        let mut block = b;
        let mut taken = phys;
        let rest = have - phys;
        if rest >= MIN_BLOCK {
            if master.is_some() && self.zone_flags(z) & 0x80 != 0 {
                block = b + rest;
                self.set_free(b, rest);
            } else {
                self.set_free(b + phys, rest);
            }
        } else {
            taken = have;
        }
        self.zcb_add(z, -i64::from(taken));
        let (tag, second) = match master {
            Some(m) => (2u32, m.wrapping_sub(z)),
            None => (1, z),
        };
        self.set_long(block, (tag << 30) | taken);
        self.set_long(block + 4, second);
        self.set_correction(block, logical);
        let data = block + 8;
        if let Some(m) = master {
            self.set_long(m, data);
        }
        Some(data)
    }

    /// Room made low in the zone for a nonrelocatable block of `logical`
    /// bytes: the first stretch of free and movable blocks that would hold
    /// it, its blocks moved elsewhere or purged; the application's zone
    /// grown once where none would. The stretch, now one free block
    /// ($410ADE).
    fn low_space(&mut self, z: u32, logical: u32) -> Option<u32> {
        let phys = physical(logical);
        let mut grown = z != self.appl_zone();
        loop {
            let lim = self.bk_lim(z);
            let mut a = z + ZONE_HEADER;
            let mut run = a;
            let mut free = 0u32;
            while a < lim {
                let size = self.size_of(a).max(1);
                if self.free_or_movable(z, a) {
                    free += size;
                    a += size;
                    if free >= phys {
                        if self.clear_stretch(z, run, phys) {
                            return Some(run);
                        }
                        // Past the block it could not clear.
                        let mut b = z + ZONE_HEADER;
                        loop {
                            b += self.size_of(b).max(1);
                            if b > a || b >= lim {
                                break;
                            }
                        }
                        a = b;
                        run = a;
                        free = 0;
                    }
                } else {
                    a += size;
                    run = a;
                    free = 0;
                }
            }
            if grown {
                return None;
            }
            grown = true;
            self.grow_zone(phys);
        }
    }

    /// The blocks from `run` on moved out of the way, or purged, until
    /// `need` bytes are free there in one block ($410B56).
    fn clear_stretch(&mut self, z: u32, run: u32, need: u32) -> bool {
        let lim = self.bk_lim(z);
        let mut a = run;
        let mut cleared = 0u32;
        while cleared < need && a < lim {
            if !self.is_free(a) {
                if !self.is_relocatable(a) {
                    break;
                }
                let m = self.master_of(z, a);
                let flags = self.byte(m);
                if flags & LOCKED != 0 {
                    break;
                }
                if self.move_away(z, run, cleared, m) != 0 {
                    if flags & PURGEABLE == 0 {
                        break;
                    }
                    let b = (self.long(m) & MASK) - 8;
                    self.purge_block(z, b);
                }
            }
            let size = self.size_of(a).max(1);
            if self.long(z + ALLOC_PTR) & MASK == a {
                self.set_long(z + ALLOC_PTR, 0);
            }
            cleared += size;
            a += size;
        }
        if cleared != 0 {
            self.set_free(run, cleared);
        }
        self.set_long(z + ALLOC_PTR, 0);
        cleared >= need
    }

    /// A block in a stretch being cleared moved elsewhere, the stretch so
    /// far held as a nonrelocatable block while it is ($410BB6).
    fn move_away(&mut self, z: u32, run: u32, so_far: u32, m: u32) -> i16 {
        if so_far != 0 {
            self.set_long(run, 0x4000_0000 | so_far);
            self.set_long(run + 4, z);
            self.zcb_add(z, -i64::from(so_far));
        }
        let logical = self.logical_of((self.long(m) & MASK) - 8);
        let err = self.relocate(z, m, logical);
        if so_far != 0 {
            self.set_free(run, so_far);
            self.zcb_add(z, i64::from(so_far));
        }
        err
    }

    /// A relocatable block moved to a new one of `logical` bytes, its data
    /// copied, its master pointer and flags kept ($410BE8).
    fn relocate(&mut self, z: u32, m: u32, logical: u32) -> i16 {
        self.set_long(GZ_MOVE_HND, m);
        let flags = self.byte(m);
        let Some(new) = self.bk_alloc(z, logical, None) else {
            self.set_byte(m, flags);
            self.set_long(GZ_MOVE_HND, 0);
            return MEM_FULL;
        };
        let old = self.long(m) & MASK;
        let freed = if old == 0 {
            new
        } else {
            let count = self.logical_of(old - 8);
            let bytes = self.bytes(old, count as usize);
            self.set_bytes(new, &bytes);
            // The tags change places, each keeping its correction.
            let (ob, nb) = (old - 8, new - 8);
            let (ot, nt) = (self.byte(ob), self.byte(nb));
            self.set_byte(nb, (ot & 0xF0) | (nt & 0x0F));
            self.set_byte(ob, (nt & 0xF0) | (ot & 0x0F));
            self.set_long(nb + 4, self.long(ob + 4));
            self.set_long(m, new);
            self.set_byte(m, flags);
            self.set_long(ob + 4, z);
            old
        };
        self.free_block(z, freed);
        self.set_long(GZ_MOVE_HND, 0);
        0
    }

    /// A block let go: free, its master pointer (a relocatable block's)
    /// first on the free list ($410C40). Free blocks are joined only as a
    /// search meets them.
    fn free_block(&mut self, z: u32, data: u32) {
        let b = data - 8;
        if self.long(b) & !MASK == 0 {
            return;
        }
        if self.is_relocatable(b) {
            let m = self.master_of(z, b);
            self.push_master(z, m);
        }
        let size = self.size_of(b);
        self.set_free(b, size);
        self.zcb_add(z, i64::from(size));
    }

    /// A block of master pointers more, `moreMast` of them (32 where that
    /// says none), made low and pushed on the free list in turn, the last
    /// first given ($410AA4).
    fn more_masters_in(&mut self, z: u32) -> Option<u32> {
        let mut count = i32::from(self.word(z + MORE_MAST) as i16);
        if count <= 0 {
            count = 32;
        }
        let bytes = count as u32 * 4;
        self.low_space(z, bytes);
        let block = self.bk_alloc(z, bytes, None)?;
        for i in 0..count as u32 {
            self.push_master(z, block + 4 * i);
        }
        Some(block + 4 * (count as u32 - 1))
    }

    /// A free master pointer, taken off the list; more made where there
    /// are none ($410A88).
    fn new_master_in(&mut self, z: u32) -> Option<u32> {
        let mut m = self.long(z + H_FST_FREE) & MASK;
        if m == 0 {
            self.more_masters_in(z)?;
            m = self.long(z + H_FST_FREE) & MASK;
        }
        self.set_long(z + H_FST_FREE, self.long(m));
        Some(m)
    }

    /// A block's size changed where it is if it can be: shrunk, the rest
    /// let go; grown, into the free blocks after it, the blocks there
    /// moved away, the free stretch before it taken when that is large;
    /// else, a relocatable one, moved whole ($410902).
    #[allow(clippy::too_many_lines)]
    fn resize(&mut self, z: u32, data: u32, master: Option<u32>, logical: u32) -> i16 {
        let saved_flags = master.map(|m| self.byte(m));
        let restore = |mac: &mut Mac| {
            if let (Some(m), Some(f)) = (master, saved_flags) {
                mac.set_byte(m, f);
            }
        };
        let want = physical(logical);
        let mut b = data - 8;
        if self.logical_of(b) == logical {
            restore(self);
            return 0;
        }
        let have = self.size_of(b);
        let mut size = have;
        if want > have {
            let mut extra = want - have;
            self.set_long(GZ_ROOT_HND, master.unwrap_or(0));
            self.set_long(GZ_ROOT_PTR, data);
            let lim = self.bk_lim(z);
            let mut after = b + have;
            let mut free_after = 0u32;
            while after < lim && self.is_free(after) {
                free_after += self.size_of(after);
                after += self.size_of(after).max(1);
            }
            let short = extra.wrapping_sub(free_after);
            let locked = saved_flags.is_some_and(|f| f & LOCKED != 0);
            let mut relocate_now = false;
            if extra > free_after && master.is_some() && !locked {
                // The free stretch just before the block.
                let mut a = z + ZONE_HEADER;
                let mut before = 0u32;
                let mut before_at = a;
                while a < b {
                    if !self.is_free(a) {
                        a += self.size_of(a).max(1);
                        before = 0;
                        continue;
                    }
                    before_at = a;
                    before = 0;
                    loop {
                        if self.long(z + ALLOC_PTR) & MASK == a {
                            self.set_long(z + ALLOC_PTR, before_at);
                        }
                        before += self.size_of(a);
                        a += self.size_of(a).max(1);
                        if !self.is_free(a) || a >= lim {
                            break;
                        }
                    }
                    self.set_free(before_at, before);
                }
                if before > short >> 2 {
                    // Slid down into it.
                    let mut take = short.max(MIN_BLOCK);
                    let mut at = before_at;
                    if before >= take + 24 {
                        self.set_free(at, before - take);
                        at += before - take;
                    } else {
                        take = before;
                    }
                    let m = master.unwrap_or(0);
                    self.set_long(m, at + 8);
                    if let Some(f) = saved_flags {
                        self.set_byte(m, f);
                    }
                    if self.long(z + ALLOC_PTR) & MASK == b {
                        self.set_long(z + ALLOC_PTR, at);
                    }
                    let bytes = self.bytes(b, have as usize);
                    self.set_bytes(at, &bytes);
                    b = at;
                    self.set_free(b + have, take);
                    self.set_long(GZ_ROOT_PTR, b + 8);
                } else {
                    let next = b + have;
                    if want < self.size_of(next) && !self.is_free(next) {
                        relocate_now = true;
                    }
                }
            }
            let cleared = !relocate_now && {
                extra = want - have;
                if let Some(m) = master {
                    let f = self.byte(m);
                    self.set_byte(m, f | LOCKED);
                }
                let ok = self.clear_stretch(z, b + have, extra);
                if let Some(m) = master {
                    let f = self.byte(m);
                    self.set_byte(m, f & !LOCKED);
                }
                ok
            };
            self.set_long(GZ_ROOT_HND, 0);
            self.set_long(GZ_ROOT_PTR, 0);
            if !cleared {
                let movable = master.is_some() && !locked;
                let err = if movable {
                    let m = master.unwrap_or(0);
                    let f = self.byte(m);
                    self.set_byte(m, f & !PURGEABLE);
                    let err = self.relocate(z, m, logical);
                    restore(self);
                    err
                } else {
                    restore(self);
                    MEM_FULL
                };
                if err == 0 {
                    let nb = (self.long(master.unwrap_or(0)) & MASK) - 8;
                    self.set_correction(nb, logical);
                }
                return err;
            }
            let gained = self.size_of(b + have);
            size = have + gained;
            let tag = self.byte(b);
            self.set_long(b, size);
            self.set_byte(b, tag);
            self.zcb_add(z, -i64::from(gained));
        }
        // Shrunk (or grown past what it needs): the rest let go, if a
        // block's worth.
        let rest = size - want;
        if rest >= MIN_BLOCK {
            if self.zone_flags(z) & 1 != 0 {
                restore(self);
                return MEM_ROZ;
            }
            let tag = self.byte(b);
            self.set_long(b, want);
            self.set_byte(b, tag);
            self.set_free(b + want, rest);
            self.zcb_add(z, i64::from(rest));
        }
        self.set_correction(b, logical);
        restore(self);
        0
    }

    /// A relocatable block moved as high in the zone as it can go, short
    /// of the first block above it that cannot move ($41028C). Where the
    /// last free block below that holds it, there; else the zone
    /// compacted first, the block out of it, and then there [inferred:
    /// the ROM's way through the stack, a piece at a time, patched by the
    /// System]. `sp` is the stack of `MoveHHi`'s caller, where the ROM
    /// leaves its traces (`move_high_stack`).
    fn move_high(&mut self, z: u32, m: u32, sp: u32) -> i16 {
        let data = self.long(m) & MASK;
        if data == 0 {
            return NIL_HANDLE;
        }
        if self.byte(m) & LOCKED != 0 {
            return MEM_LOCKED;
        }
        let lim = self.bk_lim(z);
        let b = data - 8;
        let phys = self.size_of(b);
        let next = b + phys;
        if next >= lim || !self.free_or_movable(z, next) {
            return 0;
        }
        let top = |mac: &Mac, from: u32| {
            let mut a = from;
            let mut last = from;
            while a < lim {
                if !mac.free_or_movable(z, a) && a > data {
                    break;
                }
                last = a;
                a += mac.size_of(a).max(1);
            }
            last
        };
        let fits = |mac: &Mac, at: u32| {
            mac.is_free(at) && {
                let room = mac.size_of(at) - 8;
                let have = phys - 8;
                room >= have && (room - have == 0 || room - have >= MIN_BLOCK)
            }
        };
        let mut last = top(self, b);
        let header = self.long(b);
        let flags = self.byte(m);
        let bytes = self.bytes(data, (phys - 8) as usize);
        let direct = fits(self, last);
        self.move_high_stack(sp, header, data, flags, &bytes, direct);
        if direct {
            self.free_block_keep_master(z, b);
        } else {
            // Out of the zone, the zone compacted, back at its top.
            self.free_block_keep_master(z, b);
            let saved = self.zone_flags(z);
            self.set_byte(z + FLAGS, saved | 0x10);
            self.compact(z, ALL);
            self.set_byte(z + FLAGS, saved);
            last = top(self, z + ZONE_HEADER);
            if !fits(self, last) {
                // Back where it can go.
                let at = self.bk_alloc(z, phys - 8, Some(m)).unwrap_or(0);
                if at != 0 {
                    self.set_bytes(at, &bytes);
                    self.set_long(at - 8, header);
                    self.set_byte(m, flags);
                }
                return 0;
            }
        }
        let room = self.size_of(last);
        let to = last + room - phys;
        self.zcb_add(z, -i64::from(phys));
        if to > last {
            self.set_free(last, to - last);
        }
        self.set_long(to, header);
        self.set_long(to + 4, m.wrapping_sub(z));
        self.set_bytes(to + 8, &bytes);
        self.set_long(m, to + 8);
        self.set_byte(m, flags);
        if self.long(z + ALLOC_PTR) & MASK == last && to == last {
            self.set_long(z + ALLOC_PTR, 0);
        }
        0
    }

    /// What `MoveHHi` leaves in the stack below its caller's `sp`
    /// [read out: the Plus ROM, $4102CE-$410434; System 6.0.8's patch,
    /// which calls it at $410290; measured: the writes there on the Mac,
    /// `AppDisk`'s `LoadSeg`]. Its working stack is 80 bytes down: the
    /// exception's frame and the OS dispatcher's saves (32), the patch's
    /// (8), the Memory Manager's registers (40). Below that a buffer of
    /// the room to `HiHeapMark` ($BAE), at most the block's size and 1024,
    /// less 896 -- under 1024 none, and the ROM moves nothing (MacLoom
    /// still does) -- and under the buffer 18
    /// bytes of its own: the block's header, the piece's size, the
    /// buffer's, the block's address and its master's flags. Where the
    /// block cannot go straight to the top it goes by the buffer, a piece
    /// at a time from its end: its first piece last, over the start of
    /// the one before. A program's uninitialized local may lie there
    /// (`AppDisk`'s test of the system version is skipped on a bit of its
    /// own code).
    fn move_high_stack(
        &mut self,
        sp: u32,
        header: u32,
        data: u32,
        flags: u8,
        bytes: &[u8],
        direct: bool,
    ) {
        const DEPTH: u32 = 80;
        let below = sp.wrapping_sub(DEPTH) & MASK;
        let mark = self.long(0xBAE) & MASK;
        let size = bytes.len() as u32;
        let room = below.saturating_sub(mark).min(size + 1024);
        if room < 1024 {
            return;
        }
        let buffer_size = room - 896;
        let buffer = below - buffer_size;
        let work = buffer - 18;
        self.set_long(work, header);
        self.set_long(work + 8, buffer_size);
        self.set_long(work + 12, data);
        self.set_byte(work + 16, flags);
        if direct {
            return;
        }
        let mut left = size;
        while left > 0 {
            let piece = buffer_size.min(left);
            left -= piece;
            self.set_bytes(buffer, &bytes[left as usize..(left + piece) as usize]);
            self.set_long(work + 4, piece);
        }
    }

    /// A relocatable block let go, its master pointer kept.
    fn free_block_keep_master(&mut self, z: u32, b: u32) {
        let size = self.size_of(b);
        self.set_free(b, size);
        self.zcb_add(z, i64::from(size));
    }
}

// What the other managers ask of the heap.
impl Mac {
    fn set_mem_err(&mut self, err: i16) {
        self.set_word(lowmem::MEM_ERR, err as u16);
        self.cpu.registers.d[0] = i32::from(err) as u32;
    }

    /// The application's zone made, as `InitApplZone` makes it: from
    /// `start` to the 6K after it (or the ceiling), 64 master pointers to a
    /// block; `HeapEnd` its end, `ApplLimit` and `HiHeapMark` `limit`
    /// ($40FE92).
    pub(crate) fn init_appl_zone(&mut self, start: u32, limit: u32) {
        self.set_long(lowmem::APPL_LIMIT, limit);
        self.set_long(HI_HEAP_MARK, limit);
        self.set_long(lowmem::APPL_ZONE, start);
        let end = (start + 6144).min(self.zone_ceiling());
        self.init_zone_at(start, end, 64, 0);
        let lim = self.bk_lim(start);
        self.set_long(lowmem::HEAP_END, lim);
    }

    /// A zone made from `start` to `limit` and made current ($40FF38).
    fn init_zone_at(&mut self, start: u32, limit: u32, masters: u16, grow: u32) -> bool {
        self.set_long(lowmem::THE_ZONE, start);
        if limit >= self.long(HI_HEAP_MARK) && limit <= (self.cpu.registers.sp() & MASK) {
            self.set_long(HI_HEAP_MARK, limit);
        }
        let end = limit - MIN_BLOCK;
        self.set_long(end, MIN_BLOCK);
        self.set_bytes(start, &[0; ZONE_HEADER as usize]);
        let first = start + ZONE_HEADER;
        self.set_long(start + BK_LIM, end);
        self.set_long(start + PURGE_PTR, first);
        self.set_long(start + ZCB_FREE, end - first);
        self.set_long(start + GZ_PROC, grow);
        self.set_word(start + MORE_MAST, masters);
        self.set_word(start + FLAGS, self.word(DEF_FLAGS));
        self.set_free(first, end - first);
        self.more_masters_in(start).is_some()
    }

    /// The zone a block is in -- named in its header, a nonrelocatable
    /// one's; a relocatable one's, the zone its master pointer is in and
    /// names it from.
    fn zone_of_block(&self, data: u32) -> Option<u32> {
        let b = data.checked_sub(8)?;
        if data < 8 || self.is_free(b) {
            return None;
        }
        if !self.is_relocatable(b) {
            return Some(self.long(b + 4) & MASK);
        }
        [self.the_zone(), self.appl_zone(), SYS_HEAP, SYS_ZONE]
            .into_iter()
            .find(|&z| self.long(self.master_of(z, b)) & MASK == data)
    }

    /// The zone a handle's block is in: the master pointer less the
    /// relative handle its block's header holds -- any zone, a program's
    /// own among them ($410470) [observed: Apple Personal Diagnostics'
    /// TextEdit records, in a zone of its own].
    fn zone_of_handle(&self, h: u32) -> Option<u32> {
        let data = self.deref(h);
        let b = data.checked_sub(8)?;
        if self.is_free(b) {
            return None;
        }
        if !self.is_relocatable(b) {
            return Some(self.long(b + 4) & MASK);
        }
        Some(h.wrapping_sub(self.long(b + 4)) & MASK)
    }

    /// A nonrelocatable block of `size` bytes in the current zone, as
    /// `NewPtr` gives one; `None` where the heap is full.
    pub fn allocate(&mut self, size: u32, clear: bool) -> Option<u32> {
        if too_big(size) {
            return None;
        }
        let z = self.the_zone();
        if !self.real_zone(z) {
            return self.system_allocate(size);
        }
        self.low_space(z, size);
        let p = self.bk_alloc(z, size, None)?;
        if clear {
            self.set_bytes(p, &vec![0; size as usize]);
        }
        Some(p)
    }

    /// A new master pointer in the current zone, nil, as `NewEmptyHandle`
    /// gives one.
    pub(crate) fn new_master(&mut self) -> Option<u32> {
        let z = self.the_zone();
        if !self.real_zone(z) {
            return self.system_master();
        }
        let m = self.new_master_in(z)?;
        self.set_long(m, 0);
        Some(m)
    }

    /// A new handle to a block of `size` bytes in the current zone.
    pub fn new_handle_of(&mut self, size: u32, clear: bool) -> Option<u32> {
        if too_big(size) {
            return None;
        }
        let z = self.the_zone();
        if !self.real_zone(z) {
            return self.system_new_handle(size);
        }
        let m = self.new_master_in(z)?;
        let Some(p) = self.bk_alloc(z, size, Some(m)) else {
            self.push_master(z, m);
            return None;
        };
        if clear {
            self.set_bytes(p, &vec![0; size as usize]);
        }
        Some(m)
    }

    /// An empty handle given a block of `size` bytes, as the Resource
    /// Manager fills one it loads: in the System heap for `system`, else in
    /// the current zone. Its data's address.
    pub(crate) fn fill_handle(&mut self, h: u32, size: u32, system: bool) -> Option<u32> {
        if too_big(size) {
            return None;
        }
        let z = self.the_zone();
        let z = if system || !self.real_zone(z) {
            SYS_HEAP
        } else {
            z
        };
        self.bk_alloc(z, size, Some(h))
    }

    /// A handle's block moved as high in its zone as it goes, as `MoveHHi`
    /// moves it, called with the stack at `sp`.
    pub(crate) fn move_handle_high(&mut self, h: u32, sp: u32) {
        if let Some(z) = handle_zone_of(self, h) {
            self.move_high(z, h, sp);
        }
    }

    /// A handle let go, its block and master pointer, as `DisposHandle`
    /// lets one go.
    pub(crate) fn dispose_handle_of(&mut self, h: u32) {
        let h = h & MASK;
        if h == 0 {
            return;
        }
        let data = self.deref(h);
        match handle_zone_of(self, h) {
            Some(z) if data == 0 => self.push_master(z, h),
            Some(z) => self.free_block(z, data),
            None => self.set_long(h, 0),
        }
    }

    /// A block let go, as `DisposPtr` lets one go -- a relocatable one's
    /// master pointer with it.
    pub(crate) fn dispose_block(&mut self, data: u32) {
        let data = data & MASK;
        if let Some(z) = self.zone_of_block(data)
            && self.real_zone(z)
        {
            self.free_block(z, data);
        }
    }

    /// A block's bytes cleared, all its physical size holds.
    fn clear_block(&mut self, data: u32) {
        let n = self.size_of(data - 8).saturating_sub(8);
        self.set_bytes(data, &vec![0; n as usize]);
    }

    /// A handle's block, its flags masked off as 24-bit addressing masks them.
    pub fn deref(&self, handle: u32) -> u32 {
        self.long(handle) & MASK
    }

    /// A handle's block's logical size; `None` for an empty handle.
    pub fn handle_size(&self, handle: u32) -> Option<u32> {
        let block = self.deref(handle);
        if block < 8 {
            return None;
        }
        // A ROM resource's: its header's size (`rom_resource`).
        if (crate::bus::ROM_BASE..crate::bus::ROM_BASE + 0x2_0000).contains(&block) {
            return Some(self.long(block - 8));
        }
        (!self.is_free(block - 8)).then(|| self.logical_of(block - 8))
    }

    /// A handle's block made `size` bytes, as `SetHandleSize` makes it: the
    /// error, or nought.
    pub fn resize_handle(&mut self, h: u32, size: u32) -> i16 {
        let data = self.deref(h);
        if data == 0 {
            return NIL_HANDLE;
        }
        match self.zone_of_handle(h) {
            Some(z) if self.real_zone(z) => self.resize(z, data, Some(h), size),
            _ => self.system_resize(h, size),
        }
    }

    /// A handle the boot made in the System heap, below the application's
    /// zone, at the master pointer and block it has on the Mac: a block of
    /// `size` bytes, its header as the heap's own. It takes nothing from
    /// the application's zone.
    pub(crate) fn system_handle(&mut self, master: u32, block: u32, size: u32) -> u32 {
        let phys = physical(size);
        self.set_long(block - 8, 0x8000_0000 | phys);
        self.set_correction(block - 8, size);
        self.set_long(block - 4, master.wrapping_sub(SYS_ZONE));
        self.set_bytes(block, &vec![0; (phys - 8) as usize]);
        self.set_long(master, block);
        master
    }

    /// MacLoom's stretch of the System heap made a zone.
    pub(crate) fn init_system_heap(&mut self) {
        let saved = self.long(lowmem::THE_ZONE);
        self.init_zone_at(SYS_HEAP, SYS_HEAP_END, MASTERS as u16, 0);
        self.set_long(lowmem::THE_ZONE, saved);
    }

    /// A nonrelocatable block of `size` bytes in the System heap, cleared;
    /// `None` where it is full.
    pub(crate) fn system_allocate(&mut self, size: u32) -> Option<u32> {
        if too_big(size) {
            return None;
        }
        self.low_space(SYS_HEAP, size);
        let p = self.bk_alloc(SYS_HEAP, size, None)?;
        self.set_bytes(p, &vec![0; size as usize]);
        Some(p)
    }

    /// A block for MacLoom's own use during a call, cleared: in its stretch
    /// of the System heap, made without moving any block -- the ROM's
    /// routines work on the stack, and a program's blocks stay where they
    /// are. Let go with `dispose_block`.
    pub(crate) fn scratch_allocate(&mut self, size: u32) -> Option<u32> {
        if too_big(size) {
            return None;
        }
        let phys = physical(size);
        let b = self.find_free(SYS_HEAP, phys)?;
        let p = self.bk_alloc(SYS_HEAP, size, None)?;
        debug_assert_eq!(p, b + 8);
        self.set_bytes(p, &vec![0; size as usize]);
        Some(p)
    }

    /// A new handle in the System heap to a block of `size` bytes, cleared.
    pub(crate) fn system_new_handle(&mut self, size: u32) -> Option<u32> {
        if too_big(size) {
            return None;
        }
        let m = self.new_master_in(SYS_HEAP)?;
        let Some(p) = self.bk_alloc(SYS_HEAP, size, Some(m)) else {
            self.push_master(SYS_HEAP, m);
            return None;
        };
        self.set_bytes(p, &vec![0; size as usize]);
        Some(m)
    }

    /// A new master pointer in the System heap, nil.
    pub(crate) fn system_master(&mut self) -> Option<u32> {
        let m = self.new_master_in(SYS_HEAP)?;
        self.set_long(m, 0);
        Some(m)
    }

    /// A handle the boot made made `size` bytes: in place where it
    /// shrinks, else a new block in the System heap, the old left.
    fn system_resize(&mut self, h: u32, size: u32) -> i16 {
        let from = self.deref(h);
        // A handle to no heap's block -- a program's own, made on the
        // stack, a region's say -- left as it is: there is no header to
        // change [observed: Virtus VR's regions, on its stack].
        if !(SYS_ZONE + ZONE_HEADER + 8..self.appl_zone()).contains(&from) {
            return NIL_HANDLE;
        }
        let old = self.logical_of(from - 8);
        let (b, want, have) = (from - 8, physical(size), self.size_of(from - 8));
        if want <= have {
            // The rest let go where it is a block's worth: the correction
            // holds no more than 15.
            if have - want >= MIN_BLOCK {
                let tag = self.byte(b);
                self.set_long(b, want);
                self.set_byte(b, tag);
                self.set_free(b + want, have - want);
            }
            self.set_correction(b, size);
            return 0;
        }
        let bytes = self.bytes(from, old as usize);
        let flags = self.byte(h);
        let Some(to) = self.bk_alloc(SYS_HEAP, size, Some(h)) else {
            self.set_long(h, from);
            self.set_byte(h, flags);
            return MEM_FULL;
        };
        self.set_bytes(to, &bytes);
        self.set_byte(h, flags);
        0
    }

    /// The zone a trap works in: the current one, or the System's for a
    /// trap word's `,SYS` (flag bit 1).
    fn trap_zone(&self, flags: u8) -> Option<u32> {
        let z = if flags & 2 != 0 {
            SYS_HEAP
        } else {
            self.the_zone()
        };
        self.real_zone(z).then_some(z)
    }
}

/// `NewPtr` (`$A11E`): D0 the size; A0 answered. `,CLEAR` is the word's
/// bit 9, flag bit 0; `,SYS` bit 10, flag bit 1.
pub fn new_ptr(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let size = mac.cpu.registers.d[0];
    // Any size is tried, as the ROM tries it: one no zone could hold
    // still grows the application's zone and purges it first [read out:
    // `BkAlloc`, $4106FE; observed: Jam Session's `NewHandle($7FFFFFFF)`
    // before its `FreeMem`].
    let p = if let Some(z) = mac.trap_zone(flags) {
        mac.low_space(z, size);
        mac.bk_alloc(z, size, None)
    } else {
        mac.system_allocate(size)
    };
    if let Some(p) = p {
        if flags & 1 != 0 {
            mac.clear_block(p);
        }
        mac.cpu.registers.a[0] = p;
        mac.set_mem_err(0);
    } else {
        mac.cpu.registers.a[0] = 0;
        mac.set_mem_err(MEM_FULL);
    }
    Ok(())
}

/// `NewHandle` (`$A122`): the master pointer first, then the block; where
/// the block cannot be had, the master pointer given back ($41014E).
pub fn new_handle(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let size = mac.cpu.registers.d[0];
    let h = if let Some(z) = mac.trap_zone(flags) {
        mac.new_master_in(z).and_then(|m| {
            if mac.bk_alloc(z, size, Some(m)).is_some() {
                Some(m)
            } else {
                mac.push_master(z, m);
                None
            }
        })
    } else {
        mac.system_new_handle(size)
    };
    if let Some(h) = h {
        if flags & 1 != 0 {
            let p = mac.deref(h);
            mac.clear_block(p);
        }
        mac.cpu.registers.a[0] = h;
        mac.set_mem_err(0);
    } else {
        mac.cpu.registers.a[0] = 0;
        mac.set_mem_err(MEM_FULL);
    }
    Ok(())
}

/// `NewEmptyHandle` (`$A166`): a handle with no block, its master pointer
/// nil, in A0 ($41013A).
pub fn new_empty_handle(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let m = match mac.trap_zone(flags) {
        Some(z) => mac.new_master_in(z),
        None => mac.system_master(),
    };
    if let Some(h) = m {
        mac.set_long(h, 0);
        mac.cpu.registers.a[0] = h;
        mac.set_mem_err(0);
    } else {
        mac.cpu.registers.a[0] = 0;
        mac.set_mem_err(MEM_FULL);
    }
    Ok(())
}

/// The zone a handle's block is in, for the traps that take a handle: the
/// handle's own, or `None` for MacLoom's System heap.
fn handle_zone_of(mac: &Mac, h: u32) -> Option<u32> {
    let data = mac.deref(h);
    let z = if data == 0 {
        // An empty handle: the zone its master pointer lies in.
        let (a, t) = (mac.appl_zone(), mac.the_zone());
        if h >= t && h < mac.bk_lim(t) {
            t
        } else if h >= a && h < mac.bk_lim(a) {
            a
        } else {
            SYS_HEAP
        }
    } else {
        mac.zone_of_handle(h)?
    };
    mac.real_zone(z).then_some(z)
}

/// A handle's block emptied, as `EmptyHandle` empties it: locked,
/// `memPurErr`; else purged ($410522).
fn empty(mac: &mut Mac, z: Option<u32>, h: u32) -> i16 {
    if mac.byte(h) & LOCKED != 0 {
        return MEM_PUR;
    }
    match z {
        Some(z) if mac.zone_flags(z) & 1 == 0 => {
            let b = mac.deref(h) - 8;
            mac.purge_block(z, b);
        }
        _ => mac.set_long(h, 0),
    }
    0
}

/// `ReallocHandle` (`$A027`): A0's handle given a new block of D0 bytes, its
/// old one (if any) purged ($4101EC; the System's patch works in the zone
/// the handle is in).
pub fn realloc_handle(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let (h, size) = (mac.cpu.registers.a[0] & MASK, mac.cpu.registers.d[0]);
    let z = handle_zone_of(mac, h);
    if mac.deref(h) != 0 {
        let err = empty(mac, z, h);
        if err != 0 {
            mac.set_mem_err(err);
            return Ok(());
        }
    }
    let got = if let Some(z) = z {
        mac.set_long(GZ_ROOT_HND, h);
        mac.set_long(GZ_ROOT_PTR, 0);
        let got = mac.bk_alloc(z, size, Some(h)).is_some();
        mac.set_long(GZ_ROOT_HND, 0);
        got
    } else {
        mac.bk_alloc(SYS_HEAP, size, Some(h)).is_some()
    };
    mac.set_mem_err(if got { 0 } else { MEM_FULL });
    Ok(())
}

/// `EmptyHandle` (`$A02B`): A0's handle's block purged, its master pointer
/// left nil ($4101DC).
pub fn empty_handle(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let h = mac.cpu.registers.a[0] & MASK;
    let err = if mac.deref(h) == 0 {
        0
    } else {
        let z = handle_zone_of(mac, h);
        empty(mac, z, h)
    };
    mac.set_mem_err(err);
    Ok(())
}

/// `DisposPtr` (`$A01F`).
pub fn dispose_ptr(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let p = mac.cpu.registers.a[0] & MASK;
    let err = match mac.zone_of_block(p) {
        Some(z) if mac.real_zone(z) && mac.zone_flags(z) & 1 != 0 => MEM_ROZ,
        Some(z) if mac.real_zone(z) => {
            mac.free_block(z, p);
            0
        }
        Some(_) => 0,
        None => MEM_WZ,
    };
    mac.set_mem_err(err);
    Ok(())
}

/// `DisposHandle` (`$A023`): the block and its master pointer let go; an
/// empty handle's master pointer alone ($410170).
pub fn dispose_handle(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let h = mac.cpu.registers.a[0] & MASK;
    if h == 0 {
        mac.set_mem_err(NIL_HANDLE);
        return Ok(());
    }
    let z = handle_zone_of(mac, h);
    let data = mac.deref(h);
    match z {
        Some(z) if mac.zone_flags(z) & 1 != 0 => {
            mac.set_mem_err(MEM_ROZ);
            return Ok(());
        }
        Some(z) if data == 0 => mac.push_master(z, h),
        Some(z) => mac.free_block(z, data),
        None => mac.set_long(h, 0),
    }
    mac.set_mem_err(0);
    Ok(())
}

/// `GetHandleSize` (`$A025`): D0 the size, or an error.
pub fn get_handle_size(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let h = mac.cpu.registers.a[0];
    match mac.handle_size(h) {
        Some(size) => {
            mac.set_mem_err(0);
            mac.cpu.registers.d[0] = size;
        }
        None => mac.set_mem_err(NIL_HANDLE),
    }
    Ok(())
}

/// `GetPtrSize` (`$A021`): A0 the pointer; D0 its block's logical size; a
/// free block's, `memWZErr` ($410108).
pub fn get_ptr_size(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let p = mac.cpu.registers.a[0] & MASK;
    if p < 8 || mac.is_free(p - 8) {
        mac.set_mem_err(MEM_WZ);
    } else {
        let size = mac.logical_of(p - 8);
        mac.set_mem_err(0);
        mac.cpu.registers.d[0] = size;
    }
    Ok(())
}

/// `SetPtrSize` (`$A020`): A0 a nonrelocatable block, D0 its new size --
/// grown where it is, or `memFullErr` ($410112).
pub fn set_ptr_size(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let p = mac.cpu.registers.a[0] & MASK;
    let size = mac.cpu.registers.d[0];
    let err = match mac.zone_of_block(p) {
        None => MEM_WZ,
        Some(z) if mac.real_zone(z) => mac.resize(z, p, None, size),
        Some(_) => {
            if physical(size) <= mac.size_of(p - 8) {
                mac.set_correction(p - 8, size);
                0
            } else {
                MEM_FULL
            }
        }
    };
    mac.set_mem_err(err);
    Ok(())
}

/// `RecoverHandle` (`$A128`): A0 a block's address; the master pointer its
/// header names in the current zone answered in A0, D0 left as it was;
/// `memBCErr` where that does not point back ($4101B6).
#[allow(clippy::unnecessary_wraps)]
pub fn recover_handle(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let block = mac.cpu.registers.a[0] & MASK;
    let relative = mac.long(block.wrapping_sub(4));
    let zones = if flags & 2 != 0 {
        [SYS_HEAP, SYS_ZONE]
    } else {
        [mac.the_zone(), SYS_ZONE]
    };
    let master_in = |z: u32| relative.wrapping_add(z) & MASK;
    let master = zones
        .into_iter()
        .map(master_in)
        .find(|&m| mac.deref(m) == block)
        .unwrap_or_else(|| master_in(zones[0]));
    let err = if mac.deref(master) == block {
        0
    } else {
        MEM_BC
    };
    mac.cpu.registers.a[0] = master;
    mac.set_word(lowmem::MEM_ERR, err as u16);
    Ok(())
}

/// `SetHandleSize` (`$A024`).
pub fn set_handle_size(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let (h, size) = (mac.cpu.registers.a[0] & MASK, mac.cpu.registers.d[0]);
    let err = mac.resize_handle(h, size);
    mac.set_mem_err(err);
    Ok(())
}

fn set_master_flags(mac: &mut Mac, set: u8, clear: u8) {
    let h = mac.cpu.registers.a[0] & MASK;
    if h == 0 {
        mac.set_mem_err(NIL_HANDLE);
        return;
    }
    let flags = (mac.byte(h) | set) & !clear;
    mac.set_byte(h, flags);
    mac.set_mem_err(0);
}

/// `HLock` (`$A029`).
pub fn h_lock(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    set_master_flags(mac, LOCKED, 0);
    Ok(())
}

/// `HUnlock` (`$A02A`).
pub fn h_unlock(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    set_master_flags(mac, 0, LOCKED);
    Ok(())
}

/// `BlockMove` (`$A02E`): D0 bytes from A0 to A1, as `memmove` copies them.
pub fn block_move(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let r = &mac.cpu.registers;
    let (from, to, count) = (r.a[0], r.a[1], r.d[0]);
    let bytes = mac.bytes(from, count as usize);
    mac.set_bytes(to, &bytes);
    mac.cpu.registers.d[0] = 0;
    Ok(())
}

/// `StripAddress` (`$A055`): D0 an address, answered with its flag byte
/// cleared, as in 24-bit mode the Memory Manager clears it [documented].
pub fn strip_address(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    mac.cpu.registers.d[0] &= MASK;
    Ok(())
}

/// `HPurge` (`$A049`).
pub fn h_purge(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    set_master_flags(mac, PURGEABLE, 0);
    Ok(())
}

/// `HNoPurge` (`$A04A`).
pub fn h_no_purge(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    set_master_flags(mac, 0, PURGEABLE);
    Ok(())
}

/// `HGetState` (`$A069`): D0 the master pointer's flag byte.
pub fn h_get_state(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let h = mac.cpu.registers.a[0];
    let state = mac.byte(h);
    mac.set_mem_err(0);
    mac.cpu.registers.d[0] = u32::from(state);
    Ok(())
}

/// `HSetState` (`$A06A`): D0's low byte the master pointer's flags.
pub fn h_set_state(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let h = mac.cpu.registers.a[0];
    let state = mac.cpu.registers.d[0] as u8;
    mac.set_byte(h, state);
    mac.set_mem_err(0);
    Ok(())
}

/// `MoveHHi` (`$A064`): A0's block moved as high as it can go (`move_high`).
pub fn move_h_hi(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let h = mac.cpu.registers.a[0] & MASK;
    let err = match handle_zone_of(mac, h) {
        Some(z) => {
            let sp = mac.cpu.registers.sp();
            mac.move_high(z, h, sp)
        }
        None if mac.deref(h) == 0 => NIL_HANDLE,
        None => 0,
    };
    mac.set_mem_err(err);
    Ok(())
}

/// `MaxApplZone` (`$A063`): the application's zone grown to `ApplLimit`,
/// the room one free block ($4100AE).
pub fn max_appl_zone(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let limit = mac.long(lowmem::APPL_LIMIT) & MASK;
    let end = mac.long(lowmem::HEAP_END) & MASK;
    if limit >= end && limit - end >= MIN_BLOCK {
        let z = mac.appl_zone();
        mac.set_long(lowmem::HEAP_END, limit);
        mac.set_bk_lim(z, limit);
    }
    mac.set_mem_err(0);
    Ok(())
}

/// `MoreMasters` (`$A036`): a block of master pointers more, in the current
/// zone [measured: `moremasters`] ($410274).
pub fn more_masters(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let z = mac.the_zone();
    let made = if mac.real_zone(z) {
        mac.more_masters_in(z).is_some()
    } else {
        true
    };
    mac.set_mem_err(if made { 0 } else { MEM_FULL });
    Ok(())
}

/// `FreeMem` (`$A01C`): the zone's free bytes, `zcbFree` ($410014).
pub fn free_mem(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let free = match mac.trap_zone(flags) {
        Some(z) => mac.long(z + ZCB_FREE),
        None => 0,
    };
    mac.cpu.registers.d[0] = free;
    mac.set_word(lowmem::MEM_ERR, 0);
    Ok(())
}

/// `MaxMem` (`$A01D`): the zone purged and compacted (as `MakeSpace` does,
/// without growing it), its largest free block in D0; in A0 how far the
/// application's zone could still grow ($41003C).
pub fn max_mem(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let (largest, grow) = match mac.trap_zone(flags) {
        Some(z) => {
            let (_, largest) = mac.make_space(z, ALL, false);
            let grow = if z == mac.appl_zone() {
                mac.zone_ceiling()
                    .wrapping_sub(mac.long(lowmem::HEAP_END) & MASK)
            } else {
                0
            };
            (largest.saturating_sub(8), grow)
        }
        None => (0, 0),
    };
    mac.set_mem_err(0);
    mac.cpu.registers.d[0] = largest;
    mac.cpu.registers.a[0] = grow;
    Ok(())
}

/// `MaxBlock` (`$A061`): the largest block the zone could give were it
/// compacted, in D0 -- measured, not moved, unless a stretch would hold
/// everything ($40FFB0).
pub fn max_block(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let largest = match mac.trap_zone(flags) {
        Some(z) => {
            let saved = mac.zone_flags(z);
            mac.set_byte(z + FLAGS, saved & !0x10);
            let (_, largest) = mac.compact(z, ALL);
            mac.set_byte(z + FLAGS, saved);
            largest.saturating_sub(8)
        }
        None => 0,
    };
    mac.set_mem_err(0);
    mac.cpu.registers.d[0] = largest;
    Ok(())
}

/// `SetGrowZone` (`$A04B`): A0 the zone's grow-zone procedure ($410070).
pub fn set_grow_zone(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let zone = mac.the_zone();
    mac.set_long(zone + GZ_PROC, mac.cpu.registers.a[0]);
    mac.set_mem_err(0);
    Ok(())
}

/// `HandleZone` (`$A126`): the zone A0's handle is in, in A0.
pub fn handle_zone(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let h = mac.cpu.registers.a[0] & MASK;
    let data = mac.deref(h);
    let z = if data == 0 {
        handle_zone_of(mac, h).unwrap_or(SYS_ZONE)
    } else {
        mac.zone_of_handle(h).unwrap_or_else(|| mac.appl_zone())
    };
    // MacLoom's stretch of the System heap is the System's zone.
    mac.cpu.registers.a[0] = if z == SYS_HEAP { SYS_ZONE } else { z };
    mac.set_mem_err(0);
    Ok(())
}

/// `SetZone` (`$A01B`): A0 made the current zone (`TheZone`).
pub fn set_zone(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    mac.set_long(lowmem::THE_ZONE, mac.cpu.registers.a[0]);
    mac.set_mem_err(0);
    Ok(())
}

/// `StackSpace` (`$A065`): the room left the stack, in D0 -- from the stack
/// pointer down to the application zone's end ($41009E).
pub fn stack_space(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let sp = mac.cpu.registers.sp() & MASK;
    let end = mac.bk_lim(mac.appl_zone());
    mac.cpu.registers.d[0] = sp.wrapping_sub(end);
    mac.set_word(lowmem::MEM_ERR, 0);
    Ok(())
}

/// `PurgeMem` (`$A04D`): purgeable blocks purged toward a free block of D0
/// bytes; `memFullErr` where none comes of it ($40FFEE).
pub fn purge_mem(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let need = physical(mac.cpu.registers.d[0]);
    let err = match mac.trap_zone(flags) {
        Some(z) => {
            if mac.purge_heap(z, need).0.is_some() {
                0
            } else {
                MEM_FULL
            }
        }
        None => 0,
    };
    mac.set_mem_err(err);
    Ok(())
}

/// What `PurgeSpace` answers for a zone: the bytes free were every
/// purgeable block purged, and the largest stretch they would make.
fn purge_space_of(mac: &Mac, z: u32) -> (u32, u32) {
    let lim = mac.bk_lim(z);
    let (mut total, mut largest, mut run) = (0u32, 0u32, 0u32);
    let mut a = z + ZONE_HEADER;
    while a < lim {
        let size = mac.size_of(a).max(1);
        if mac.is_free(a) {
            run += size;
        } else if mac.movable(z, a) {
            if mac.byte(mac.master_of(z, a)) & PURGEABLE != 0 {
                run += size;
            }
        } else {
            total += run;
            largest = largest.max(run);
            run = 0;
        }
        a += size;
    }
    total += run;
    largest = largest.max(run);
    (total, largest)
}

/// `PurgeSpace` (`$A062`): in D0 the bytes free were every purgeable block
/// purged, in A0 the largest stretch they would make, physical sizes both
/// ($410602).
pub fn purge_space(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let (total, largest) = if let Some(z) = mac.trap_zone(flags) {
        purge_space_of(mac, z)
    } else {
        let free = 0;
        (free, free)
    };
    mac.set_mem_err(0);
    mac.cpu.registers.d[0] = total;
    mac.cpu.registers.a[0] = largest;
    Ok(())
}

/// `CompactMem` (`$A04C`): the zone compacted toward a free block of D0
/// bytes, its blocks moved; the largest free block, in D0 ($40FFBE).
pub fn compact_mem(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let need = physical(mac.cpu.registers.d[0]);
    let (found, largest) = match mac.trap_zone(flags) {
        Some(z) => {
            let saved = mac.zone_flags(z);
            mac.set_byte(z + FLAGS, saved | 0x10);
            let r = mac.compact(z, need);
            mac.set_byte(z + FLAGS, saved);
            r
        }
        None => (None, 8),
    };
    mac.set_mem_err(0);
    mac.cpu.registers.d[0] = largest.saturating_sub(8);
    mac.cpu.registers.a[0] = found.map_or(0, |b| b + 8);
    Ok(())
}

/// `GetZone` (`$A01A`): the current heap zone (`TheZone`), in A0.
pub fn get_zone(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    mac.cpu.registers.a[0] = mac.long(lowmem::THE_ZONE);
    mac.set_mem_err(0);
    Ok(())
}

/// `ReserveMem` (`$A040`): room for D0's bytes made low in the zone, and
/// for a block of master pointers too where none are free ($41001E).
pub fn reserve_mem(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let size = mac.cpu.registers.d[0];
    let err = match mac.trap_zone(flags) {
        Some(z) => mac.reserve_low(z, size),
        None => 0,
    };
    mac.set_mem_err(err);
    Ok(())
}

impl Mac {
    /// `ReserveMem`'s work in zone `z`: room for `size` bytes made low,
    /// and for a block of master pointers too where none are free; 0 or
    /// `memFullErr`.
    pub(crate) fn reserve_low(&mut self, z: u32, mut size: u32) -> i16 {
        if self.long(z + H_FST_FREE) == 0 {
            let masters = i32::from(self.word(z + MORE_MAST) as i16);
            size = size.wrapping_add((masters * 4 + 8) as u32);
        }
        if self.low_space(z, size).is_some() {
            0
        } else {
            MEM_FULL
        }
    }

    /// Before a locked resource is read in, room made for it low in its
    /// zone -- the System's where it is the System heap's, else
    /// `TheZone` -- as the Resource Manager calls `ReserveMem` [read out:
    /// the Plus ROM, $414136-$414176; observed: `AutoCat`, its locked `CODE` 1
    /// read in below its resource map, the map moved up].
    pub(crate) fn reserve_for_resource(&mut self, size: u32, attributes: u8) {
        if attributes & 0x10 == 0 {
            return;
        }
        let z = if attributes & 0x40 != 0 {
            SYS_HEAP
        } else {
            self.the_zone()
        };
        if self.real_zone(z) {
            let err = self.reserve_low(z, size);
            self.set_mem_err(err);
        }
    }
}

/// `SetApplLimit` (`$A02D`): `ApplLimit` and `HiHeapMark` moved to A0;
/// `memFullErr` where the zone already reaches past it ($41007A).
pub fn set_appl_limit(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let limit = mac.cpu.registers.a[0] & MASK;
    mac.set_long(lowmem::APPL_LIMIT, limit);
    mac.set_long(HI_HEAP_MARK, limit);
    let end = mac.bk_lim(mac.appl_zone());
    mac.set_mem_err(if end > limit { MEM_FULL } else { 0 });
    Ok(())
}

/// `InitZone` (`$A019`): A0 a block -- `startPtr`, `limitPtr`,
/// `cMoreMasters`, `pGrowZone` -- made a heap zone and the current one:
/// its 52-byte header, `bkLim` twelve bytes short of the limit (the
/// zone's trailer), then a block of `cMoreMasters` master pointers, the
/// last the first free (`hFstFree`); `zcbFree` what is left; `purgePtr`
/// its first block [measured: `initzone`] ($40FF38). The System's patch
/// puts a routine of its own in `sparePtr`; MacLoom has none, and leaves
/// it nought.
pub fn init_zone(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let (start, limit) = (mac.long(pb) & MASK, mac.long(pb + 4) & MASK);
    let masters = mac.word(pb + 8);
    let grow = mac.long(pb + 10);
    let made = mac.init_zone_at(start, limit, masters, grow);
    mac.set_mem_err(if made { 0 } else { MEM_FULL });
    Ok(())
}
