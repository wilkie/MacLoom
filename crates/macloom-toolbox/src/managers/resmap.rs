//! The resource maps in memory, as the Resource Manager keeps them: each
//! open file's map read into a handle -- its header copied into the first
//! 16 bytes, the next map's handle at 16, the file's reference number at
//! 20, each resource's handle in its reference's last long -- chained from
//! `TopMapHndl` ($A50), the System's in `SysMapHndl` ($A54) [documented:
//! Inside Macintosh I-128].
//!
//! MacLoom finds resources in the forks it parsed (`managers::resource`);
//! the maps are kept for the programs that read them, and for those that
//! patch `CheckLoad` -- the ROM's routine every resource is loaded
//! through, the OS trap table's entry $FC [read out: the Plus ROM, $414130
//! jumps through $7F0]. Where it is patched, a resource is loaded by
//! calling the patch as the ROM does: A2 the resource's reference in the
//! map, A3 its type's entry, A4 the map's handle; the handle given back in
//! A0. The patch's call to the original reaches MacLoom's own (`check_load`)
//! [observed: Kognix's installer decompresses each resource so].

use std::collections::HashMap;

use macloom_machine::lowmem;

use crate::mac::{Mac, RETURN_ADDRESS, Stop, stub_address};
use crate::managers::disk::SYSTEM_REFNUM;
use crate::traps::{OS_TABLE, Trap};

/// `SysMapHndl`.
const SYS_MAP_HNDL: u32 = 0xA54;
/// `ResLoad`.
const RES_LOAD: u32 = 0xA5E;
/// A handle's flag: a resource's.
const RESOURCE: u8 = 0x20;

/// The maps in memory: each file's map handle, and where each of its
/// resources' references and types' entries are in it.
#[derive(Debug, Default)]
pub struct Maps {
    handles: Vec<(u16, u32)>,
    entries: HashMap<(u16, [u8; 4], i16), (u32, u32)>,
    keys: HashMap<(u16, u32), ([u8; 4], i16)>,
}

fn be16(b: &[u8], at: usize) -> usize {
    b.get(at..at + 2)
        .map_or(0, |x| usize::from(u16::from_be_bytes([x[0], x[1]])))
}

fn be32(b: &[u8], at: usize) -> usize {
    b.get(at..at + 4)
        .map_or(0, |x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]) as usize)
}

impl Mac {
    /// A file's map read into memory from its fork's bytes, put at the top
    /// of the chain (the System's, its own handle too).
    #[allow(clippy::many_single_char_names)]
    pub(crate) fn install_map(&mut self, refnum: u16, fork: &[u8]) {
        let (map_at, map_len) = (be32(fork, 4), be32(fork, 12));
        let Some(raw) = fork.get(map_at..map_at + map_len) else {
            return;
        };
        if map_len < 30 || fork.len() < 16 {
            return;
        }
        let mut map = raw.to_vec();
        map[..16].copy_from_slice(&fork[..16]);
        // Each reference's handle cleared, whatever the file kept there:
        // the ROM's open does so ($4134A6) [read out: the Plus ROM;
        // observed: Artlantis's, every one a stale handle].
        let types = be16(&map, 24);
        for t in 0..=be16(&map, types) {
            let e = types + 2 + 8 * t;
            let refs = types + be16(&map, e + 6);
            for i in 0..=be16(&map, e + 4) {
                if let Some(h) = map.get_mut(refs + 12 * i + 8..refs + 12 * i + 12) {
                    h.fill(0);
                }
            }
        }
        // The System file's map in the System heap, where the boot reads it
        // in: its master pointer and block as the Mac has them, from a
        // floppy and from the hard disk [measured: `sysmap`, `sysmaphd`].
        let h = if refnum == SYSTEM_REFNUM {
            let (master, block) = if self.disk.as_ref().is_some_and(|d| d.drive != 1) {
                (0x1494, 0x0002_16C0)
            } else {
                (0x1498, 0x0001_FF76)
            };
            self.system_handle(master, block, map.len() as u32)
        } else {
            let Some(h) = self.new_handle_of(map.len() as u32, false) else {
                return;
            };
            h
        };
        let p = self.deref(h);
        self.set_bytes(p, &map);
        self.set_long(p + 16, self.long(lowmem::TOP_MAP_HNDL));
        self.set_word(p + 20, refnum);
        self.set_long(lowmem::TOP_MAP_HNDL, h);
        if refnum == SYSTEM_REFNUM {
            self.set_long(SYS_MAP_HNDL, h);
        }
        let types = be16(&map, 24);
        let n = be16(&map, types) + 1;
        for t in 0..n {
            let e = types + 2 + 8 * t;
            let Some(kind) = map.get(e..e + 4) else { break };
            let kind: [u8; 4] = kind.try_into().expect("four bytes");
            let count = be16(&map, e + 4) + 1;
            let refs = types + be16(&map, e + 6);
            for i in 0..count {
                let r = refs + 12 * i;
                let id = be16(&map, r) as i16;
                self.res_maps
                    .entries
                    .insert((refnum, kind, id), (r as u32, e as u32));
                self.res_maps.keys.insert((refnum, r as u32), (kind, id));
            }
        }
        self.res_maps.handles.push((refnum, h));
    }

    /// A file's map taken out of the chain and given up.
    pub(crate) fn remove_map(&mut self, refnum: u16) {
        let Some(i) = self.res_maps.handles.iter().position(|&(r, _)| r == refnum) else {
            return;
        };
        let (_, h) = self.res_maps.handles.remove(i);
        let next = self.long(self.deref(h) + 16);
        // Unlinked from whichever map, or the top, names it.
        if self.long(lowmem::TOP_MAP_HNDL) == h {
            self.set_long(lowmem::TOP_MAP_HNDL, next);
        } else {
            for &(_, other) in &self.res_maps.handles.clone() {
                let p = self.deref(other);
                if self.long(p + 16) == h {
                    self.set_long(p + 16, next);
                }
            }
        }
        self.res_maps.entries.retain(|k, _| k.0 != refnum);
        self.res_maps.keys.retain(|k, _| k.0 != refnum);
        let block = self.deref(h);
        self.heap.blocks.remove(&block);
    }

    fn map_handle(&self, refnum: u16) -> Option<u32> {
        self.res_maps
            .handles
            .iter()
            .find(|&&(r, _)| r == refnum)
            .map(|&(_, h)| h)
    }

    /// A resource's handle written into its reference in the map.
    pub(crate) fn note_resource_handle(&mut self, kind: [u8; 4], id: i16, file: u16, h: u32) {
        if let (Some(mh), Some(&(r, _))) = (
            self.map_handle(file),
            self.res_maps.entries.get(&(file, kind, id)),
        ) {
            let p = self.deref(mh);
            self.set_long(p + r + 8, h);
        }
    }

    /// Whether a program has put its own `CheckLoad` in.
    fn check_load_patched(&self) -> bool {
        let stub = stub_address(Trap::Os {
            number: 0xFC,
            flags: 0,
            keeps_a0: false,
        });
        self.long(OS_TABLE + 4 * 0xFC) != stub
    }

    /// A resource loaded through the program's `CheckLoad`, where it has
    /// one and the file has a map: its handle (none where it gave none);
    /// `None` where MacLoom should load it itself.
    pub(crate) fn load_through_patch(
        &mut self,
        kind: [u8; 4],
        id: i16,
        file: u16,
    ) -> Option<Result<u32, Stop>> {
        if !self.check_load_patched() {
            return None;
        }
        let mh = self.map_handle(file)?;
        let &(r, e) = self.res_maps.entries.get(&(file, kind, id))?;
        let patch = self.long(OS_TABLE + 4 * 0xFC);
        let saved = self.cpu.registers.clone();
        let p = self.deref(mh);
        self.cpu.registers.a[2] = p + r;
        self.cpu.registers.a[3] = p + e;
        self.cpu.registers.a[4] = mh;
        let sp = self.cpu.registers.sp().wrapping_sub(4);
        self.set_long(sp, RETURN_ADDRESS);
        self.cpu.registers.set_sp(sp);
        self.cpu.registers.pc = patch;
        let outcome = self.run_until(500_000_000, true);
        let h = self.cpu.registers.a[0];
        self.cpu.registers = saved;
        Some(outcome.map(|()| {
            if h != 0 {
                self.resources.insert((kind, id, file), h);
            }
            h
        }))
    }
}

/// `CheckLoad` (OS trap $FC), MacLoom's own, as a patch calls the original:
/// A2 a resource's reference in the map A4 names; its data read into its
/// handle -- a new one where it has none -- where `ResLoad` is true, an
/// empty handle where it is not; the handle in its reference and in A0.
pub fn check_load(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let (a2, a4) = (mac.cpu.registers.a[2], mac.cpu.registers.a[4]);
    let p = mac.deref(a4);
    let file = mac.word(p + 20);
    let Some(&(kind, id)) = mac.res_maps.keys.get(&(file, a2.wrapping_sub(p))) else {
        mac.cpu.registers.a[0] = 0;
        mac.cpu.registers.d[0] = (-192i32) as u32;
        return Ok(());
    };
    let data = mac
        .fork_of(file)
        .and_then(|f| f.get(macloom_rsrc::OsType(kind), id))
        .map(|r| r.data.clone())
        .unwrap_or_default();
    let load = mac.byte(RES_LOAD) != 0;
    let mut h = mac.long(a2 + 8);
    if h == 0 {
        h = if load {
            let h = mac.new_handle_of(data.len() as u32, false).unwrap_or(0);
            if h != 0 {
                let b = mac.deref(h);
                mac.set_bytes(b, &data);
            }
            h
        } else {
            mac.new_master().unwrap_or(0)
        };
        if h != 0 && load {
            mac.set_byte(h, mac.byte(h) | RESOURCE);
        }
    } else if load
        && mac.deref(h) == 0
        && let Some(block) = mac.allocate(data.len() as u32, false)
    {
        mac.set_bytes(block, &data);
        mac.set_long(h, block);
        mac.set_byte(h, RESOURCE);
        mac.set_long(block - 4, h);
    }
    mac.set_long(a2 + 8, h);
    if h != 0 {
        mac.resources.insert((kind, id, file), h);
    }
    mac.cpu.registers.a[0] = h;
    mac.cpu.registers.d[0] = 0;
    mac.set_word(lowmem::RES_ERR, 0);
    Ok(())
}
