//! The Memory Manager, as little of it as a probe needs to start: pointers
//! and handles given out of the application heap, in guest memory, with
//! master pointers a program can dereference and lock.
//!
//! Not yet the real heap's layout -- its zone header, block headers and free
//! list, compaction and purging -- which programs walk and which a probe of
//! its own will measure. Blocks are given out in turn and never reused; a
//! handle grown is moved. Each block has an eight-byte header before it, as
//! the 24-bit Memory Manager's blocks have, holding its size.

use std::collections::BTreeMap;

use macloom_machine::lowmem;

use crate::mac::{Mac, Stop};

/// `memFullErr`.
const MEM_FULL: i16 = -108;
/// `nilHandleErr`.
const NIL_HANDLE: i16 = -109;
/// How many master pointers a master pointer block holds.
const MASTERS: u32 = 64;
/// A master pointer's flags, its high byte in 24-bit mode.
pub const LOCKED: u8 = 0x80;
pub const PURGEABLE: u8 = 0x40;
pub const RESOURCE: u8 = 0x20;

#[derive(Clone, Debug, Default)]
pub struct Heap {
    /// Where the heap begins.
    pub start: u32,
    /// The next byte to give out, and the first not to.
    pub next: u32,
    pub limit: u32,
    /// Every block given out and not disposed of: its size.
    pub blocks: BTreeMap<u32, u32>,
    /// The next free master pointer, and how many are left in its block.
    /// The application heap's free master pointers, the next last: each
    /// block's given out from its top down, the newest block's first, and
    /// one let go given out again next (`more_masters_block`).
    free_masters: Vec<u32>,
    /// The System heap's next free byte, and its free master pointers'
    /// (`system_allocate`).
    system_next: u32,
    system_masters: u32,
    system_masters_left: u32,
    /// Zones a program made of its own blocks (`InitZone`).
    pub zones: Vec<Zone>,
}

/// A heap zone a program made in a block of its own (`InitZone`): blocks
/// and master pointers given out within it while it is the current zone.
#[derive(Clone, Debug, Default)]
pub struct Zone {
    /// Its header's address, the zone's own.
    pub start: u32,
    /// Its free master pointers, the next last.
    free_masters: Vec<u32>,
}

/// A zone header's fields.
const BK_LIM: u32 = 0;
const PURGE_PTR: u32 = 4;
const H_FST_FREE: u32 = 8;
const ZCB_FREE: u32 = 12;
const GZ_PROC: u32 = 16;
const MORE_MAST: u32 = 20;
const ALLOC_PTR: u32 = 48;
/// A zone header's size: its first block follows.
const ZONE_HEADER: u32 = 52;

/// The System heap's room MacLoom gives out (`system_allocate`): past the
/// File Manager's structures (`managers::disk`), short of the System
/// file's map (`managers::resmap`), whose places are the Mac's. Where in
/// the System heap the Mac's own blocks are MacLoom does not keep
/// [inferred]: only that they are not in the application's zone.
const SYSTEM_HEAP_FREE: u32 = 0x8000;
const SYSTEM_HEAP_END: u32 = 0x0001_FF00;

impl Heap {
    pub fn new(start: u32, limit: u32) -> Self {
        Self {
            start,
            next: start,
            limit,
            system_next: SYSTEM_HEAP_FREE,
            ..Self::default()
        }
    }
}

impl Mac {
    fn set_mem_err(&mut self, err: i16) {
        self.set_word(lowmem::MEM_ERR, err as u16);
        self.cpu.registers.d[0] = i32::from(err) as u32;
    }

    /// The application zone's end moved to `end`: `HeapEnd` and the zone's
    /// `bkLim`, which a program may read to size its heap.
    pub(crate) fn set_zone_end(&mut self, end: u32) {
        let zone = self.long(lowmem::APPL_ZONE);
        self.set_long(lowmem::HEAP_END, end);
        self.set_long(zone, end);
        self.set_long(zone + 12, end.saturating_sub(self.heap.next));
    }

    /// A block of `size` bytes, or `None` where the heap is full.
    ///
    /// Given out from the heap's end while there is room there; then from
    /// the first gap disposed blocks left that holds it, as a Mac's heap
    /// reuses its free blocks (a program that makes and disposes regions
    /// all its life runs on).
    pub fn allocate(&mut self, size: u32, clear: bool) -> Option<u32> {
        // Rounded as the Mac's arithmetic does it, wrapping: $FFFFFFFF is
        // a block of nothing, and given; a size no heap could hold is
        // `memFullErr` before any address is worked out from it
        // [measured: `hugealloc`, Animation Toolkit's -11424].
        let rounded = size.wrapping_add(3) & !3;
        if rounded >= 0x0080_0000 {
            return None;
        }
        if let Some(z) = self.current_zone() {
            return self.zone_allocate(z, rounded, size);
        }
        let mut header = self.heap.next;
        let mut block = header + 8;
        if block + rounded > self.heap.limit {
            header = self.gap(rounded + 8)?;
            block = header + 8;
        } else {
            self.heap.next = block + rounded;
            // The zone grows as blocks reach its end.
            if self.heap.next > self.long(lowmem::HEAP_END) {
                self.set_zone_end(self.heap.next);
            }
        }
        self.set_long(header, size);
        self.set_long(header + 4, 0);
        // Every block is cleared: it is fresh, never reused, so `,CLEAR` and
        // its absence give the same. (Programs that read a new block before
        // writing it see nought here, and the heap's leftovers on a Mac.)
        let _ = clear;
        self.set_bytes(block, &vec![0; rounded as usize]);
        self.heap.blocks.insert(block, size);
        Some(block)
    }

    /// The first gap between blocks given out, below the heap's end, that
    /// holds `need` bytes: its start.
    fn gap(&self, need: u32) -> Option<u32> {
        let mut from = self.heap.start;
        for (&block, &size) in &self.heap.blocks {
            let header = block - 8;
            if header >= from && header - from >= need {
                return Some(from);
            }
            from = from.max(block + ((size + 3) & !3));
        }
        (self.heap.next >= from && self.heap.next - from >= need).then_some(from)
    }

    /// The program's own zone that is current, if one is: its index.
    fn current_zone(&self) -> Option<usize> {
        let the = self.long(lowmem::THE_ZONE);
        self.heap.zones.iter().position(|z| z.start == the)
    }

    /// The program's own zone a block lies in, if one: its header.
    fn zone_of(&self, block: u32) -> Option<u32> {
        self.heap
            .zones
            .iter()
            .map(|z| z.start)
            .find(|&z| block > z && block < self.long(z + BK_LIM))
    }

    /// A block given out within a program's zone: the first gap between
    /// its blocks that holds it, after its header; its free bytes
    /// (`zcbFree`) less the block and its eight-byte header [measured:
    /// `initzone` `alloc`].
    fn zone_allocate(&mut self, z: usize, rounded: u32, size: u32) -> Option<u32> {
        let start = self.heap.zones[z].start;
        let end = self.long(start + BK_LIM);
        let need = rounded + 8;
        let mut from = start + ZONE_HEADER;
        let mut found = None;
        for (&block, &bsize) in self.heap.blocks.range(start + ZONE_HEADER..end) {
            let header = block - 8;
            if header >= from && header - from >= need {
                found = Some(from);
                break;
            }
            from = from.max(block + ((bsize + 3) & !3));
        }
        let header = match found {
            Some(h) => h,
            None if end >= from && end - from >= need => from,
            None => return None,
        };
        let block = header + 8;
        self.set_long(header, size);
        self.set_long(header + 4, 0);
        self.set_bytes(block, &vec![0; rounded as usize]);
        self.heap.blocks.insert(block, size);
        let free = self.long(start + ZCB_FREE);
        self.set_long(start + ZCB_FREE, free.saturating_sub(need));
        Some(block)
    }

    /// A block let go: given back to its zone's free bytes, if a program's
    /// zone holds it.
    fn release(&mut self, block: u32) {
        let Some(size) = self.heap.blocks.remove(&block) else {
            return;
        };
        if let Some(z) = self.zone_of(block) {
            let free = self.long(z + ZCB_FREE);
            self.set_long(z + ZCB_FREE, free + ((size + 3) & !3) + 8);
        }
    }

    /// A program's zone's master pointer block: `count` more, given out
    /// last first, the zone's `hFstFree` the next.
    fn zone_more_masters(&mut self, z: usize, count: u32) -> Option<()> {
        let block = self.zone_allocate(z, 4 * count, 4 * count)?;
        for i in 0..count {
            self.heap.zones[z].free_masters.push(block + 4 * i);
        }
        let start = self.heap.zones[z].start;
        let next = self.heap.zones[z].free_masters.last().copied().unwrap_or(0);
        self.set_long(start + H_FST_FREE, next);
        Some(())
    }

    /// A new master pointer, nil.
    pub(crate) fn new_master(&mut self) -> Option<u32> {
        if let Some(z) = self.current_zone() {
            if self.heap.zones[z].free_masters.is_empty() {
                let start = self.heap.zones[z].start;
                let count = u32::from(self.word(start + MORE_MAST)).max(1);
                self.zone_more_masters(z, count)?;
            }
            let master = self.heap.zones[z].free_masters.pop()?;
            let start = self.heap.zones[z].start;
            let next = self.heap.zones[z].free_masters.last().copied().unwrap_or(0);
            self.set_long(start + H_FST_FREE, next);
            self.set_long(master, 0);
            return Some(master);
        }
        if self.heap.free_masters.is_empty() {
            self.more_masters_block()?;
        }
        let master = self.heap.free_masters.pop()?;
        self.set_long(master, 0);
        Some(master)
    }

    /// A block of master pointers more in the application heap, given out
    /// before any left: from its top down [measured: `moremasters` --
    /// each new handle's 4 below the last; after `MoreMasters` the next
    /// above them all; 64 to a block, 264 bytes of the heap's].
    fn more_masters_block(&mut self) -> Option<()> {
        let block = self.allocate(4 * MASTERS, true)?;
        // Above the ones left, which come after.
        self.heap
            .free_masters
            .extend((0..MASTERS).map(|i| block + 4 * i));
        Some(())
    }

    /// A master pointer of the application heap let go: the next given
    /// [measured: `moremasters` `reuse`].
    pub(crate) fn free_master(&mut self, master: u32) {
        if master >= self.heap.start && master < self.heap.limit && self.zone_of(master).is_none() {
            self.set_long(master, 0);
            self.heap.free_masters.push(master);
        }
    }

    /// A new handle to a block of `size` bytes.
    pub fn new_handle_of(&mut self, size: u32, clear: bool) -> Option<u32> {
        if self.current_zone().is_some() {
            let master = self.new_master()?;
            let block = self.allocate(size, clear)?;
            self.set_long(master, block);
            self.set_long(block - 4, master);
            return Some(master);
        }
        if self.heap.free_masters.is_empty() {
            self.more_masters_block()?;
        }
        let block = self.allocate(size, clear)?;
        let master = self.new_master()?;
        self.set_long(master, block);
        // The header's second long names the block's master pointer, as a
        // Mac's relative handle does (MacLoom's absolute): `RecoverHandle`.
        self.set_long(block - 4, master);
        Some(master)
    }

    /// A handle the boot made in the System heap, below the application's
    /// zone, at the master pointer and block it has on the Mac: a block of
    /// `size` bytes, its header naming the master pointer, as the heap's
    /// own. It takes nothing from the application's zone.
    pub(crate) fn system_handle(&mut self, master: u32, block: u32, size: u32) -> u32 {
        self.set_long(block - 8, size);
        self.set_long(block - 4, master);
        self.set_bytes(block, &vec![0; ((size + 3) & !3) as usize]);
        self.heap.blocks.insert(block, size);
        self.set_long(master, block);
        master
    }

    /// A block of `size` bytes in the System heap, cleared, its header as
    /// the application heap's; `None` where the room is used up. Never
    /// reused: what the System heap holds stays.
    pub(crate) fn system_allocate(&mut self, size: u32) -> Option<u32> {
        let rounded = size.checked_add(3)? & !3;
        let block = self.heap.system_next + 8;
        if block + rounded > SYSTEM_HEAP_END {
            return None;
        }
        self.heap.system_next = block + rounded;
        self.set_long(block - 8, size);
        self.set_long(block - 4, 0);
        self.set_bytes(block, &vec![0; rounded as usize]);
        self.heap.blocks.insert(block, size);
        Some(block)
    }

    /// A new handle in the System heap to a block of `size` bytes.
    pub(crate) fn system_new_handle(&mut self, size: u32) -> Option<u32> {
        let master = self.system_master()?;
        let block = self.system_allocate(size)?;
        self.set_long(master, block);
        self.set_long(block - 4, master);
        Some(master)
    }

    /// A handle's block, its flags masked off as 24-bit addressing masks them.
    pub fn deref(&self, handle: u32) -> u32 {
        self.long(handle) & 0x00FF_FFFF
    }

    pub fn handle_size(&self, handle: u32) -> Option<u32> {
        let block = self.deref(handle);
        self.heap.blocks.get(&block).copied().or_else(|| {
            // A ROM resource's: its header's size (`rom_resource`).
            (crate::bus::ROM_BASE..crate::bus::ROM_BASE + 0x2_0000)
                .contains(&block)
                .then(|| self.long(block - 8))
        })
    }

    /// A new master pointer in the System heap, nil.
    pub(crate) fn system_master(&mut self) -> Option<u32> {
        if self.heap.system_masters_left == 0 {
            self.heap.system_masters = self.system_allocate(4 * MASTERS)?;
            self.heap.system_masters_left = MASTERS;
        }
        let master = self.heap.system_masters;
        self.heap.system_masters += 4;
        self.heap.system_masters_left -= 1;
        self.set_long(master, 0);
        Some(master)
    }
}

/// `NewPtr` (`$A11E`): D0 the size; A0 answered. `,CLEAR` is the word's bit 9, flag bit 0 (`,SYS` bit 10, flag bit 1).
pub fn new_ptr(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let size = mac.cpu.registers.d[0];
    if let Some(p) = mac.allocate(size, flags & 1 != 0) {
        mac.cpu.registers.a[0] = p;
        mac.set_mem_err(0);
    } else {
        mac.cpu.registers.a[0] = 0;
        mac.set_mem_err(MEM_FULL);
    }
    Ok(())
}

/// `NewHandle` (`$A122`).
pub fn new_handle(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let size = mac.cpu.registers.d[0];
    if let Some(h) = mac.new_handle_of(size, flags & 1 != 0) {
        mac.cpu.registers.a[0] = h;
        mac.set_mem_err(0);
    } else {
        mac.cpu.registers.a[0] = 0;
        mac.set_mem_err(MEM_FULL);
    }
    Ok(())
}

/// `NewEmptyHandle` (`$A166`): a handle with no block, its master pointer
/// nil, in A0 [documented: Inside Macintosh IV-78].
pub fn new_empty_handle(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    if let Some(h) = mac.new_master() {
        mac.cpu.registers.a[0] = h;
        mac.set_mem_err(0);
    } else {
        mac.cpu.registers.a[0] = 0;
        mac.set_mem_err(MEM_FULL);
    }
    Ok(())
}

/// `ReallocHandle` (`$A027`): A0's handle given a new block of D0 bytes,
/// its old one (if any) let go; the error in D0 [documented: Inside
/// Macintosh II-35].
pub fn realloc_handle(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let (h, size) = (mac.cpu.registers.a[0], mac.cpu.registers.d[0]);
    let old = mac.deref(h);
    if old != 0 {
        mac.heap.blocks.remove(&old);
    }
    if let Some(block) = mac.allocate(size, false) {
        mac.set_long(h, block);
        mac.set_long(block - 4, h);
        mac.set_mem_err(0);
    } else {
        mac.set_long(h, 0);
        mac.set_mem_err(MEM_FULL);
    }
    Ok(())
}

/// `EmptyHandle` (`$A02B`): A0's handle's block let go, its master pointer
/// left nil [documented: Inside Macintosh II-40].
pub fn empty_handle(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let h = mac.cpu.registers.a[0];
    let old = mac.deref(h);
    if old != 0 {
        mac.heap.blocks.remove(&old);
    }
    mac.set_long(h, 0);
    mac.set_mem_err(0);
    Ok(())
}

/// `DisposPtr` (`$A01F`).
pub fn dispose_ptr(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let p = mac.cpu.registers.a[0] & 0x00FF_FFFF;
    mac.release(p);
    mac.set_mem_err(0);
    Ok(())
}

/// `DisposHandle` (`$A023`).
pub fn dispose_handle(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let h = mac.cpu.registers.a[0];
    if h == 0 {
        mac.set_mem_err(NIL_HANDLE);
        return Ok(());
    }
    let p = mac.deref(h);
    mac.release(p);
    mac.set_long(h, 0);
    mac.free_master(h);
    // A master pointer of a program's zone goes back to its free ones.
    if let Some(z) = mac.zone_of(h)
        && let Some(i) = mac.heap.zones.iter().position(|x| x.start == z)
    {
        mac.heap.zones[i].free_masters.push(h);
        mac.set_long(z + H_FST_FREE, h);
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

/// `GetPtrSize` (`$A021`): A0 the pointer; D0 its block's logical size,
/// as `GetHandleSize` gives a handle's [documented: Inside Macintosh
/// II-38]; a pointer to no block, `MemErr` -111 (`memWZErr`) and D0 as it
/// was [inferred].
pub fn get_ptr_size(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let p = mac.cpu.registers.a[0] & 0x00FF_FFFF;
    match mac.heap.blocks.get(&p).copied() {
        Some(size) => {
            mac.set_mem_err(0);
            mac.cpu.registers.d[0] = size;
        }
        None => mac.set_mem_err(-111),
    }
    Ok(())
}

/// `SetPtrSize` (`$A020`): A0 a nonrelocatable block, D0 its new size. A
/// block that cannot move: smaller, it shrinks where it is; larger, it
/// grows into the room up to the next block (or the heap's end), and where
/// there is not that room, `memFullErr` [documented: Inside Macintosh
/// II-37]; a pointer to no block, `memWZErr`.
pub fn set_ptr_size(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let p = mac.cpu.registers.a[0] & 0x00FF_FFFF;
    let size = mac.cpu.registers.d[0];
    let Some(old) = mac.heap.blocks.get(&p).copied() else {
        mac.set_mem_err(-111);
        return Ok(());
    };
    let end = p + ((size + 3) & !3);
    if size > old {
        let room = mac
            .heap
            .blocks
            .range(p + 1..)
            .next()
            .map_or(mac.heap.limit, |(&b, _)| b - 8);
        if end > room {
            mac.set_mem_err(MEM_FULL);
            return Ok(());
        }
        if end > mac.heap.next {
            mac.heap.next = end;
            if end > mac.long(lowmem::HEAP_END) {
                mac.set_zone_end(end);
            }
        }
    }
    mac.heap.blocks.insert(p, size);
    mac.set_long(p - 8, size);
    mac.set_mem_err(0);
    Ok(())
}

impl Mac {
    /// A handle's block made `size` bytes: kept where it is if it shrinks,
    /// moved to a new block if it grows, the master pointer's flags kept.
    /// The error `SetHandleSize` answers, or nought.
    pub fn resize_handle(&mut self, h: u32, size: u32) -> i16 {
        let Some(old) = self.handle_size(h) else {
            return NIL_HANDLE;
        };
        let from = self.deref(h);
        if size <= old {
            self.heap.blocks.insert(from, size);
            return 0;
        }
        let Some(to) = self.allocate(size, false) else {
            return MEM_FULL;
        };
        let bytes = self.bytes(from, old as usize);
        self.set_bytes(to, &bytes);
        self.heap.blocks.remove(&from);
        let flags = self.long(h) & 0xFF00_0000;
        self.set_long(h, flags | to);
        self.set_long(to - 4, h);
        0
    }
}

/// `RecoverHandle` (`$A128`): A0 a block's address; its handle answered in
/// A0, D0 left as it was.
#[allow(clippy::unnecessary_wraps)]
pub fn recover_handle(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let block = mac.cpu.registers.a[0] & 0x00FF_FFFF;
    let master = mac.long(block.wrapping_sub(4));
    mac.cpu.registers.a[0] = if mac.heap.blocks.contains_key(&block) {
        master
    } else {
        0
    };
    mac.set_word(lowmem::MEM_ERR, 0);
    Ok(())
}

/// `SetHandleSize` (`$A024`).
pub fn set_handle_size(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let (h, size) = (mac.cpu.registers.a[0], mac.cpu.registers.d[0]);
    let err = mac.resize_handle(h, size);
    mac.set_mem_err(err);
    Ok(())
}

fn set_master_flags(mac: &mut Mac, set: u8, clear: u8) {
    let h = mac.cpu.registers.a[0];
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
    mac.cpu.registers.d[0] &= 0x00FF_FFFF;
    Ok(())
}

/// `HPurge` (`$A049`): purgeable. (Nothing is purged yet.)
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

/// `MoveHHi` (`$A064`): nothing moves here, and blocks are never in the way.
pub fn move_h_hi(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    mac.set_mem_err(0);
    Ok(())
}

/// `MaxApplZone` (`$A063`): the zone grown to `ApplLimit`, its end
/// (`HeapEnd`, `bkLim`) there [documented: Inside Macintosh II-30].
pub fn max_appl_zone(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let limit = mac.heap.limit;
    mac.set_zone_end(limit);
    mac.set_mem_err(0);
    Ok(())
}

/// `MoreMasters` (`$A036`): a block of master pointers more, in the current
/// zone [measured: `moremasters`].
pub fn more_masters(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let made = if let Some(z) = mac.current_zone() {
        let start = mac.heap.zones[z].start;
        let count = u32::from(mac.word(start + MORE_MAST)).max(1);
        mac.zone_more_masters(z, count)
    } else {
        mac.more_masters_block()
    };
    mac.set_mem_err(if made.is_some() { 0 } else { MEM_FULL });
    Ok(())
}

/// `FreeMem` (`$A01C`): the bytes free in the heap, in D0 -- here what lies
/// between the next block and the heap's limit [inferred: a Mac counts its
/// free blocks too, as MacLoom's heap reuses them once it is full; not yet
/// probed].
pub fn free_mem(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    // A program's own zone, current: its header's `zcbFree` [measured:
    // `initzone` `alloc`].
    if let Some(z) = mac.current_zone() {
        mac.cpu.registers.d[0] = mac.long(mac.heap.zones[z].start + ZCB_FREE);
        return Ok(());
    }
    let free = mac.heap.limit.saturating_sub(mac.heap.next);
    mac.cpu.registers.d[0] = free;
    Ok(())
}

/// `MaxMem` (`$A01D`): the largest block the heap could give, in D0, and
/// how far the zone could still grow, in A0 -- from its end (`HeapEnd`) to
/// `ApplLimit` [documented: Inside Macintosh II-38]. MacLoom purges
/// nothing, so the largest block is the largest free now.
pub fn max_mem(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let largest = largest_free(mac);
    let grow = mac.heap.limit.saturating_sub(mac.long(lowmem::HEAP_END));
    // MemErr first: it is written to D0 too.
    mac.set_mem_err(0);
    mac.cpu.registers.d[0] = largest;
    mac.cpu.registers.a[0] = grow;
    Ok(())
}

/// `SetGrowZone` (`$A04B`): A0 the procedure the heap calls when it is out
/// of room, kept in the zone's `gzProc` [documented: Inside Macintosh
/// II-42]. MacLoom's heap does not yet call it.
pub fn set_grow_zone(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let zone = mac.long(lowmem::THE_ZONE);
    mac.set_long(zone + 16, mac.cpu.registers.a[0]);
    mac.cpu.registers.d[0] = 0;
    Ok(())
}

/// `HandleZone` (`$A126`): the zone A0's handle is in, in A0 -- a
/// program's own (`InitZone`) or else the application's.
pub fn handle_zone(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let h = mac.cpu.registers.a[0];
    mac.cpu.registers.a[0] = mac
        .zone_of(h)
        .unwrap_or_else(|| mac.long(lowmem::APPL_ZONE));
    mac.set_mem_err(0);
    mac.cpu.registers.d[0] = 0;
    Ok(())
}

/// `SetZone` (`$A01B`): A0 made the current zone (`TheZone`)
/// [documented: Inside Macintosh II-31]. MacLoom gives out blocks in the
/// application's heap unless the zone is one a program made (`InitZone`).
pub fn set_zone(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    mac.set_long(lowmem::THE_ZONE, mac.cpu.registers.a[0]);
    mac.set_mem_err(0);
    Ok(())
}

/// `StackSpace` (`$A065`): the room left the stack, in D0 -- from the stack
/// pointer down to the heap as it stands (`HiHeapMark`, its top), not to
/// the limit it may grow to [documented: Inside Macintosh II-17].
pub fn stack_space(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let sp = mac.cpu.registers.sp();
    mac.cpu.registers.d[0] = sp.saturating_sub(mac.heap.next);
    Ok(())
}

/// The largest block the heap can give: the room past its end, or the
/// largest gap disposed blocks left.
fn largest_free(mac: &Mac) -> u32 {
    let mut best = mac.heap.limit.saturating_sub(mac.heap.next);
    let mut from = mac.heap.start;
    for (&block, &size) in &mac.heap.blocks {
        let header = block - 8;
        if header >= from {
            best = best.max(header - from);
        }
        from = from.max(block + ((size + 3) & !3));
    }
    best.saturating_sub(8)
}

/// `PurgeMem` (`$A04D`): purgeable blocks purged until D0's bytes are free
/// in one block; `memFullErr` where they cannot be [documented: Inside
/// Macintosh II-40]. MacLoom purges nothing: the room is there or it is
/// not.
pub fn purge_mem(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let need = mac.cpu.registers.d[0];
    let err = if need <= largest_free(mac) {
        0
    } else {
        MEM_FULL
    };
    mac.set_mem_err(err);
    Ok(())
}

/// `PurgeSpace` (`$A062`): the free bytes there would be were every
/// purgeable block purged, in D0, and the largest block, in A0
/// [documented: Inside Macintosh IV-77]. MacLoom purges nothing, so both
/// are what is free now; D0 holds the largest block too, as the heap is
/// not compacted.
pub fn purge_space(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let largest = largest_free(mac);
    // MemErr first: it is written to D0 too.
    mac.set_mem_err(0);
    mac.cpu.registers.a[0] = largest;
    mac.cpu.registers.d[0] = largest;
    Ok(())
}

/// `CompactMem` (`$A04C`): the heap compacted toward D0's bytes; the
/// largest free block, in D0 [documented: Inside Macintosh II-39].
pub fn compact_mem(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let largest = largest_free(mac);
    mac.set_mem_err(0);
    mac.cpu.registers.d[0] = largest;
    Ok(())
}

/// `GetZone` (`$A01A`): the current heap zone (`TheZone`), in A0
/// [documented: Inside Macintosh II-31].
pub fn get_zone(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    mac.cpu.registers.a[0] = mac.long(lowmem::THE_ZONE);
    mac.set_mem_err(0);
    Ok(())
}

/// `ReserveMem` (`$A040`): room for D0's bytes made low in the heap -- here
/// the heap is never fragmented, so there is room or there is not.
pub fn reserve_mem(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let size = mac.cpu.registers.d[0];
    let free = mac.heap.limit.saturating_sub(mac.heap.next);
    mac.set_mem_err(if size <= free { 0 } else { MEM_FULL });
    Ok(())
}

/// `SetApplLimit` (`$A02D`): the heap's limit (`ApplLimit`) moved to A0 --
/// lowered, room for the stack made; `memFullErr` where blocks already lie
/// past it [documented: Inside Macintosh II-30].
pub fn set_appl_limit(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let limit = mac.cpu.registers.a[0] & 0x00FF_FFFF;
    if limit < mac.heap.next {
        mac.set_mem_err(MEM_FULL);
        return Ok(());
    }
    mac.heap.limit = limit;
    mac.set_long(lowmem::APPL_LIMIT, limit);
    mac.set_mem_err(0);
    Ok(())
}

/// `InitZone` (`$A019`): A0 a block -- `startPtr`, `limitPtr`,
/// `cMoreMasters`, `pGrowZone` -- made a heap zone and the current one:
/// its 52-byte header, `bkLim` twelve bytes short of the limit (the
/// zone's trailer), then a block of `cMoreMasters` master pointers, the
/// last the first free (`hFstFree`); `zcbFree` what is left; `purgePtr`
/// and `allocPtr` its first block [measured: `initzone`]. The System's
/// patch puts a routine of its own in `sparePtr`; MacLoom has none, and
/// leaves it nought.
pub fn init_zone(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let (start, limit) = (mac.long(pb) & 0x00FF_FFFF, mac.long(pb + 4) & 0x00FF_FFFF);
    let masters = u32::from(mac.word(pb + 8));
    let grow = mac.long(pb + 10);
    let end = limit.saturating_sub(12);
    mac.set_bytes(start, &[0; ZONE_HEADER as usize]);
    mac.set_long(start + BK_LIM, end);
    mac.set_long(start + PURGE_PTR, start + ZONE_HEADER);
    mac.set_long(start + ALLOC_PTR, start + ZONE_HEADER);
    mac.set_long(start + GZ_PROC, grow);
    mac.set_word(start + MORE_MAST, masters as u16);
    mac.set_long(start + ZCB_FREE, end.saturating_sub(start + ZONE_HEADER));
    // Blocks of the application's heap that lay in the block are let go:
    // the zone is the program's now.
    mac.heap.zones.retain(|z| z.start != start);
    mac.heap.zones.push(Zone {
        start,
        free_masters: Vec::new(),
    });
    let z = mac.heap.zones.len() - 1;
    mac.set_long(lowmem::THE_ZONE, start);
    if masters > 0 && mac.zone_more_masters(z, masters).is_none() {
        mac.set_mem_err(MEM_FULL);
        return Ok(());
    }
    mac.set_mem_err(0);
    Ok(())
}
