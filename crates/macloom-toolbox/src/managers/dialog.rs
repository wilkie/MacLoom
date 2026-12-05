//! The Dialog Manager: dialogs and alerts made from their `DLOG`, `ALRT`
//! and `DITL` resources, their items drawn -- controls by their `CDEF`s,
//! text by TextEdit, icons by `PlotIcon` -- and `ModalDialog`'s loop
//! [measured: `dialogs`].
//!
//! A dialog is a window record with five fields after it: `items` (the
//! item list, a copy of the `DITL` with each item's handle filled in),
//! `textH` (one TE record for every edit text item, holding the current
//! one's text), `editField` (the current edit item less one, or -1),
//! `editOpen`, and `aDefItem`. An item in the list is its handle (or a
//! user item's procedure), its rect, its type (128 more if disabled), and
//! its data -- a title, a text, a resource ID -- padded to a word.
//!
//! Not yet: the mouse in a dialog (`DialogSelect`'s clicks, `TrackControl`),
//! typing into edit text (`TEKey`), user items' procedures, pictures,
//! `CNTL` items, alert sounds.

use crate::dispatch::{Answer, Args};
use crate::mac::{Arg, Mac, Stop};
use crate::managers::event::Event;
use crate::managers::memory::{LOCKED, PURGEABLE};
use crate::quickdraw::rect::{Point, Rect};
use crate::quickdraw::region::Region;

// A dialog record's fields, after its window's.
const ITEMS: u32 = 156;
const TEXT_H: u32 = 160;
const EDIT_FIELD: u32 = 164;
const EDIT_OPEN: u32 = 166;
const A_DEF_ITEM: u32 = 168;
const DIALOG_SIZE: u32 = 170;

/// `windowKind` of a dialog.
const DIALOG_KIND: u16 = 2;
const WINDOW_KIND: u32 = 108;
const VISIBLE: u32 = 110;

// Item types.
const USER_ITEM: u8 = 0;
const BTN_CTRL: u8 = 4;
const CHK_CTRL: u8 = 5;
const RAD_CTRL: u8 = 6;
const STAT_TEXT: u8 = 8;
const EDIT_TEXT: u8 = 16;
const ICON_ITEM: u8 = 32;
/// A control from a `CNTL` resource, and a picture (`PICT`).
const RES_CTRL: u8 = 7;
const PIC_ITEM: u8 = 64;
const DISABLED: u8 = 128;

// Events.
const UPDATE: u16 = 6;
const ACTIVATE: u16 = 8;
const KEY_DOWN: u16 = 3;
const AUTO_KEY: u16 = 5;
const MOUSE_DOWN: u16 = 1;

/// An item, as the list holds it.
#[derive(Clone, Debug)]
struct Item {
    /// Where its entry starts in the list.
    at: u32,
    handle: u32,
    rect: Rect,
    kind: u8,
    data: Vec<u8>,
}

impl Mac {
    fn is_dialog(&self, w: u32) -> bool {
        w != 0 && (self.word(w + WINDOW_KIND) == DIALOG_KIND || self.dialogs.contains(&w))
    }

    /// A dialog's items, in order.
    fn dialog_items(&self, d: u32) -> Vec<Item> {
        let list = self.deref(self.long(d + ITEMS));
        let count = i32::from(self.word(list) as i16) + 1;
        let mut at = list + 2;
        let mut items = Vec::new();
        for _ in 0..count.max(0) {
            let len = u32::from(self.byte(at + 13));
            items.push(Item {
                at,
                handle: self.long(at),
                rect: self.rect(at + 4),
                kind: self.byte(at + 12),
                data: self.bytes(at + 14, len as usize),
            });
            at += 14 + len + (len & 1);
        }
        items
    }

    fn item_text(&self, item: &Item) -> Vec<u8> {
        let size = self.handle_size(item.handle).unwrap_or(0);
        self.bytes(self.deref(item.handle), size as usize)
    }

    /// A text with `^0` to `^3` replaced by `ParamText`'s strings.
    fn substituted(&self, text: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < text.len() {
            if text[i] == b'^' && i + 1 < text.len() && (b'0'..=b'3').contains(&text[i + 1]) {
                out.extend_from_slice(&self.param_text[usize::from(text[i + 1] - b'0')]);
                i += 2;
            } else {
                out.push(text[i]);
                i += 1;
            }
        }
        out
    }

    /// An item drawn in its dialog, the current port.
    fn draw_item(&mut self, d: u32, n: usize, item: &Item) -> Result<(), Stop> {
        match item.kind & !DISABLED {
            BTN_CTRL | CHK_CTRL | RAD_CTRL => self.draw_control(item.handle)?,
            RES_CTRL if item.handle != 0 => self.draw_control(item.handle)?,
            PIC_ITEM if item.handle != 0 => {
                // Loaded again where it was purged.
                self.load_resource_handle(item.handle)?;
                let size = self.handle_size(item.handle).unwrap_or(0) as usize;
                let pic = self.bytes(self.deref(item.handle), size);
                self.draw_picture(&pic, item.rect)?;
            }
            STAT_TEXT => {
                let text = self.substituted(&self.item_text(item));
                self.text_box(&text, item.rect, 0)?;
            }
            EDIT_TEXT => {
                // A frame three pixels out, then the text; the current one's
                // selection highlighted.
                let mut frame = item.rect;
                frame.inset(-3, -3);
                let outer = Region::rect(frame);
                frame.inset(1, 1);
                self.fill_pattern(&outer.diff(&Region::rect(frame)), [0xFF; 8]);
                let text = self.item_text(item);
                self.text_box(&text, item.rect, 0)?;
                if i32::from(self.word(d + EDIT_FIELD) as i16) == n as i32 {
                    let te = self.long(d + TEXT_H);
                    self.te_highlight(te)?;
                }
            }
            ICON_ITEM => {
                if item.handle != 0 {
                    self.load_resource_handle(item.handle)?;
                }
                self.plot_icon(item.rect, item.handle);
            }
            // A user item: its procedure, if it has one, called as Pascal's
            // `(theWindow, itemNo)` -- Standard File's list and volume name.
            USER_ITEM if item.handle != 0 => {
                self.call_guest(item.handle, &[Arg::Long(d), Arg::Word(n as u16 + 1)], 0)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// `DrawDialog`'s work.
    fn draw_dialog(&mut self, d: u32) -> Result<(), Stop> {
        let saved = self.the_port();
        self.set_the_port(d);
        let items = self.dialog_items(d);
        for (n, item) in items.iter().enumerate() {
            self.draw_item(d, n, item)?;
        }
        // The window's other controls, made by the program with
        // `NewControl`: drawn as `DrawControls` draws them [observed: 500
        // Supreme's Register, its scroll bar].
        for c in self.controls(d).into_iter().rev() {
            if !items.iter().any(|i| i.handle == c) {
                self.draw_control(c)?;
            }
        }
        if let Some(alert) = self.alert_extras.get(&d).copied() {
            self.draw_alert_extras(d, alert);
        }
        self.set_the_port(saved);
        Ok(())
    }

    /// An icon's 32 by 32 bits copied into a rect of the current port.
    pub(crate) fn plot_icon(&mut self, r: Rect, h: u32) {
        if h == 0 {
            return;
        }
        let Some(bits) = self.scratch_allocate(14) else {
            return;
        };
        self.set_long(bits, self.deref(h));
        self.set_word(bits + 4, 4);
        self.set_rect(bits + 6, Rect::new(0, 0, 32, 32));
        let port = self.the_port();
        self.copy_bits_at(bits, port + 2, Rect::new(0, 0, 32, 32), r, 0, 0);
        self.dispose_block(bits);
    }

    /// A dialog made from a `DITL`, in a window already made.
    fn fill_items(&mut self, d: u32, ditl: i16) -> Result<(), Stop> {
        let source = self
            .resource(*b"DITL", ditl)
            .ok_or_else(|| Stop::Unsupported(format!("no DITL {ditl}")))?;
        let size = self.handle_size(source).unwrap_or(0);
        let bytes = self.bytes(self.deref(source), size as usize);
        let list = self
            .new_handle_of(size, false)
            .ok_or_else(|| Stop::Unsupported("dialog: no room for its items".into()))?;
        let block = self.deref(list);
        self.set_bytes(block, &bytes);
        self.fill_items_from(d, list)
    }

    /// A dialog's items, from an item list in a handle, which it keeps.
    fn fill_items_from(&mut self, d: u32, list: u32) -> Result<(), Stop> {
        self.set_long(d + ITEMS, list);
        let saved = self.the_port();
        self.set_the_port(d);
        // In the dialog's port rect, until an edit item has it [measured:
        // `dlgte` `statics:new`].
        let port_rect = self.rect(d + 16);
        let te = self.te_new(port_rect, port_rect)?;
        self.set_long(d + TEXT_H, te);
        // Its own text given up at once, the handle left in the record
        // until an edit item's takes its place (the ROM, $414B2E-$414B32)
        // [observed: the Mac's heap under Disk Copy, no empty handle by
        // each dialog's record].
        let own_text = self.long(self.deref(te) + 62);
        self.dispose_handle_of(own_text);
        self.set_word(d + EDIT_FIELD, 0xFFFF);
        self.set_word(d + EDIT_OPEN, 0);
        self.set_word(d + A_DEF_ITEM, 1);
        // Each item's handle put in the list where the list is now: making
        // one may move it (a program's `CheckLoad` loading a resource
        // through the heap) [observed: the Anubis installer's picture].
        let base = self.deref(list);
        for item in self.dialog_items(d) {
            let handle = match item.kind & !DISABLED {
                BTN_CTRL | CHK_CTRL | RAD_CTRL => {
                    let proc_id = i16::from(item.kind & !DISABLED) - 4;
                    // Visible, though the dialog is not yet: drawing into a
                    // hidden window is clipped away [measured:
                    // `teachtext-open`, Standard File's buttons].
                    self.make_control(d, item.rect, &item.data, true, [0, 0, 1], proc_id, 0)?
                }
                STAT_TEXT | EDIT_TEXT => {
                    let h = self
                        .new_handle_of(item.data.len() as u32, false)
                        .ok_or_else(|| Stop::Unsupported("dialog: no room for a text".into()))?;
                    let block = self.deref(h);
                    self.set_bytes(block, &item.data);
                    h
                }
                ICON_ITEM if item.data.len() >= 2 => {
                    let id = i16::from_be_bytes([item.data[0], item.data[1]]);
                    self.resource(*b"ICON", id).unwrap_or(0)
                }
                PIC_ITEM if item.data.len() >= 2 => {
                    let id = i16::from_be_bytes([item.data[0], item.data[1]]);
                    self.resource(*b"PICT", id).unwrap_or(0)
                }
                // From its `CNTL`: its value, limits, definition, reference
                // and title, visible as the others; its size the `CNTL`'s,
                // moved to the item's top left -- `GetNewControl`, then
                // `MoveControl` [measured: `dlgcntl`; read out: $41518E; observed:
                // the Adobe Frame installer's scroll bar, 16 wide in an item
                // 17 wide; documented: Inside Macintosh I-405].
                RES_CTRL if item.data.len() >= 2 => {
                    let id = i16::from_be_bytes([item.data[0], item.data[1]]);
                    match self.resource(*b"CNTL", id) {
                        Some(c) => {
                            let p = self.deref(c);
                            let own = self.rect(p);
                            let rect = Rect {
                                top: item.rect.top,
                                left: item.rect.left,
                                bottom: item.rect.top + (own.bottom - own.top),
                                right: item.rect.left + (own.right - own.left),
                            };
                            let value = self.word(p + 8) as i16;
                            let max = self.word(p + 12) as i16;
                            let min = self.word(p + 14) as i16;
                            let proc_id = self.word(p + 16) as i16;
                            let ref_con = self.long(p + 18);
                            let title = self.pstring(p + 22);
                            self.make_control(
                                d,
                                rect,
                                &title,
                                true,
                                [value, min, max],
                                proc_id,
                                ref_con,
                            )?
                        }
                        None => 0,
                    }
                }
                _ => 0,
            };
            let at = self.deref(list) + (item.at - base);
            self.set_long(at, handle);
        }
        // The record holds the first edit item's text, from the start
        // [measured: `dlgte` `new`].
        if let Some(item) = self
            .dialog_items(d)
            .into_iter()
            .find(|i| i.kind & !DISABLED == EDIT_TEXT && i.handle != 0)
        {
            self.te_attach(te, item.handle, item.rect)?;
        }
        self.set_the_port(saved);
        Ok(())
    }

    /// A dialog's edit item made current, its text in the TE record, and
    /// a range of it selected.
    fn select_edit(&mut self, d: u32, n: usize, start: i32, end: i32) -> Result<(), Stop> {
        let items = self.dialog_items(d);
        let Some(item) = items.get(n) else {
            return Ok(());
        };
        let te = self.long(d + TEXT_H);
        self.set_word(d + EDIT_FIELD, n as u16);
        let saved = self.the_port();
        self.set_the_port(d);
        // The item's own handle, as the dialog was made with its first
        // [measured: `dlgte` `sel3`].
        self.te_attach(te, item.handle, item.rect)?;
        self.te_set_select(te, start, end);
        self.set_the_port(saved);
        Ok(())
    }

    /// The alert's icon and the outline round its default button.
    fn draw_alert_extras(&mut self, d: u32, (icon, bold): (i16, usize)) {
        if icon >= 0 {
            let h = self.resource(*b"ICON", icon).unwrap_or(0);
            self.plot_icon(Rect::new(20, 10, 52, 42), h);
        }
        if let Some(item) = self.dialog_items(d).get(bold) {
            // A round rect three pixels thick, four out [inferred: as
            // Inside Macintosh draws it; the `alert` screen agrees].
            let mut r = item.rect;
            r.inset(-4, -4);
            let outer = crate::quickdraw::shapes::round_rect(r, 16, 16);
            r.inset(3, 3);
            let inner = crate::quickdraw::shapes::round_rect(r, 10, 10);
            self.fill_pattern(&outer.diff(&inner), [0xFF; 8]);
        }
    }

    /// `ModalDialog`'s loop: each event offered to the filter, if there is
    /// one, then handled as `DialogSelect` does -- updates drawn, Return or
    /// Enter the default item -- until an item is hit.
    fn modal_dialog(&mut self, filter: u32) -> Result<i16, Stop> {
        let d = self
            .windows()
            .into_iter()
            .find(|&w| self.is_dialog(w))
            .unwrap_or(0);
        if d == 0 {
            return Err(Stop::Unsupported("ModalDialog: no dialog".into()));
        }
        let scratch = self
            .scratch_allocate(18)
            .ok_or_else(|| Stop::Unsupported("ModalDialog: no room".into()))?;
        let mut idle = 0;
        let hit = loop {
            // The ROM's mask, $017F: null, mouse, key, auto-key, update and
            // activate events -- never a disk's or the program's own
            // (`app1Evt` to `app4Evt`), which wait in the queue [read out:
            // the Plus ROM, $414BF4; observed: Black Night's posted event,
            // which its filter would act on].
            //
            // `SystemTask` and `GetNextEvent` go through the trap table, as
            // the ROM calls them: a program's patch runs [read out: $414BDA;
            // observed: Fetch's busy cursor, whose `GetNextEvent` patch
            // keeps the watch away].
            if let Some(patch) = self.trap_patch(0xA9B4) {
                self.call_guest(patch, &[], 0)?;
            }
            let e = if let Some(patch) = self.trap_patch(0xA970) {
                self.call_guest(patch, &[Arg::Word(0x017F), Arg::Long(scratch)], 2)?;
                self.read_event(scratch)
            } else {
                let (_, e) = self.take_event(0x017F)?;
                self.store_event(scratch, &e);
                e
            };
            if filter != 0 {
                self.set_word(scratch + 16, 0);
                // The room for the filter's answer is not cleared: it holds
                // the low word of the front window, which the ROM fetched
                // into the same place just before. A filter that leaves it
                // alone answers by that word's high byte [read out: the
                // Plus ROM, $414BE0-$414C18; observed: YellowView's filter,
                // whose System 7 `DialogDispatch` calls (`FixMul` here) put
                // its own answer elsewhere, its alert gone at once on the
                // Mac].
                let front = self.front_window();
                let result = self.call_guest_from(
                    filter,
                    &[Arg::Long(d), Arg::Long(scratch), Arg::Long(scratch + 16)],
                    2,
                    front & 0xFFFF,
                )?;
                if result >> 8 != 0 {
                    break self.word(scratch + 16) as i16;
                }
            }
            match e.what {
                UPDATE if e.message == d => {
                    self.begin_update_at(d);
                    self.draw_dialog(d)?;
                    self.end_update_at(d);
                }
                KEY_DOWN | AUTO_KEY => {
                    let c = e.message as u8;
                    if c == b'\r' || c == 3 {
                        break self.word(d + A_DEF_ITEM) as i16;
                    }
                    if let Some(item) = self.dialog_key(d, c)? {
                        break item;
                    }
                }
                MOUSE_DOWN => {
                    if let Some(item) = self.dialog_click(d, e.v, e.h)? {
                        break item;
                    }
                }
                // A null event, or one the dialog does not take -- an
                // update for a window behind it, which `GetNextEvent` gives
                // again and again until it is drawn: the loop takes its time,
                // as the ROM's does, a tick (BattleMac's window behind its
                // first dialog).
                _ => {
                    self.idle(1)?;
                    idle += 1;
                    if idle > 1000 {
                        return Err(Stop::Unsupported(
                            "ModalDialog waits for input MacLoom has not yet given".into(),
                        ));
                    }
                }
            }
        };
        self.dispose_block(scratch);
        Ok(hit)
    }

    /// A click in a dialog, as `DialogSelect` takes one [measured:
    /// `dialogclick`]: the first enabled item under it -- a control tracked
    /// (`TrackControl`), and hit only if let go in it; an edit item made
    /// current, the caret where TextEdit puts a click; any other, hit.
    fn dialog_click(&mut self, d: u32, gv: i16, gh: i16) -> Result<Option<i16>, Stop> {
        let content = self.region(self.long(d + 118));
        if !content.contains(Point { v: gv, h: gh }) {
            return Ok(None);
        }
        let bounds = self.rect(d + 8);
        let (v, h) = (gv + bounds.top, gh + bounds.left);
        let items = self.dialog_items(d);
        let Some((n, item)) = items.iter().enumerate().find(|(_, i)| {
            i.kind & DISABLED == 0
                && v >= i.rect.top
                && v < i.rect.bottom
                && h >= i.rect.left
                && h < i.rect.right
        }) else {
            while self.button_down() {
                self.idle(1)?;
            }
            return Ok(None);
        };
        let number = n as i16 + 1;
        match item.kind {
            BTN_CTRL | CHK_CTRL | RAD_CTRL => {
                let saved = self.the_port();
                self.set_the_port(d);
                let part = self.track(item.handle, v, h, 0)?;
                self.set_the_port(saved);
                Ok((part != 0).then_some(number))
            }
            EDIT_TEXT => {
                while self.button_down() {
                    self.idle(1)?;
                }
                let te = self.long(d + TEXT_H);
                let old = self.word(d + EDIT_FIELD) as i16;
                if old != n as i16 {
                    self.select_edit(d, n, 0, 0)?;
                    if old >= 0 {
                        self.redraw_item(d, old as usize)?;
                    }
                }
                let offset = self.te_offset_at(te, v, h)?;
                self.te_set_select(te, offset, offset);
                self.redraw_item(d, n)?;
                Ok(Some(number))
            }
            _ => {
                while self.button_down() {
                    self.idle(1)?;
                }
                Ok(Some(number))
            }
        }
    }

    /// A key in a dialog, as `DialogSelect` takes one [measured:
    /// `dialogclick`]: Tab makes the next edit item current, all of it
    /// selected, and hits it; any other key goes into the current edit item
    /// as `TEKey` puts it -- replacing the selection, Backspace taking it or
    /// the character before -- and hits it.
    fn dialog_key(&mut self, d: u32, c: u8) -> Result<Option<i16>, Stop> {
        let current = self.word(d + EDIT_FIELD) as i16;
        let items = self.dialog_items(d);
        let edits: Vec<usize> = (0..items.len())
            .filter(|&i| items[i].kind & !DISABLED == EDIT_TEXT)
            .collect();
        if c == b'\t' {
            let Some(&next) = edits
                .iter()
                .find(|&&i| i as i16 > current)
                .or_else(|| edits.first())
            else {
                return Ok(None);
            };
            self.sel_i_text(d, next, 0, 32767)?;
            return Ok(Some(next as i16 + 1));
        }
        if current < 0 {
            return Ok(None);
        }
        let n = current as usize;
        let te = self.long(d + TEXT_H);
        let mut text = self.te_text(te);
        let t = self.deref(te);
        let (start, end) = (
            usize::from(self.word(t + 32)),
            usize::from(self.word(t + 34)),
        );
        let caret = if c == 8 {
            if start < end {
                text.drain(start..end);
                start
            } else if start > 0 {
                text.remove(start - 1);
                start - 1
            } else {
                0
            }
        } else {
            text.splice(start..end, [c]);
            start + 1
        };
        let saved = self.the_port();
        self.set_the_port(d);
        self.te_set_text(te, &text)?;
        self.set_the_port(saved);
        self.te_set_select(te, caret as i32, caret as i32);
        let handle = items[n].handle;
        self.resize_handle(handle, text.len() as u32);
        let block = self.deref(handle);
        self.set_bytes(block, &text);
        self.redraw_item(d, n)?;
        Ok(Some(current + 1))
    }

    /// An item drawn again in its dialog, if the dialog is visible.
    fn redraw_item(&mut self, d: u32, n: usize) -> Result<(), Stop> {
        if self.byte(d + VISIBLE) == 0 {
            return Ok(());
        }
        let items = self.dialog_items(d);
        let saved = self.the_port();
        self.set_the_port(d);
        let result = self.draw_item(d, n, &items[n]);
        self.set_the_port(saved);
        result
    }

    /// `SelIText`'s work: the item made current and selected, and drawn
    /// again -- the one that was current too [measured: `dialogclick`
    /// `screen`].
    fn sel_i_text(&mut self, d: u32, n: usize, start: i32, end: i32) -> Result<(), Stop> {
        let old = self.word(d + EDIT_FIELD) as i16;
        self.select_edit(d, n, start, end)?;
        if old >= 0 && old as usize != n {
            self.redraw_item(d, old as usize)?;
        }
        self.redraw_item(d, n)
    }

    fn store_event(&mut self, at: u32, e: &Event) {
        self.set_word(at, e.what);
        self.set_long(at + 2, e.message);
        self.set_long(at + 6, e.when);
        self.set_word(at + 10, e.v as u16);
        self.set_word(at + 12, e.h as u16);
        self.set_word(at + 14, e.modifiers);
    }

    /// `DisposDialog`'s work: its TE record, its texts and its list given
    /// up, and its window.
    fn dispose_dialog(&mut self, d: u32, free: bool) -> Result<(), Stop> {
        self.dialogs.remove(&d);
        for item in self.dialog_items(d) {
            if matches!(item.kind & !DISABLED, STAT_TEXT | EDIT_TEXT) {
                self.dispose_handle_of(item.handle);
            }
        }
        // The record alone, not its text: an item's, or the one given up
        // when the dialog was made (`CloseDialog`, $414CB4-$414CBE).
        let te = self.long(d + TEXT_H);
        for h in [te, self.long(d + ITEMS)] {
            self.dispose_handle_of(h);
        }
        self.alert_extras.remove(&d);
        self.dispose_window_at(d, free)
    }
}

/// `GetNewDialog(dialogID, dStorage, behind): DialogPtr` (`$A97C`): the
/// window as its `DLOG` describes it, `windowKind` 2; its items from the
/// `DITL`; no edit item current (-1); the default item 1 [measured:
/// `dialogs` `dlg` `new`].
pub fn get_new_dialog(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    let storage = args.long(mac);
    let behind = args.long(mac);
    let dlog = mac
        .resource(*b"DLOG", id)
        .ok_or_else(|| Stop::Unsupported(format!("GetNewDialog: no DLOG {id}")))?;
    let p = mac.deref(dlog);
    let bounds = mac.rect(p);
    let proc_id = mac.word(p + 8) as i16;
    let visible = mac.byte(p + 10) != 0;
    let go_away = mac.byte(p + 12) != 0;
    let ref_con = mac.long(p + 14);
    let ditl = mac.word(p + 18) as i16;
    let title = mac.pstring(p + 20);
    let d = new_dialog(
        mac, storage, bounds, &title, visible, proc_id, behind, go_away, ref_con,
    )?;
    mac.fill_items(d, ditl)?;
    Ok(Answer::Long(d))
}

/// `NewDialog(dStorage, boundsRect, title, visible, procID, behind,
/// goAwayFlag, refCon, items): DialogPtr` (`$A97D`): as `GetNewDialog`, its
/// window's fields given, and its item list the handle given -- kept, not
/// copied [documented: Inside Macintosh I-412].
pub fn new_dialog_trap(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let storage = args.long(mac);
    let bounds = mac.rect(args.long(mac));
    let title_at = args.long(mac);
    let title = if title_at == 0 {
        Vec::new()
    } else {
        mac.pstring(title_at)
    };
    let visible = args.boolean(mac);
    let proc_id = args.signed(mac);
    let behind = args.long(mac);
    let go_away = args.boolean(mac);
    let ref_con = args.long(mac);
    let items = args.long(mac);
    let d = new_dialog(
        mac, storage, bounds, &title, visible, proc_id, behind, go_away, ref_con,
    )?;
    mac.fill_items_from(d, items)?;
    Ok(Answer::Long(d))
}

#[allow(clippy::too_many_arguments)]
fn new_dialog(
    mac: &mut Mac,
    storage: u32,
    bounds: Rect,
    title: &[u8],
    visible: bool,
    proc_id: i16,
    behind: u32,
    go_away: bool,
    ref_con: u32,
) -> Result<u32, Stop> {
    let storage = if storage == 0 {
        mac.allocate(DIALOG_SIZE, true)
            .ok_or_else(|| Stop::Unsupported("dialog: no room".into()))?
    } else {
        storage
    };
    let d = mac.make_window(
        storage, bounds, title, visible, proc_id, behind, go_away, ref_con,
    )?;
    mac.set_word(d + WINDOW_KIND, DIALOG_KIND);
    mac.dialogs.insert(d);
    // Its port's font `DlgFont`'s [measured: the Chooser sets it to the
    // application font around its `GetNewDialog`, and its text is Geneva,
    // `teachtext-da-chooser`].
    let font = mac.word(DLG_FONT);
    mac.set_word(d + TX_FONT, font);
    Ok(d)
}

/// `DrawDialog(theDialog)` (`$A981`): every item, in order.
pub fn draw_dialog(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let d = args.long(mac);
    mac.draw_dialog(d)?;
    Ok(Answer::Nothing)
}

/// `UpdtDialog(theDialog, updateRgn)` (`$A978`): the controls the region
/// meets drawn (`UpdtControl`), then every other item whose rect, four
/// pixels out, meets it -- text, icon, picture, a user item's procedure --
/// in the dialog's port, not clipped to the region [read out: the Plus
/// ROM's, $414C80 and its item walk at $4151BE; measured: `updtdialog`].
pub fn update_dialog(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let d = args.long(mac);
    let rgn = mac.region(args.long(mac));
    let saved = mac.the_port();
    mac.set_the_port(d);
    for c in mac.controls(d).into_iter().rev() {
        let r = mac.rect(mac.deref(c) + 8);
        if rgn.touches(r) {
            mac.draw_control(c)?;
        }
    }
    let items = mac.dialog_items(d);
    for (n, item) in items.iter().enumerate() {
        if item.kind & BTN_CTRL != 0 {
            continue;
        }
        let mut r = item.rect;
        r.inset(-4, -4);
        if rgn.touches(r) {
            mac.draw_item(d, n, item)?;
        }
    }
    // An alert's icon, an item of its own on the Mac's, so [observed:
    // Adobe FrameReader's installer, its stop icon drawn again].
    if let Some((icon, _)) = mac.alert_extras.get(&d).copied()
        && icon >= 0
        && rgn.touches(Rect::new(16, 6, 56, 46))
    {
        let h = mac.resource(*b"ICON", icon).unwrap_or(0);
        mac.plot_icon(Rect::new(20, 10, 52, 42), h);
    }
    mac.set_the_port(saved);
    Ok(Answer::Nothing)
}

/// `DisposDialog(theDialog)` (`$A983`).
pub fn dispose_dialog(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let d = args.long(mac);
    mac.dispose_dialog(d, true)?;
    Ok(Answer::Nothing)
}

/// `CloseDialog(theDialog)` (`$A982`): as `DisposDialog`, the record kept.
pub fn close_dialog(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let d = args.long(mac);
    mac.dispose_dialog(d, false)?;
    Ok(Answer::Nothing)
}

/// `ParamText(param0, param1, param2, param3)` (`$A98B`): the texts `^0`
/// to `^3` stand for in static text [measured: `dialogs`, every screen].
/// Each is kept as a string's handle in `DAStrings`, where programs read
/// them [documented: Inside Macintosh I-421; observed: Apple's Campus
/// Installer puts ^0 in its own texts from there]. As the ROM does it
/// ($414E0E), from the last to the first: a nil text leaves its handle as
/// it was; any other disposes of the handle there and makes a new one. A
/// program that never called `InitDialogs` has -1 there, as the System
/// left it, and its `DisposHandle` is an address error [observed: Apple's
/// Patch Bay].
pub fn param_text(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let texts: Vec<u32> = (0..4).map(|_| args.long(mac)).collect();
    for i in (0..4).rev() {
        let at = texts[i];
        if at == 0 {
            continue;
        }
        let text = mac.pstring(at);
        let slot = DA_STRINGS + 4 * i as u32;
        let old = mac.long(slot);
        if old != 0 {
            if old & 1 != 0 {
                return Err(mac.system_error(2));
            }
            mac.dispose_handle_of(old);
        }
        let h = mac.new_handle_of(text.len() as u32 + 1, false).unwrap_or(0);
        mac.set_long(slot, h);
        if h != 0 {
            let p = mac.deref(h);
            mac.set_byte(p, text.len() as u8);
            mac.set_bytes(p + 1, &text);
        }
        mac.param_text[i] = text;
    }
    Ok(Answer::Nothing)
}

/// `DAStrings`: `ParamText`'s four strings, as handles.
const DA_STRINGS: u32 = 0xAA0;

/// `GetDItem(theDialog, itemNo, VAR itemType, VAR item, VAR box)`
/// (`$A98D`) [measured: `dialogs` `item`].
pub fn get_d_item(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let d = args.long(mac);
    let n = args.signed(mac);
    let (kind_at, handle_at, rect_at) = (args.long(mac), args.long(mac), args.long(mac));
    if let Some(item) = usize::try_from(n - 1)
        .ok()
        .and_then(|i| mac.dialog_items(d).get(i).cloned())
    {
        mac.set_word(kind_at, u16::from(item.kind));
        mac.set_long(handle_at, item.handle);
        mac.set_rect(rect_at, item.rect);
    }
    Ok(Answer::Nothing)
}

/// `FindDItem(theDialog, thePt): INTEGER` (`$A984`): the first item, in
/// the list's order, whose rectangle holds the point -- its top and left
/// edges in, its bottom and right out, a disabled item as any other -- as
/// its number less one; -1 where none does, a hidden item (moved off by
/// `HideDItem`) and an empty rectangle never [documented: Inside Macintosh
/// IV-60; measured: `finditem`, 36 of 36].
pub fn find_d_item(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let d = args.long(mac);
    let pt = args.long(mac);
    let pt = Point {
        v: (pt >> 16) as i16,
        h: pt as i16,
    };
    let found = mac
        .dialog_items(d)
        .iter()
        .position(|item| item.rect.contains(pt))
        .map_or(-1, |i| i as i16);
    Ok(Answer::Word(found as u16))
}

/// `SetDItem(theDialog, itemNo, itemType, item, box)` (`$A98E`).
pub fn set_d_item(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let d = args.long(mac);
    let n = args.signed(mac);
    let kind = args.word(mac) as u8;
    let handle = args.long(mac);
    let rect = mac.rect(args.long(mac));
    if let Some(item) = usize::try_from(n - 1)
        .ok()
        .and_then(|i| mac.dialog_items(d).get(i).cloned())
    {
        mac.set_long(item.at, handle);
        mac.set_rect(item.at + 4, rect);
        mac.set_byte(item.at + 12, kind);
    }
    Ok(Answer::Nothing)
}

/// `GetIText(item, VAR text)` (`$A990`).
pub fn get_i_text(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let out = args.long(mac);
    let size = mac.handle_size(h).unwrap_or(0).min(255);
    let text = mac.bytes(mac.deref(h), size as usize);
    mac.set_byte(out, text.len() as u8);
    mac.set_bytes(out + 1, &text);
    Ok(Answer::Nothing)
}

/// `SetIText(item, text)` (`$A98F`): the text set, and the item drawn
/// again where it is in a visible dialog [measured: `dialogs` `settext`].
pub fn set_i_text(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let text = mac.pstring(args.long(mac));
    mac.resize_handle(h, text.len() as u32);
    let block = mac.deref(h);
    mac.set_bytes(block, &text);
    // The dialog record's text, where it is this one [measured: `dlgte`
    // `set3`, its length 13].
    let dialogs: Vec<u32> = mac
        .windows()
        .into_iter()
        .filter(|&w| mac.is_dialog(w))
        .collect();
    for d in dialogs {
        let te = mac.long(d + TEXT_H);
        if te != 0 {
            let saved = mac.the_port();
            mac.set_the_port(d);
            mac.te_text_changed(te, h)?;
            mac.set_the_port(saved);
        }
    }
    for d in mac.windows().into_iter().filter(|&w| mac.is_dialog(w)) {
        let items = mac.dialog_items(d);
        if let Some(n) = items.iter().position(|i| i.handle == h) {
            if mac.byte(d + VISIBLE) != 0 {
                let saved = mac.the_port();
                mac.set_the_port(d);
                mac.draw_item(d, n, &items[n])?;
                mac.set_the_port(saved);
            }
            break;
        }
    }
    Ok(Answer::Nothing)
}

/// `SelIText(theDialog, itemNo, strtSel, endSel)` (`$A97E`): the edit item
/// made current, the range selected, held to its text [measured: `dialogs`
/// `dlg` `drawn`: 0 to 32767 of "Edit me" is 0 to 7].
pub fn sel_i_text(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let d = args.long(mac);
    let n = args.signed(mac);
    let (start, end) = (args.signed(mac), args.signed(mac));
    if n >= 1 {
        mac.sel_i_text(d, (n - 1) as usize, i32::from(start), i32::from(end))?;
    }
    Ok(Answer::Nothing)
}

/// `ModalDialog(filterProc, VAR itemHit)` (`$A991`) [measured: `dialogs`
/// `events`: the filter is given the activate, the update, then a null].
pub fn modal_dialog(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let filter = args.long(mac);
    let out = args.long(mac);
    let hit = mac.modal_dialog(filter)?;
    mac.set_word(out, hit as u16);
    Ok(Answer::Nothing)
}

/// `IsDialogEvent(theEvent): Boolean` (`$A97F`): whether the event is a
/// dialog's -- an activate or update of one; a press in the front window's
/// content where it is a dialog; any other while a dialog is in front
/// [documented: Inside Macintosh I-416].
pub fn is_dialog_event(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let e = mac.read_event(args.long(mac));
    let front = mac
        .windows()
        .into_iter()
        .find(|&w| mac.byte(w + 110) != 0)
        .unwrap_or(0);
    let yes = match e.what {
        UPDATE | ACTIVATE => mac.is_dialog(e.message),
        MOUSE_DOWN => {
            mac.is_dialog(front)
                && mac
                    .region(mac.long(front + 118))
                    .contains(Point { v: e.v, h: e.h })
        }
        _ => mac.is_dialog(front),
    };
    Ok(Answer::Boolean(yes))
}

/// `DialogSelect(theEvent, VAR theDialog, VAR itemHit): Boolean` (`$A980`):
/// a modeless dialog's event handled -- its update drawn; a press in the
/// front dialog, or a key, as `ModalDialog` handles them -- and whether an
/// item was hit, which [documented: Inside Macintosh I-417].
///
/// Not yet: an activate event's edit text made active or not, and the
/// caret blinked on a null event.
pub fn dialog_select(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let at = args.long(mac);
    let dialog_out = args.long(mac);
    let item_out = args.long(mac);
    let e = mac.read_event(at);
    let front = mac
        .windows()
        .into_iter()
        .find(|&w| mac.byte(w + 110) != 0)
        .unwrap_or(0);
    let hit = match e.what {
        UPDATE if mac.is_dialog(e.message) => {
            let d = e.message;
            mac.begin_update_at(d);
            mac.draw_dialog(d)?;
            mac.end_update_at(d);
            None
        }
        MOUSE_DOWN if mac.is_dialog(front) => {
            mac.dialog_click(front, e.v, e.h)?.map(|i| (front, i))
        }
        KEY_DOWN | AUTO_KEY if mac.is_dialog(front) => {
            mac.dialog_key(front, e.message as u8)?.map(|i| (front, i))
        }
        _ => None,
    };
    match hit {
        Some((d, item)) => {
            mac.set_long(dialog_out, d);
            mac.set_word(item_out, item as u16);
            Ok(Answer::Boolean(true))
        }
        None => Ok(Answer::Boolean(false)),
    }
}

/// `DlgFont`: the font new dialogs' ports are given.
const DLG_FONT: u32 = 0xAFA;
/// A port's `txFont`.
const TX_FONT: u32 = 68;
/// `ResumeProc`.
const RESUME_PROC: u32 = 0xA8C;

/// `InitDialogs(resumeProc)` (`$A97B`): `ResumeProc` kept, `DlgFont` the
/// system font, the parameter texts empty [documented: Inside Macintosh
/// I-411].
pub fn init_dialogs(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let resume = args.long(mac);
    mac.set_long(RESUME_PROC, resume);
    // As the ROM's ($4148B6): `ACount` nought, `ANumber`'s high byte $FF,
    // the four `DAStrings` nil, `DlgFont` nought.
    mac.set_word(A_COUNT, 0);
    mac.set_byte(A_NUMBER, 0xFF);
    mac.set_long(DA_BEEPER, SYSTEM_BEEPER);
    for i in 0..4 {
        mac.set_long(DA_STRINGS + 4 * i, 0);
    }
    mac.set_word(DLG_FONT, 0);
    for t in &mut mac.param_text {
        t.clear();
    }
    Ok(Answer::Nothing)
}

// Low memory: the alert last shown, and how many times in a row.
const A_NUMBER: u32 = 0xA98;
const A_COUNT: u32 = 0xA9A;

/// An alert: `ALRT` `id` shown at its stage, its icon (or none, -1), its
/// default item outlined, `ModalDialog` until an item is hit.
fn alert(mac: &mut Mac, args: &mut Args, icon: i16) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    let filter = args.long(mac);
    let alrt = mac
        .resource(*b"ALRT", id)
        .ok_or_else(|| Stop::Unsupported(format!("Alert: no ALRT {id}")))?;
    let p = mac.deref(alrt);
    let bounds = mac.rect(p);
    let ditl = mac.word(p + 8) as i16;
    let stages = mac.word(p + 10);
    // As the ROM's ($414976): the stage `ACount` names, nought for an
    // alert other than the last; its sound, through `DABeeper`, whether
    // or not a box is drawn; and after, `ACount` one more, to 3. With no
    // box the answer is -1 (`MinusOne`'s word) [read out; documented:
    // Inside Macintosh I-419].
    let mut count = mac.word(A_COUNT);
    if mac.word(A_NUMBER) as i16 != id {
        mac.set_word(A_NUMBER, id as u16);
        count = 0;
    }
    mac.set_word(A_COUNT, count);
    let stage = (stages >> (4 * count.min(3))) & 0xF;
    let bold = usize::from(stage & 8 != 0);
    mac.alert_sound(stage & 3)?;
    let next = (count + 1).min(3);
    if stage & 4 == 0 {
        mac.set_word(A_COUNT, next);
        return Ok(Answer::Word(0xFFFF));
    }
    let d = new_dialog(mac, 0, bounds, b"", true, 1, 0xFFFF_FFFF, false, 0)?;
    mac.fill_items(d, ditl)?;
    mac.set_word(d + A_DEF_ITEM, bold as u16 + 1);
    mac.alert_extras.insert(d, (icon, bold));
    // The count goes up as the box is drawn, before the dialog waits.
    mac.set_word(A_COUNT, next);
    let hit = mac.modal_dialog(filter)?;
    mac.dispose_dialog(d, true)?;
    Ok(Answer::Word(hit as u16))
}

/// The System's alert sound procedure, in ROM: what `InitDialogs` puts in
/// `DABeeper` [measured: `lowmem` `toolbox`, $004148E0].
const SYSTEM_BEEPER: u32 = 0x0041_48E0;

impl Mac {
    /// An alert's sound, `n` of 0 to 3, through `DABeeper`: the System's
    /// procedure beeps `n` times, `SysBeep(3)` then `Delay(6)` each [read
    /// out: the Plus ROM, $4148E0]; a program's own (`ErrorSound`) is
    /// called with it; nil, none.
    fn alert_sound(&mut self, n: u16) -> Result<(), Stop> {
        let beeper = self.long(DA_BEEPER);
        if beeper == 0 {
            return Ok(());
        }
        if beeper != SYSTEM_BEEPER {
            self.call_guest(beeper, &[Arg::Word(n)], 0)?;
            return Ok(());
        }
        for _ in 0..n {
            // SysBeep(3): its duration and three more [measured: `beeptime`].
            self.idle(3 + 3)?;
            self.idle(6)?;
        }
        Ok(())
    }
}

/// `Alert(alertID, filterProc): INTEGER` (`$A985`).
pub fn alert_plain(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    alert(mac, args, -1)
}

/// `StopAlert` (`$A986`): with the stop icon, `ICON` 0 [measured:
/// `dialogs` `alert`].
pub fn stop_alert(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    alert(mac, args, 0)
}

/// `NoteAlert` (`$A987`): `ICON` 1.
pub fn note_alert(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    alert(mac, args, 1)
}

/// `CautionAlert` (`$A988`): `ICON` 2.
pub fn caution_alert(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    alert(mac, args, 2)
}

/// `PlotIcon(theRect, theIcon)` (`$A94B`).
pub fn plot_icon(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let r = mac.rect(args.long(mac));
    let h = args.long(mac);
    mac.plot_icon(r, h);
    Ok(Answer::Nothing)
}

/// `GetIcon(iconID): Handle` (`$A9BB`).
pub fn get_icon(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    Ok(Answer::Long(mac.resource(*b"ICON", id).unwrap_or(0)))
}

/// `DABeeper`: the alerts' sound procedure.
const DA_BEEPER: u32 = 0xA9C;

/// `ErrorSound(soundProc)` (`$A98C`): the procedure alerts sound by, kept
/// in `DABeeper` [documented: Inside Macintosh I-411]. MacLoom's alerts
/// beep as the System's own procedure does and do not yet call another.
pub fn error_sound(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let proc_ptr = args.long(mac);
    mac.set_long(DA_BEEPER, proc_ptr);
    Ok(Answer::Nothing)
}

/// `HideDItem(theDialog, itemNo)` (`$A827`) and `ShowDItem` (`$A828`): an
/// item put out of sight by 16384 added to its rectangle's left and right
/// (where its left is under 8192), and back; its place erased and made to
/// be updated, and a control hidden or shown with it [documented: Inside
/// Macintosh IV-59].
fn d_item_shown(mac: &mut Mac, args: &mut Args, shown: bool) -> Result<Answer, Stop> {
    let d = args.long(mac);
    let n = args.signed(mac);
    let Some(item) = usize::try_from(n - 1)
        .ok()
        .and_then(|i| mac.dialog_items(d).get(i).cloned())
    else {
        return Ok(Answer::Nothing);
    };
    let hidden = item.rect.left >= 8192;
    if hidden != shown {
        return Ok(Answer::Nothing);
    }
    let shift = if shown { -16384 } else { 16384 };
    let r = Rect::new(
        item.rect.left + shift,
        item.rect.top,
        item.rect.right + shift,
        item.rect.bottom,
    );
    let saved = mac.the_port();
    mac.set_the_port(d);
    let place = if shown { r } else { item.rect };
    if !shown {
        mac.erase_region_in_port(&Region::rect(place));
    }
    mac.set_rect(item.at + 4, r);
    if matches!(
        item.kind & !DISABLED,
        BTN_CTRL | CHK_CTRL | RAD_CTRL | RES_CTRL
    ) && item.handle != 0
    {
        mac.set_control_shown(item.handle, shown)?;
    }
    mac.inval_local(&Region::rect(place));
    mac.set_the_port(saved);
    Ok(Answer::Nothing)
}

/// `HideDItem` (`$A827`).
pub fn hide_d_item(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    d_item_shown(mac, args, false)
}

/// `ShowDItem` (`$A828`).
pub fn show_d_item(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    d_item_shown(mac, args, true)
}

/// `CouldDialog(dialogID)` (`$A979`): the dialog's `DLOG`, its `DITL` and
/// the resources its items name made unpurgeable, for a disk about to be
/// ejected [documented: Inside Macintosh I-415; read out: the ROM's
/// $414D5A].
pub fn could_dialog(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    mac.could(*b"DLOG", id, 18, false);
    Ok(Answer::Nothing)
}

/// `CouldAlert(alertID)` (`$A989`): the same for an alert's `ALRT`
/// ($414D68).
pub fn could_alert(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    mac.could(*b"ALRT", id, 8, false);
    Ok(Answer::Nothing)
}

/// `FreeDialog(dialogID)` (`$A97A`): each purgeable again as its
/// attributes have it ($414DB4).
pub fn free_dialog(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    mac.could(*b"DLOG", id, 18, true);
    Ok(Answer::Nothing)
}

/// `FreeAlert(alertID)` (`$A98A`) ($414DC2).
pub fn free_alert(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    mac.could(*b"ALRT", id, 8, true);
    Ok(Answer::Nothing)
}

impl Mac {
    /// `CouldDialog`'s and `FreeDialog`'s work, as the ROM does it: the
    /// template (its `DITL`'s ID the word at `items_at`) left unlocked and
    /// made unpurgeable; the `DITL` unpurgeable; then each item's resource
    /// -- a control's `CDEF` (its `CNTL` and that's `procID`, for a
    /// resource control; else the ID its type's low bits make), an icon's
    /// `ICON`, a picture's `PICT` ($415098). `free` puts back each one's
    /// purgeable bit from its attributes ($415126) instead. Last the ROM
    /// asks for `WDEF` 0.
    fn could(&mut self, kind: [u8; 4], id: i16, items_at: u32, free: bool) {
        let keep = |mac: &mut Mac, h: u32| {
            if h == 0 {
                return;
            }
            let flags = mac.byte(h);
            if free {
                let purgeable = crate::managers::resource::resource_attributes(mac, h)
                    .is_some_and(|a| a & 0x20 != 0);
                if purgeable {
                    mac.set_byte(h, flags | PURGEABLE);
                }
            } else {
                mac.set_byte(h, flags & !PURGEABLE);
            }
        };
        let Some(t) = self.resource(kind, id).filter(|&t| t != 0) else {
            return;
        };
        let flags = self.byte(t);
        self.set_byte(t, flags & !LOCKED);
        keep(self, t);
        let ditl_id = self.word(self.deref(t) + items_at) as i16;
        if let Some(d) = self.resource(*b"DITL", ditl_id).filter(|&d| d != 0) {
            keep(self, d);
            let count = i32::from(self.word(self.deref(d)) as i16) + 1;
            let mut at = 2;
            for _ in 0..count.max(0) {
                let p = self.deref(d) + at;
                let (kind, len) = (self.byte(p + 12), u32::from(self.byte(p + 13)));
                let data = self.word(p + 14) as i16;
                let wanted = if kind & 4 != 0 {
                    if kind & 3 == 3 {
                        let cntl = self.resource(*b"CNTL", data).unwrap_or(0);
                        keep(self, cntl);
                        (cntl != 0).then(|| (*b"CDEF", self.word(self.deref(cntl) + 16) as i16))
                    } else {
                        Some((*b"CDEF", i16::from(kind & 3)))
                    }
                } else if kind & 0x20 != 0 {
                    Some((*b"ICON", data))
                } else if kind & 0x40 != 0 {
                    Some((*b"PICT", data))
                } else {
                    None
                };
                if let Some((k, i)) = wanted {
                    let h = self.resource(k, i).unwrap_or(0);
                    keep(self, h);
                }
                at += 14 + len + (len & 1);
            }
        }
        // The System's `GetResource` ($90A6) sets `ROMMapInsert` for this
        // one call (its return $414D56, `CouldDialog`'s or `FreeDialog`'s
        // beyond it): the ROM's `WDEF` 0, locked, never purgeable [observed:
        // the Mac's System map under Disk Copy, its own `WDEF` 0 never read].
        let wdef = self.rom_resource(*b"WDEF", 0).unwrap_or(0);
        keep(self, wdef);
    }
}
