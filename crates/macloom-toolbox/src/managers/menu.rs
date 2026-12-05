//! The Menu Manager: menus in guest memory, as Inside Macintosh lays them
//! out, and the menu bar drawn by the System's own menu bar definition
//! procedure (`MBDF` 0) and each menu sized by its own (`MDEF` 0), both run
//! as guest code, as on a Mac [measured: `menus`].
//!
//! A menu is a handle: `menuID`, `menuWidth`, `menuHeight`, `menuProc` (the
//! `MDEF`'s handle), `enableFlags` (bit 0 the menu, bit n item n), then its
//! title and its items -- each a name, then its icon, key, mark and style
//! bytes -- and a zero byte. The menu list (`MenuList`) is a handle: the
//! offset of its last entry, the right edge of its last title, the `MBAR`'s
//! ID, then each menu's handle and title's left edge, then the hierarchical
//! menus' part, empty.
//!
//! Not yet: `MenuSelect` and the mouse, hierarchical menus, `FlashMenuBar`,
//! `MenuChoice`, colour tables.

use crate::dispatch::{Answer, Args};
use crate::mac::{Arg, Mac, Stop};

// Low-memory globals.
const MENU_LIST: u32 = 0xA1C;
const THE_MENU: u32 = 0xA26;
const MBDF_HNDL: u32 = 0xB58;
const TOP_MENU_ITEM: u32 = 0xA0A;
/// The `MBDF`'s own data, a handle it makes at `mbInit` where this is -1
/// [read out: `MBDF` 0].
const MB_SAVE_LOC: u32 = 0xB5C;

// A menu's fields.
const MENU_WIDTH: u32 = 2;
const MENU_HEIGHT: u32 = 4;
const MENU_PROC: u32 = 6;
const ENABLE_FLAGS: u32 = 10;
const MENU_DATA: u32 = 14;

// The MBDF's messages.
const MB_DRAW: u16 = 0;
const MB_CALC: u16 = 2;
const MB_INIT: u16 = 3;
const MB_HILITE: u16 = 5;

// The MDEF's.
const M_SIZE: u16 = 2;

/// The check mark, as `CheckItem` sets it.
const CHECK_MARK: u8 = 0x12;

impl Mac {
    /// The menus in the bar, left to right: handle and entry offset.
    fn menus(&self) -> Vec<(u32, u32)> {
        let list = self.long(MENU_LIST);
        if list == 0 {
            return Vec::new();
        }
        let p = self.deref(list);
        let last_entry = u32::from(self.word(p));
        (6..=last_entry)
            .step_by(6)
            .map(|at| (self.long(p + at), at))
            .collect()
    }

    fn menu_by_id(&self, id: i16) -> Option<(u32, u32)> {
        self.menus()
            .into_iter()
            .find(|&(m, _)| self.word(self.deref(m)) as i16 == id)
    }

    /// Where the list's hierarchical part begins: after the bar's menus,
    /// its header -- `lastHMenu`, the offset of its last entry from here,
    /// and `menuTitleSave` -- then its entries, a handle and a nought word
    /// each [measured: `hiermenus`].
    fn hier_start(&self) -> Option<u32> {
        let list = self.long(MENU_LIST);
        (list != 0).then(|| u32::from(self.word(self.deref(list))) + 6)
    }

    /// The hierarchical menus, first to last: handle and entry offset.
    fn hier_menus(&self) -> Vec<(u32, u32)> {
        let Some(start) = self.hier_start() else {
            return Vec::new();
        };
        let p = self.deref(self.long(MENU_LIST));
        let last = u32::from(self.word(p + start));
        (6..=last)
            .step_by(6)
            .map(|at| (self.long(p + start + at), start + at))
            .collect()
    }

    fn hier_menu_by_id(&self, id: i16) -> Option<(u32, u32)> {
        self.hier_menus()
            .into_iter()
            .find(|&(m, _)| self.word(self.deref(m)) as i16 == id)
    }

    /// The offset in a menu's record of each item's name, and of its end
    /// (the zero byte).
    fn items(&self, m: u32) -> (Vec<u32>, u32) {
        let p = self.deref(m);
        let mut at = MENU_DATA + 1 + u32::from(self.byte(p + MENU_DATA));
        let mut items = Vec::new();
        while self.byte(p + at) != 0 && items.len() < 1000 {
            items.push(at);
            at += 1 + u32::from(self.byte(p + at)) + 4;
        }
        (items, at)
    }

    /// An item's address, 1-based.
    fn item(&self, m: u32, n: i16) -> Option<u32> {
        let (items, _) = self.items(m);
        let i = usize::try_from(n).ok()?.checked_sub(1)?;
        items.get(i).map(|&at| self.deref(m) + at)
    }

    fn call_mbdf(&mut self, message: u16, parm1: u16, parm2: u32) -> Result<u32, Stop> {
        let h = self.long(MBDF_HNDL);
        if h == 0 {
            return Ok(0);
        }
        let code = self.deref(h);
        self.call_guest(
            code,
            &[
                Arg::Word(0),
                Arg::Word(message),
                Arg::Word(parm1),
                Arg::Long(parm2),
            ],
            4,
        )
    }

    /// `CalcMenuSize`: the menu's `MDEF` asked its size.
    fn calc_menu_size(&mut self, m: u32) -> Result<(), Stop> {
        let proc = self.long(self.deref(m) + MENU_PROC);
        if proc == 0 {
            return Ok(());
        }
        let scratch = self
            .scratch_allocate(10)
            .ok_or_else(|| Stop::Unsupported("CalcMenuSize: no room".into()))?;
        let code = self.deref(proc);
        let wmgr = self.long(macloom_machine::lowmem::WMGR_PORT);
        let saved = self.the_port();
        self.set_the_port(wmgr);
        let result = self.call_guest(
            code,
            &[
                Arg::Word(M_SIZE),
                Arg::Long(m),
                Arg::Long(scratch),
                Arg::Long(0),
                Arg::Long(scratch + 8),
            ],
            0,
        );
        self.set_the_port(saved);
        self.dispose_block(scratch);
        result.map(|_| ())
    }

    /// Items appended to a menu: each name, and its icon, key, mark and
    /// style; and each disabled where it says.
    fn append_items(&mut self, m: u32, items: &[Item]) {
        let (existing, end) = self.items(m);
        let size = self.handle_size(m).unwrap_or(end + 1);
        let added: u32 = items.iter().map(|i| 1 + i.name.len() as u32 + 4).sum();
        self.resize_handle(m, size + added);
        let p = self.deref(m);
        let mut at = p + end;
        for item in items {
            self.set_byte(at, item.name.len() as u8);
            self.set_bytes(at + 1, &item.name);
            at += 1 + item.name.len() as u32;
            self.set_bytes(at, &[item.icon, item.key, item.mark, item.style]);
            at += 4;
        }
        self.set_byte(at, 0);
        for (i, item) in items.iter().enumerate() {
            let n = existing.len() + 1 + i;
            if !item.enabled && n < 32 {
                let flags = self.long(p + ENABLE_FLAGS) & !(1 << n);
                self.set_long(p + ENABLE_FLAGS, flags);
            }
        }
    }
}

impl Mac {
    /// Items put in after the `after`-th (none: first; past the last:
    /// last), the enable flags of those after them moved along.
    fn insert_items(&mut self, m: u32, items: &[Item], after: usize) {
        let (existing, end) = self.items(m);
        let after = after.min(existing.len());
        let p = self.deref(m);
        let split = existing.get(after).copied().unwrap_or(end);
        let tail = self.bytes(p + split, (end - split) as usize);
        let mut added = Vec::new();
        for item in items {
            added.push(item.name.len() as u8);
            added.extend_from_slice(&item.name);
            added.extend_from_slice(&[item.icon, item.key, item.mark, item.style]);
        }
        let size = self.handle_size(m).unwrap_or(end + 1);
        self.resize_handle(m, size + added.len() as u32);
        let p = self.deref(m);
        self.set_bytes(p + split, &added);
        self.set_bytes(p + split + added.len() as u32, &tail);
        self.set_byte(p + end + added.len() as u32, 0);
        // Flag bit n is item n (bit 0 the menu); those past the insertion
        // move up by the items put in.
        let flags = self.long(p + ENABLE_FLAGS);
        let k = items.len() as u32;
        let low_mask = if after + 1 >= 32 {
            u32::MAX
        } else {
            (1u32 << (after + 1)) - 1
        };
        let mut new = (flags & low_mask) | ((flags & !low_mask).checked_shl(k).unwrap_or(0));
        for (i, item) in items.iter().enumerate() {
            let n = after + 1 + i;
            if n < 32 {
                if item.enabled {
                    new |= 1 << n;
                } else {
                    new &= !(1 << n);
                }
            }
        }
        self.set_long(p + ENABLE_FLAGS, new);
    }
}

/// `InsertMenuItem(theMenu, itemString, afterItem)` (`$A826`, `InsMenuItem`):
/// items, read as `AppendMenu` reads them, put in after an item -- 0 before
/// the first, past the last after it -- the menu to be sized again
/// [documented: Inside Macintosh IV-55].
pub fn insert_menu_item(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    let data = mac.pstring(args.long(mac));
    let after = args.signed(mac);
    let items = parse_items(&data);
    mac.insert_items(m, &items, usize::try_from(after).unwrap_or(0));
    let p = mac.deref(m);
    mac.set_word(p + MENU_WIDTH, 0xFFFF);
    mac.set_word(p + MENU_HEIGHT, 0xFFFF);
    Ok(Answer::Nothing)
}

/// `DelMenuItem(theMenu, item)` (`$A952`, `DeleteMenuItem`): the item taken
/// out where there is one, the menu's size made -1 to be worked out again.
/// The enable flags move down a bit above the item's whatever it is, the
/// top bit kept: item 0's takes the menu's own bit, one past the last
/// leaves them as they were [measured: `delmenu`].
pub fn delete_menu_item(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    let n = args.signed(mac);
    let (items, end) = mac.items(m);
    if let Some(i) = usize::try_from(n).ok().and_then(|n| n.checked_sub(1))
        && let Some(&at) = items.get(i)
    {
        {
            let next = items.get(i + 1).copied().unwrap_or(end);
            let size = mac.handle_size(m).unwrap_or(end + 1);
            let p = mac.deref(m);
            let tail = mac.bytes(p + next, (size - next) as usize);
            mac.set_bytes(p + at, &tail);
            mac.resize_handle(m, size - (next - at));
        }
    }
    let p = mac.deref(m);
    if (0..32).contains(&n) {
        let flags = mac.long(p + ENABLE_FLAGS);
        let low = (1u32 << n) - 1;
        let high = (((flags as i32) >> (n + 1)) << n) as u32;
        mac.set_long(p + ENABLE_FLAGS, (flags & low) | (high & !low));
    }
    mac.set_word(p + MENU_WIDTH, 0xFFFF);
    mac.set_word(p + MENU_HEIGHT, 0xFFFF);
    Ok(Answer::Nothing)
}

/// An item, as `AppendMenu` reads it.
#[derive(Debug, Default)]
struct Item {
    name: Vec<u8>,
    icon: u8,
    key: u8,
    mark: u8,
    style: u8,
    enabled: bool,
}

/// `AppendMenu`'s items: separated by `;` or a return; in each, `^` and a
/// digit the icon (its number less '0'), `!` and a character the mark, `<`
/// and B, I, U, O or S a style, `/` and a character the key, `(` disabled;
/// the rest the name [measured: `menus` `menu`].
fn parse_items(data: &[u8]) -> Vec<Item> {
    let mut items = Vec::new();
    for text in data.split(|&c| c == b';' || c == b'\r') {
        let mut item = Item {
            enabled: true,
            ..Item::default()
        };
        let mut chars = text.iter().copied();
        while let Some(c) = chars.next() {
            match c {
                b'^' => item.icon = chars.next().unwrap_or(b'0').wrapping_sub(b'0'),
                b'!' => item.mark = chars.next().unwrap_or(0),
                b'/' => item.key = chars.next().unwrap_or(0),
                b'<' => {
                    item.style |= match chars.next() {
                        Some(b'B') => 1,
                        Some(b'I') => 2,
                        Some(b'U') => 4,
                        Some(b'O') => 8,
                        Some(b'S') => 16,
                        _ => 0,
                    }
                }
                b'(' => item.enabled = false,
                c => item.name.push(c),
            }
        }
        items.push(item);
    }
    items
}

/// `InitMenus` (`$A930`): an empty menu list, the `MBDF` loaded and told to
/// begin, and the bar drawn.
pub fn init_menus(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    mac.init_menus()?;
    Ok(Answer::Nothing)
}

impl Mac {
    /// `InitMenus`'s work, as System 6.0.8's does it: the `MBDF` found
    /// again, and where there is a menu list already -- `InitWindows`
    /// makes one, calling it -- only its bar's resource ID nought; else a
    /// list made, 12 bytes cleared, `lastRight` 10 [read out: the System's
    /// `InitMenus`, $11AFE in the Mac's RAM].
    pub(crate) fn init_menus(&mut self) -> Result<(), Stop> {
        let mbdf = self.resource(*b"MBDF", 0).unwrap_or(0);
        self.set_long(MBDF_HNDL, mbdf);
        let list = self.long(MENU_LIST);
        if (list as i32) > 0 {
            let p = self.deref(list);
            self.set_word(p + 4, 0);
            return Ok(());
        }
        init_menu_list(self)
    }
}

fn init_menu_list(mac: &mut Mac) -> Result<(), Stop> {
    let list = mac
        .new_handle_of(12, true)
        .ok_or_else(|| Stop::Unsupported("InitMenus: no room".into()))?;
    let p = mac.deref(list);
    mac.set_word(p, 0);
    mac.set_word(p + 2, 10);
    mac.set_word(p + 4, 0);
    mac.set_long(MENU_LIST, list);
    mac.set_word(THE_MENU, 0);
    mac.set_long(MB_SAVE_LOC, 0xFFFF_FFFF);
    // `TopMenuItem` and `AtMenuBottom`, where `MenuSelect` scrolls a menu
    // to: -1 each after the `Init` calls [measured: `lowmem`]. The `MDEF`
    // places items from them, so a menu drawn before any `MenuSelect` is
    // drawn from there [measured: `menus` `draw`].
    mac.set_long(TOP_MENU_ITEM, 0xFFFF_FFFF);
    // The Window Manager port's clip left as `InitWindows` left it, the
    // desktop, where the bar's drawing opens it wide [measured: `wmgrpen`
    // `menus`].
    let wmgr = mac.long(macloom_machine::lowmem::WMGR_PORT);
    let clip = (wmgr != 0).then(|| mac.region(mac.long(wmgr + 28)));
    mac.call_mbdf(MB_INIT, 0, 0)?;
    mac.call_mbdf(MB_CALC, 0, 0)?;
    mac.call_mbdf(MB_DRAW, 0, 0)?;
    if let Some(clip) = clip {
        mac.write_region(mac.long(wmgr + 28), &clip);
    }
    Ok(())
}

/// `NewMenu(menuID, menuTitle): MenuHandle` (`$A931`): no items, every one
/// enabled, its size not yet known (-1) [measured: `menus` `menu`], drawn by
impl Mac {
    /// A menu's definition procedure, as `NewMenu` and `GetMenu` ask for
    /// it, with `ROMMapInsert` set ($1282E, the System's `NewMenu`; the
    /// ROM's `GetMenu` at $415FF2): `MDEF` 0 the ROM's, taking nothing
    /// from the heap [observed: Disk Copy's heap, no `MDEF` in it]; any
    /// other the program's or the System's.
    fn menu_definition(&mut self, id: i16) -> u32 {
        if id == 0 {
            self.rom_resource(*b"MDEF", 0)
        } else {
            self.resource(*b"MDEF", id)
        }
        .unwrap_or(0)
    }
}

/// `MDEF` 0.
pub fn new_menu(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.word(mac);
    let title = mac.pstring(args.long(mac));
    let m = mac
        .new_handle_of(MENU_DATA + 1 + title.len() as u32 + 1, true)
        .ok_or_else(|| Stop::Unsupported("NewMenu: no room".into()))?;
    let mdef = mac.menu_definition(0);
    let p = mac.deref(m);
    mac.set_word(p, id);
    mac.set_word(p + MENU_WIDTH, 0xFFFF);
    mac.set_word(p + MENU_HEIGHT, 0xFFFF);
    mac.set_long(p + MENU_PROC, mdef);
    mac.set_long(p + ENABLE_FLAGS, 0xFFFF_FFFF);
    mac.set_byte(p + MENU_DATA, title.len() as u8);
    mac.set_bytes(p + MENU_DATA + 1, &title);
    Ok(Answer::Long(m))
}

/// `AppendMenu(theMenu, data)` (`$A933`): its size left unknown again.
pub fn append_menu(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    let data = mac.pstring(args.long(mac));
    let items = parse_items(&data);
    mac.append_items(m, &items);
    let p = mac.deref(m);
    mac.set_word(p + MENU_WIDTH, 0xFFFF);
    mac.set_word(p + MENU_HEIGHT, 0xFFFF);
    Ok(Answer::Nothing)
}

/// `AppendResMenu(theMenu, theType)` (`$A94D`, `AddResMenu`): the names of
/// every resource of the type, but those beginning with `.` or `%`, sorted,
/// each name as it is -- a desk accessory's leading null and all -- then the
/// menu sized by its `MDEF` [measured: `menus` `menu` 128].
pub fn append_res_menu(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    let kind = macloom_rsrc::OsType(args.long(mac).to_be_bytes());
    let mut names: Vec<Vec<u8>> = [Some(&mac.app), mac.system.as_ref()]
        .into_iter()
        .flatten()
        .flat_map(|fork| fork.resources.iter())
        .filter(|r| r.kind == kind)
        .filter_map(|r| r.name.clone())
        .filter(|n| !n.is_empty() && n[0] != b'.' && n[0] != b'%')
        .collect();
    names.sort();
    names.dedup();
    let items: Vec<Item> = names
        .into_iter()
        .map(|name| Item {
            name,
            enabled: true,
            ..Item::default()
        })
        .collect();
    mac.append_items(m, &items);
    mac.calc_menu_size(m)?;
    Ok(Answer::Nothing)
}

/// `InsertMenu(theMenu, beforeID)` (`$A935`): into the list before the menu
/// `beforeID`, or at the end where there is none; the titles' places worked
/// out again by the `MBDF`.
pub fn insert_menu(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    let before = args.signed(mac);
    insert(mac, m, before)?;
    Ok(Answer::Nothing)
}

/// `InsertMenu`'s work.
fn insert(mac: &mut Mac, m: u32, before: i16) -> Result<(), Stop> {
    let id = mac.word(mac.deref(m)) as i16;
    if before == -1 {
        insert_hier(mac, m, id);
        return Ok(());
    }
    if mac.menu_by_id(id).is_some() {
        return Ok(());
    }
    let list = mac.long(MENU_LIST);
    let last_entry = u32::from(mac.word(mac.deref(list)));
    let at = mac.menu_by_id(before).map_or(last_entry + 6, |(_, at)| at);
    let size = mac.handle_size(list).unwrap_or(12);
    mac.resize_handle(list, size + 6);
    let p = mac.deref(list);
    let tail = mac.bytes(p + at, (size - at) as usize);
    mac.set_bytes(p + at + 6, &tail);
    mac.set_long(p + at, m);
    mac.set_word(p + at + 4, 0);
    mac.set_word(p, (last_entry + 6) as u16);
    mac.call_mbdf(MB_CALC, 0, 0)?;
    Ok(())
}

/// A hierarchical menu (`InsertMenu`'s beforeID -1) put first in the
/// list's hierarchical part, not in the bar -- once: one there already is
/// left, though one in the bar is not looked at [measured: `hiermenus`].
fn insert_hier(mac: &mut Mac, m: u32, id: i16) {
    let (Some(start), None) = (mac.hier_start(), mac.hier_menu_by_id(id)) else {
        return;
    };
    let list = mac.long(MENU_LIST);
    let size = mac.handle_size(list).unwrap_or(12);
    mac.resize_handle(list, size + 6);
    let p = mac.deref(list);
    let at = start + 6;
    let tail = mac.bytes(p + at, (size - at) as usize);
    mac.set_bytes(p + at + 6, &tail);
    mac.set_long(p + at, m);
    mac.set_word(p + at + 4, 0);
    let last_h = mac.word(p + start);
    mac.set_word(p + start, last_h + 6);
}

/// A menu list's handle copied.
fn copy_list(mac: &mut Mac, list: u32) -> Result<u32, Stop> {
    let size = mac.handle_size(list).unwrap_or(12);
    let bytes = mac.bytes(mac.deref(list), size as usize);
    let h = mac
        .new_handle_of(size, false)
        .ok_or_else(|| Stop::Unsupported("menu list: no room".into()))?;
    let p = mac.deref(h);
    mac.set_bytes(p, &bytes);
    Ok(h)
}

/// `GetNewMBar(menuBarID): Handle` (`$A9C0`): the `MBAR` resource's menus,
/// each by `GetMenu`, in a menu list of their own -- made as `InsertMenu`
/// makes the current one, which is left as it was [documented: Inside
/// Macintosh I-354]; nil where there is no such resource.
pub fn get_new_m_bar(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    let Some(mbar) = mac.resource(*b"MBAR", id) else {
        return Ok(Answer::Long(0));
    };
    let p = mac.deref(mbar);
    let count = mac.word(p);
    let ids: Vec<i16> = (0..u32::from(count))
        .map(|i| mac.word(p + 2 + 2 * i) as i16)
        .collect();
    let saved = mac.long(MENU_LIST);
    let list = mac
        .new_handle_of(12, true)
        .ok_or_else(|| Stop::Unsupported("GetNewMBar: no room".into()))?;
    mac.set_long(MENU_LIST, list);
    for menu in ids {
        let m = mac.menu_resource(menu)?;
        if m != 0 {
            insert(mac, m, 0)?;
        }
    }
    mac.set_long(MENU_LIST, saved);
    Ok(Answer::Long(list))
}

/// `GetMenuBar: Handle` (`$A93B`): a copy of the current menu list.
pub fn get_menu_bar(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let list = mac.long(MENU_LIST);
    Ok(Answer::Long(copy_list(mac, list)?))
}

/// `SetMenuBar(menuList)` (`$A93C`): the list copied over the current one,
/// the titles' places worked out again.
pub fn set_menu_bar(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let from = args.long(mac);
    let size = mac.handle_size(from).unwrap_or(12);
    let bytes = mac.bytes(mac.deref(from), size as usize);
    let list = mac.long(MENU_LIST);
    mac.resize_handle(list, size);
    let p = mac.deref(list);
    mac.set_bytes(p, &bytes);
    mac.call_mbdf(MB_CALC, 0, 0)?;
    Ok(Answer::Nothing)
}

/// `DeleteMenu(menuID)` (`$A936`).
pub fn delete_menu(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    if mac.menu_by_id(id).is_none()
        && let (Some(start), Some((_, at))) = (mac.hier_start(), mac.hier_menu_by_id(id))
    {
        // A hierarchical menu's entry taken out [measured: `hiermenus`
        // `deleted`].
        let list = mac.long(MENU_LIST);
        let size = mac.handle_size(list).unwrap_or(12);
        let p = mac.deref(list);
        let tail = mac.bytes(p + at + 6, (size - at - 6) as usize);
        mac.set_bytes(p + at, &tail);
        let last_h = mac.word(p + start);
        mac.set_word(p + start, last_h - 6);
        mac.resize_handle(list, size - 6);
        return Ok(Answer::Nothing);
    }
    if let Some((_, at)) = mac.menu_by_id(id) {
        let list = mac.long(MENU_LIST);
        let size = mac.handle_size(list).unwrap_or(12);
        let p = mac.deref(list);
        let tail = mac.bytes(p + at + 6, (size - at - 6) as usize);
        mac.set_bytes(p + at, &tail);
        let last_entry = mac.word(p);
        mac.set_word(p, last_entry - 6);
        mac.resize_handle(list, size - 6);
        if mac.word(THE_MENU) as i16 == id {
            mac.set_word(THE_MENU, 0);
        }
        mac.call_mbdf(MB_CALC, 0, 0)?;
    }
    Ok(Answer::Nothing)
}

/// `ClearMenuBar` (`$A934`): no menus, in the bar or hierarchical, and
/// `lastRight` at the bar's left margin, 10 [measured: `hiermenus`
/// `cleared`].
pub fn clear_menu_bar(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let list = mac.long(MENU_LIST);
    mac.resize_handle(list, 12);
    let p = mac.deref(list);
    mac.set_bytes(p, &[0; 12]);
    mac.set_word(p + 2, 10);
    mac.set_word(THE_MENU, 0);
    mac.call_mbdf(MB_CALC, 0, 0)?;
    Ok(Answer::Nothing)
}

/// `DrawMenuBar` (`$A937`), by the `MBDF`.
pub fn draw_menu_bar(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    mac.call_mbdf(MB_DRAW, 0, 0)?;
    let id = mac.word(THE_MENU) as i16;
    if let Some((_, at)) = mac.menu_by_id(id) {
        mac.call_mbdf(MB_HILITE, 0, 0x1_0000 | at)?;
    }
    Ok(Answer::Nothing)
}

fn hilite(mac: &mut Mac, id: i16) -> Result<(), Stop> {
    let current = mac.word(THE_MENU) as i16;
    if current == id {
        return Ok(());
    }
    if let Some((_, at)) = mac.menu_by_id(current) {
        mac.call_mbdf(MB_HILITE, 0, at)?;
    }
    mac.set_word(THE_MENU, 0);
    if let Some((_, at)) = mac.menu_by_id(id) {
        mac.call_mbdf(MB_HILITE, 0, 0x1_0000 | at)?;
        mac.set_word(THE_MENU, id as u16);
    }
    Ok(())
}

/// `HiliteMenu(menuID)` (`$A938`): the title highlighted, the one that was
/// not; 0 for none.
pub fn hilite_menu(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    hilite(mac, id)?;
    Ok(Answer::Nothing)
}

/// `MenuKey(ch): LONGINT` (`$A93E`): the menu and item whose key it is,
/// either case, enabled -- its title highlighted -- or 0 [measured: `menus`
/// `key`].
pub fn menu_key(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let ch = (args.word(mac) as u8).to_ascii_uppercase();
    for (m, _) in mac.menus() {
        let p = mac.deref(m);
        let flags = mac.long(p + ENABLE_FLAGS);
        let (items, _) = mac.items(m);
        for (i, &at) in items.iter().enumerate() {
            let n = i + 1;
            let key = mac.byte(p + at + 1 + u32::from(mac.byte(p + at)) + 1);
            if key == 0 || key.to_ascii_uppercase() != ch {
                continue;
            }
            let enabled = flags & 1 != 0 && (n >= 32 || flags & (1 << n) != 0);
            if !enabled {
                continue;
            }
            let id = mac.word(p) as i16;
            hilite(mac, id)?;
            return Ok(Answer::Long((u32::from(id as u16) << 16) | n as u32));
        }
    }
    Ok(Answer::Long(0))
}

fn set_enabled(mac: &mut Mac, args: &mut Args, on: bool) {
    let m = args.long(mac);
    let n = args.word(mac);
    if n < 32 {
        let p = mac.deref(m);
        let flags = mac.long(p + ENABLE_FLAGS);
        let bit = 1 << n;
        mac.set_long(
            p + ENABLE_FLAGS,
            if on { flags | bit } else { flags & !bit },
        );
    }
}

/// `DisableItem(theMenu, item)` (`$A93A`); item 0 the whole menu.
#[allow(clippy::unnecessary_wraps)]
pub fn disable_item(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    set_enabled(mac, args, false);
    Ok(Answer::Nothing)
}

/// `EnableItem(theMenu, item)` (`$A939`).
#[allow(clippy::unnecessary_wraps)]
pub fn enable_item(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    set_enabled(mac, args, true);
    Ok(Answer::Nothing)
}

/// An item's byte after its name: 0 icon, 1 key, 2 mark, 3 style.
fn item_byte(mac: &Mac, m: u32, n: i16, which: u32) -> Option<u32> {
    let at = mac.item(m, n)?;
    Some(at + 1 + u32::from(mac.byte(at)) + which)
}

/// `CheckItem(theMenu, item, checked)` (`$A945`): the mark a check, or
/// none [measured: `menus` `menu` 131].
pub fn check_item(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    let n = args.signed(mac);
    let on = args.boolean(mac);
    if let Some(at) = item_byte(mac, m, n, 2) {
        mac.set_byte(at, if on { CHECK_MARK } else { 0 });
    }
    Ok(Answer::Nothing)
}

/// `DisposeMenu(theMenu)` (`$A932`): the menu's handle given up; the menu
/// bar is not touched, as a program deletes a menu from it first
/// [documented: Inside Macintosh I-352].
pub fn dispose_menu(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    if m != 0 {
        mac.dispose_handle_of(m);
    }
    Ok(Answer::Nothing)
}

/// `GetItemIcon(theMenu, item, VAR iconNum)` (`$A93F`): the item's icon
/// number, nought for none, in the word a Pascal `Byte` is kept in
/// [documented: Inside Macintosh I-360].
pub fn get_item_icon(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    let n = args.signed(mac);
    let out = args.long(mac);
    let icon = item_byte(mac, m, n, 0).map_or(0, |at| mac.byte(at));
    mac.set_word(out, u16::from(icon));
    Ok(Answer::Nothing)
}

/// `GetItemMark(theMenu, item, VAR markChar)` (`$A943`): the item's mark,
/// nought for none, in the word a Pascal `CHAR` is kept in [documented:
/// Inside Macintosh I-359].
pub fn get_item_mark(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    let n = args.signed(mac);
    let out = args.long(mac);
    let mark = item_byte(mac, m, n, 2).map_or(0, |at| mac.byte(at));
    mac.set_word(out, u16::from(mark));
    Ok(Answer::Nothing)
}

/// `SetItemMark(theMenu, item, markChar)` (`$A944`).
pub fn set_item_mark(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    let n = args.signed(mac);
    let mark = args.word(mac) as u8;
    if let Some(at) = item_byte(mac, m, n, 2) {
        mac.set_byte(at, mark);
    }
    Ok(Answer::Nothing)
}

/// `GetItemStyle(theMenu, item, VAR chStyle)` (`$A941`): the item's style
/// in a word's low byte, its high byte nought; for an item not there, the
/// high byte alone cleared, the low left [measured: `itemstyle`].
pub fn get_item_style(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    let n = args.signed(mac);
    let out = args.long(mac);
    mac.set_byte(out, 0);
    if let Some(at) = item_byte(mac, m, n, 3) {
        let style = mac.byte(at);
        mac.set_byte(out + 1, style);
    }
    Ok(Answer::Nothing)
}

/// `SetItemStyle(theMenu, item, chStyle)` (`$A942`).
pub fn set_item_style(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    let n = args.signed(mac);
    let style = args.word(mac) as u8;
    if let Some(at) = item_byte(mac, m, n, 3) {
        mac.set_byte(at, style);
    }
    Ok(Answer::Nothing)
}

/// `CountMItems(theMenu): INTEGER` (`$A950`).
pub fn count_m_items(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    Ok(Answer::Word(mac.items(m).0.len() as u16))
}

/// `GetMenuHandle(menuID): MenuHandle` (`$A949`, `GetMHandle`): of a menu
/// in the bar, else a hierarchical one [measured: `hiermenus` `handle`], or
/// nil.
pub fn get_m_handle(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    let found = mac.menu_by_id(id).or_else(|| mac.hier_menu_by_id(id));
    Ok(Answer::Long(found.map_or(0, |(m, _)| m)))
}

/// `GetMenuItemText(theMenu, item, VAR itemString)` (`$A946`, `GetItem`).
pub fn get_item(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    let n = args.signed(mac);
    let out = args.long(mac);
    let name = mac.item(m, n).map(|at| mac.pstring(at)).unwrap_or_default();
    mac.set_byte(out, name.len() as u8);
    mac.set_bytes(out + 1, &name);
    Ok(Answer::Nothing)
}

/// `CalcMenuSize(theMenu)` (`$A948`).
pub fn calc_menu_size(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    mac.calc_menu_size(m)?;
    Ok(Answer::Nothing)
}

// The MBDF's tracking messages [read out: `MBDF` 0's jump table].
const MB_HIT: u16 = 1;
const MB_SAVE: u16 = 7;
const MB_RESTORE: u16 = 8;
const MB_RECT: u16 = 9;

// The MDEF's.
const M_DRAW: u16 = 0;
const M_CHOOSE: u16 = 1;

const AT_MENU_BOTTOM: u32 = 0xA0C;

impl Mac {
    /// Calls a menu's `MDEF` in the Window Manager's port, clipped to the
    /// menu's rect -- so that a separator's line stops inside the frame the
    /// `MBDF` drew round it [measured: `teachtext-menu`].
    fn call_mdef(
        &mut self,
        m: u32,
        message: u16,
        rect: u32,
        hit: u32,
        item: u32,
    ) -> Result<(), Stop> {
        let proc = self.long(self.deref(m) + MENU_PROC);
        let code = self.deref(proc);
        let wmgr = self.long(macloom_machine::lowmem::WMGR_PORT);
        let saved = self.the_port();
        self.set_the_port(wmgr);
        let clip_h = self.long(wmgr + 28);
        let menu_rect = self.rect(rect);
        self.write_region(clip_h, &crate::quickdraw::region::Region::rect(menu_rect));
        let result = self.call_guest(
            code,
            &[
                Arg::Word(message),
                Arg::Long(m),
                Arg::Long(rect),
                Arg::Long(hit),
                Arg::Long(item),
            ],
            0,
        );
        self.set_the_port(saved);
        result.map(|_| ())
    }

    /// The menu at an offset in the list.
    fn menu_at(&self, index: u32) -> u32 {
        let list = self.deref(self.long(MENU_LIST));
        self.long(list + index)
    }

    /// A menu pulled down: its title highlighted, the bits under it saved
    /// and the menu drawn there by its `MDEF`, from its top.
    fn pull_down(&mut self, index: u32, rect: u32) -> Result<(), Stop> {
        let m = self.menu_at(index);
        let id = self.word(self.deref(m)) as i16;
        hilite(self, id)?;
        let at = self.call_mbdf(MB_RECT, 0, index)?;
        let r = self.rect(at & 0x00FF_FFFF);
        self.set_rect(rect, r);
        self.call_mbdf(MB_SAVE, index as u16, rect)?;
        self.set_word(TOP_MENU_ITEM, r.top as u16);
        self.set_word(AT_MENU_BOTTOM, r.bottom as u16);
        self.call_mdef(m, M_DRAW, rect, 0, rect + 8)
    }
}

/// `MenuSelect(startPt): LONGINT` (`$A93D`): the menus tracked while the
/// button is down, as the ROM tracks them [measured: `menuselect`].
///
/// Each pass asks the `MBDF` what is under the mouse (`mbHit`: a title's
/// offset in the list, or an open menu's; 0 in the bar off the titles; -1
/// elsewhere). A new title closes the menu that was down -- its bits put
/// back -- and pulls its own down; in an open menu, its `MDEF` highlights
/// the item under the mouse (`mChooseMsg`), and no item outside it. Let go
/// on an enabled item, its menu is put away and its title left highlighted,
/// and the answer is the menu's ID and the item; else the menu put away,
/// its title too, and 0. A tick passes each pass, as the ROM's loop takes
/// its time.
pub fn menu_select(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let _start = args.long(mac);
    let scratch = mac
        .scratch_allocate(10)
        .ok_or_else(|| Stop::Unsupported("MenuSelect: no room".into()))?;
    let (rect, item) = (scratch, scratch + 8);
    let mut open: u32 = 0;
    loop {
        let mouse = mac.long(0x830);
        let hit = mac.call_mbdf(MB_HIT, 0, mouse)? as i32;
        if hit >= 0 && hit as u32 != open {
            if open != 0 {
                mac.call_mbdf(MB_RESTORE, 0, 0)?;
                hilite(mac, 0)?;
                open = 0;
            }
            if hit > 0 {
                mac.set_word(item, 0);
                mac.pull_down(hit as u32, rect)?;
                open = hit as u32;
            }
        }
        if open != 0 {
            let m = mac.menu_at(open);
            mac.call_mdef(m, M_CHOOSE, rect, mouse, item)?;
        }
        if !mac.button_down() {
            break;
        }
        mac.idle(1)?;
    }
    let chosen = mac.word(item);
    let answer = if open != 0 && chosen != 0 {
        let id = mac.word(mac.deref(mac.menu_at(open)));
        // The item flashes `MenuFlash` times before the menu goes.
        let flashes = u32::from(mac.word(0xA24));
        mac.idle(flashes * 2)?;
        mac.call_mbdf(MB_RESTORE, 0, 0)?;
        (u32::from(id) << 16) | u32::from(chosen)
    } else {
        if open != 0 {
            mac.call_mbdf(MB_RESTORE, 0, 0)?;
            hilite(mac, 0)?;
        }
        0
    };
    mac.dispose_block(scratch);
    Ok(Answer::Long(answer))
}

/// `GetMenu(resourceID): MenuHandle` (`$A9BF`): the `MENU` resource itself
/// made the menu -- its `menuProc`, the `MDEF`'s ID in the resource, made
/// the `MDEF`'s handle [documented: Inside Macintosh I, "The Menu
/// Manager"] -- and sized; nil where there is no such resource.
pub fn get_menu(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    Ok(Answer::Long(mac.menu_resource(id)?))
}

impl Mac {
    /// `GetMenu`'s work: the menu, or 0.
    fn menu_resource(&mut self, id: i16) -> Result<u32, Stop> {
        get_menu_at(self, id)
    }
}

fn get_menu_at(mac: &mut Mac, id: i16) -> Result<u32, Stop> {
    let Some(m) = mac.resource(*b"MENU", id) else {
        return Ok(0);
    };
    let p = mac.deref(m);
    let mdef_id = mac.word(p + MENU_PROC) as i16;
    let proc = mac.long(p + MENU_PROC);
    // Already made a menu: the resource is loaded once.
    if proc & 0x00FF_0000 == 0 && proc >> 16 == u32::from(mdef_id as u16) {
        let mdef = mac.menu_definition(mdef_id);
        let p = mac.deref(m);
        mac.set_long(p + MENU_PROC, mdef);
        // Sized by its `MDEF` as it is loaded: the resource's own size is
        // 0, which the `MBDF` takes as it is [measured: `teachtext-menu`,
        // its File menu its width and height on the Mac].
        mac.calc_menu_size(m)?;
    }
    Ok(m)
}

/// `SetItem(theMenu, item, itemString)` (`$A947`): the item's name
/// replaced, the rest of the menu moved to fit, its size unknown again.
pub fn set_item(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    let n = args.signed(mac);
    let text = mac.pstring(args.long(mac));
    let Some(at) = mac.item(m, n) else {
        return Ok(Answer::Nothing);
    };
    let p = mac.deref(m);
    let offset = at - p;
    let old = u32::from(mac.byte(at));
    let size = mac.handle_size(m).unwrap_or(0);
    let tail = mac.bytes(at + 1 + old, (size - offset - 1 - old) as usize);
    let new_size = size - old + text.len() as u32;
    mac.resize_handle(m, new_size.max(size));
    let p = mac.deref(m);
    mac.set_byte(p + offset, text.len() as u8);
    mac.set_bytes(p + offset + 1, &text);
    mac.set_bytes(p + offset + 1 + text.len() as u32, &tail);
    mac.resize_handle(m, new_size);
    let p = mac.deref(m);
    mac.set_word(p + MENU_WIDTH, 0xFFFF);
    mac.set_word(p + MENU_HEIGHT, 0xFFFF);
    Ok(Answer::Nothing)
}

/// An item's command character's address: after its name, past its icon.
fn item_key_at(mac: &Mac, m: u32, n: i16) -> Option<u32> {
    let at = mac.item(m, n)?;
    Some(at + 1 + u32::from(mac.byte(at)) + 1)
}

/// `GetItemCmd(theMenu, item, VAR cmdChar)` (`$A84E`): the item's command
/// character [documented: Inside Macintosh V-243].
pub fn get_item_cmd(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    let n = args.signed(mac);
    let at = args.long(mac);
    let c = item_key_at(mac, m, n).map_or(0, |k| mac.byte(k));
    mac.set_word(at, u16::from(c));
    Ok(Answer::Nothing)
}

/// `SetItemCmd(theMenu, item, cmdChar)` (`$A84F`).
pub fn set_item_cmd(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let m = args.long(mac);
    let n = args.signed(mac);
    let c = args.word(mac) as u8;
    if let Some(k) = item_key_at(mac, m, n) {
        mac.set_byte(k, c);
    }
    Ok(Answer::Nothing)
}
