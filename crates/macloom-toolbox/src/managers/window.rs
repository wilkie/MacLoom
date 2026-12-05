//! The Window Manager: the desktop, the window list, and windows drawn by
//! their definition procedures -- the System's `WDEF`s, run as guest code
//! (`Mac::call_guest`), as on a Mac.
//!
//! What is done: `InitWindows`' desktop and menu bar, `NewWindow` of any
//! kind, `DisposeWindow`, `SelectWindow`, `HiliteWindow`, `FrontWindow`;
//! each window's visible region worked out front to back; the desktop
//! repainted where a window leaves, and the windows behind it. Not yet:
//! update events, dragging and growing, `ShowWindow` and `HideWindow`, a
//! window's controls, its picture.

use macloom_machine::lowmem;

use crate::dispatch::{Answer, Args};
use crate::mac::{Arg, Mac, Stop};
use crate::managers::event::{CUR_ACTIVATE, CUR_DEACTIVE};
use crate::managers::quickdraw::open_port_at;
use crate::quickdraw::rect::Rect;
use crate::quickdraw::region::Region;
use crate::quickdraw::shapes;

// Low-memory globals.
const WINDOW_LIST: u32 = 0x9D6;
const GRAY_RGN: u32 = 0x9EE;
/// `SaveVisRgn`.
const SAVE_VIS_RGN: u32 = 0x9F2;
const DESK_PATTERN: u32 = 0xA3C;
const DRAG_PATTERN: u32 = 0xA34;
/// `DragGrayRgn`'s gray.
const DRAG_GRAY: [u8; 8] = [0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA];
const MBAR_HEIGHT: u32 = 0xBAA;

// A WindowRecord's fields, after its GrafPort.
const PORT_BITS: u32 = 2;
const PORT_RECT: u32 = 16;
const VIS_RGN: u32 = 24;
const CLIP_RGN: u32 = 28;
const WINDOW_KIND: u32 = 108;
const VISIBLE: u32 = 110;
const HILITED: u32 = 111;
const GO_AWAY: u32 = 112;
const STRUC_RGN: u32 = 114;
const CONT_RGN: u32 = 118;
const UPDATE_RGN: u32 = 122;
const DEF_PROC: u32 = 126;
const DATA_HANDLE: u32 = 130;
const TITLE: u32 = 134;
const TITLE_WIDTH: u32 = 138;
const CONTROL_LIST: u32 = 140;
const NEXT_WINDOW: u32 = 144;
const REF_CON: u32 = 152;
const WINDOW_SIZE: u32 = 156;
/// A bare GrafPort's size: the Window Manager's port.
const PORT_SIZE: u32 = 108;

// The definition procedure's messages.
const W_DRAW: u16 = 0;
const W_CALC_RGNS: u16 = 2;
const W_NEW: u16 = 3;
const W_DISPOSE: u16 = 4;

/// The menu bar's height on the Plus [measured: `windows` `desktop`].
const MENU_BAR: i16 = 20;

impl Mac {
    fn screen_rect(&self) -> Rect {
        let port = self.long(lowmem::WMGR_PORT);
        self.rect(port + PORT_BITS + 6)
    }

    /// The windows, front to back.
    pub(crate) fn windows(&self) -> Vec<u32> {
        let mut list = Vec::new();
        let mut w = self.long(WINDOW_LIST);
        while w != 0 && list.len() < 1000 {
            list.push(w);
            w = self.long(w + NEXT_WINDOW);
        }
        list
    }

    fn flag(&self, w: u32, at: u32) -> bool {
        self.byte(w + at) != 0
    }

    fn set_flag(&mut self, w: u32, at: u32, on: bool) {
        self.set_byte(w + at, if on { 0xFF } else { 0 });
    }

    /// A window's offset from local to global coordinates.
    fn origin(&self, w: u32) -> (i16, i16) {
        let bounds = self.rect(w + PORT_BITS + 6);
        (-bounds.left, -bounds.top)
    }

    /// Where the window's port rectangle's top left is, global, `(v, h)`:
    /// where `MoveWindow` puts it.
    fn place(&self, w: u32) -> (i16, i16) {
        let (bounds, r) = (self.rect(w + PORT_BITS + 6), self.rect(w + PORT_RECT));
        (r.top - bounds.top, r.left - bounds.left)
    }

    /// The structure regions of the visible windows in front of a window
    /// (all of them, for 0), together.
    fn in_front(&self, of: u32) -> Region {
        let mut covered = Region::empty();
        for w in self.windows() {
            if w == of {
                break;
            }
            if self.flag(w, VISIBLE) {
                covered = covered.union(&self.region(self.long(w + STRUC_RGN)));
            }
        }
        covered
    }

    /// Every window's visible region, front to back: its content on the
    /// desktop and under no window in front, in its own coordinates.
    fn calc_vis(&mut self) {
        self.calc_vis_where(|_, _| true);
    }

    /// `calc_vis` for the windows `which` takes, given each and its
    /// structure; the others' left as they are.
    fn calc_vis_where(&mut self, mut which: impl FnMut(u32, &Region) -> bool) {
        let gray = self.region(self.long(GRAY_RGN));
        let mut covered = Region::empty();
        for w in self.windows() {
            let structure = self.region(self.long(w + STRUC_RGN));
            if !which(w, &structure) {
                if self.flag(w, VISIBLE) {
                    covered = covered.union(&structure);
                }
                continue;
            }
            let vis = if self.flag(w, VISIBLE) {
                let (dh, dv) = self.origin(w);
                self.region(self.long(w + CONT_RGN))
                    .sect(&gray)
                    .diff(&covered)
                    .offset(-dh, -dv)
            } else {
                Region::empty()
            };
            let h = self.long(w + VIS_RGN);
            self.write_region(h, &vis);
            if self.flag(w, VISIBLE) {
                covered = covered.union(&self.region(self.long(w + STRUC_RGN)));
            }
        }
    }

    /// Calls a window's definition procedure.
    fn call_wdef(&mut self, w: u32, message: u16, param: u32) -> Result<u32, Stop> {
        let proc = self.long(w + DEF_PROC);
        let variant = (proc >> 24) as u16;
        let handle = proc & 0x00FF_FFFF;
        let code = self.deref(handle);
        let saved_port = self.the_port();
        let wmgr = self.long(lowmem::WMGR_PORT);
        self.set_the_port(wmgr);
        let result = self.call_guest(
            code,
            &[
                Arg::Word(variant),
                Arg::Long(w),
                Arg::Word(message),
                Arg::Long(param),
            ],
            4,
        );
        self.set_the_port(saved_port);
        result
    }

    /// The Window Manager port's clip made `clip`.
    fn clip_wmgr(&mut self, clip: &Region) {
        let wmgr = self.long(lowmem::WMGR_PORT);
        let h = self.long(wmgr + CLIP_RGN);
        self.write_region(h, clip);
    }

    /// A window repainted where `area` (global) is: its frame drawn there by
    /// its definition procedure, its content erased there and added to its
    /// update region.
    fn paint_window(&mut self, w: u32, area: &Region) -> Result<(), Stop> {
        self.paint_one(w, area, true)
    }

    /// `paint_window`, its content added to the update region where
    /// `update` (`SaveUpdate`, `$9DA`), else only erased.
    fn paint_one(&mut self, w: u32, area: &Region, update: bool) -> Result<(), Stop> {
        if !self.flag(w, VISIBLE) {
            return Ok(());
        }
        let gray = self.region(self.long(GRAY_RGN));
        let visible = self
            .region(self.long(w + STRUC_RGN))
            .sect(&gray)
            .diff(&self.in_front(w));
        let clip = visible.sect(area);
        if clip.is_empty() {
            return Ok(());
        }
        self.clip_wmgr(&clip);
        self.call_wdef(w, W_DRAW, 0)?;
        let content = self.region(self.long(w + CONT_RGN)).sect(&clip);
        if !content.is_empty() {
            let wmgr = self.long(lowmem::WMGR_PORT);
            let saved = self.the_port();
            self.set_the_port(wmgr);
            self.fill_pattern(&content, [0; 8]);
            self.set_the_port(saved);
            if update {
                // The update region is global, as the structure and
                // content are.
                let h = self.long(w + UPDATE_RGN);
                let grown = self.region(h).union(&content);
                self.write_region(h, &grown);
            }
        }
        Ok(())
    }

    /// The desktop repainted where `area` is and no window is.
    fn paint_desktop(&mut self, area: &Region) {
        let gray = self.region(self.long(GRAY_RGN));
        let clip = gray.sect(area).diff(&self.in_front(0));
        if clip.is_empty() {
            return;
        }
        let wmgr = self.long(lowmem::WMGR_PORT);
        let saved = self.the_port();
        self.set_the_port(wmgr);
        let everything = Region::rect(self.screen_rect());
        self.clip_wmgr(&everything);
        let pattern = self.bytes(DESK_PATTERN, 8).try_into().unwrap();
        self.fill_pattern(&clip, pattern);
        self.set_the_port(saved);
    }

    /// Repainted where `area` is: the windows there, front to back, and the
    /// desktop.
    fn paint_behind(&mut self, area: &Region) -> Result<(), Stop> {
        for w in self.windows() {
            self.paint_window(w, area)?;
        }
        self.paint_desktop(area);
        Ok(())
    }

    /// `paint_behind` from a window on: it and those behind it.
    fn paint_behind_from(&mut self, start: u32, area: &Region) -> Result<(), Stop> {
        let list = self.windows();
        let from = list.iter().position(|&x| x == start).unwrap_or(list.len());
        for &w in &list[from..] {
            self.paint_window(w, area)?;
        }
        self.paint_desktop(area);
        Ok(())
    }

    /// A window's frame drawn again, as its highlighting changes.
    fn redraw_frame(&mut self, w: u32) -> Result<(), Stop> {
        if !self.flag(w, VISIBLE) {
            return Ok(());
        }
        let gray = self.region(self.long(GRAY_RGN));
        let clip = self
            .region(self.long(w + STRUC_RGN))
            .sect(&gray)
            .diff(&self.in_front(w));
        self.clip_wmgr(&clip);
        self.call_wdef(w, W_DRAW, 0)?;
        Ok(())
    }

    /// Highlighting set to the Boolean byte given: the frame drawn again
    /// where it turns on or off.
    fn hilite(&mut self, w: u32, flag: u8) -> Result<(), Stop> {
        let was = self.flag(w, HILITED);
        self.set_byte(w + HILITED, flag);
        if was != (flag != 0) {
            self.redraw_frame(w)?;
        }
        Ok(())
    }
}

/// `InitWindows` (`$A912`): the Window Manager's port, the desktop and an
/// empty menu bar. The screen after the probes' `Init` calls [measured:
/// `windows` `desktop`, every pixel]: a rectangle rounded 16 by 16, black
/// outside it; the menu bar its top 20 rows, white, the last black; the
/// rest the desktop, filled with the desktop pattern (the System's `PAT` 16)
/// aligned to the screen. On a Mac `InitMenus` may draw the bar; the picture
/// is the same. `GrayRgn` is the rounded screen less the bar [inferred: what
/// the desktop pattern fills].
pub fn init_windows(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let Some(port) = mac.allocate(PORT_SIZE, true) else {
        return Err(Stop::Unsupported(
            "InitWindows: no room for its port".into(),
        ));
    };
    open_port_at(mac, port)?;
    mac.set_long(lowmem::WMGR_PORT, port);
    mac.set_long(WINDOW_LIST, 0);
    mac.set_word(MBAR_HEIGHT, MENU_BAR as u16);
    // `SaveUpdate` and `PaintWhite` true, one long of ones [read out: the
    // ROM's, $41158E, `MinusOne` copied; measured: `paintbehind`].
    mac.set_long(SAVE_UPDATE, 0xFFFF_FFFF);
    // `CurActivate` and `CurDeactive` left as they are: the ROM's sets
    // neither [read out: $41157C; measured: `fscale`, nought after it].
    // The desktop's pattern, `PAT ` 16 (`GetPattern`), read from the
    // System file -- the disk's time with it (`managers::disktime`): the
    // floppy's head moves to where it lies [measured: `sonytrack`, 58 to
    // 29 by `InitWindows`].
    let pattern = mac
        .resource_read(*b"PAT ", 16, crate::managers::disk::SYSTEM_REFNUM)
        .unwrap_or_else(|| vec![0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55]);
    mac.set_bytes(DESK_PATTERN, &pattern[..8]);
    // `DragPattern`: black, `DragTheRgn`'s -- not `DragGrayRgn`'s, whose
    // outline is gray of its own [measured: `wmglobals`].
    mac.set_bytes(DRAG_PATTERN, &[0xFF; 8]);

    // System 6.0.8's patch calls `InitMenus` here, after framing the
    // screen: the menu list made now [read out: the System's
    // `InitWindows`, $ABC0 in the Mac's RAM, `_InitMenus` at $AC22].
    mac.init_menus()?;

    let screen = mac.screen_rect();
    let rounded = shapes::round_rect(screen, 16, 16);
    let bar = Region::rect(Rect {
        bottom: MENU_BAR,
        ..screen
    });
    let gray = rounded.diff(&bar);
    // The desktop's region as the ROM makes it, with the heap's blocks it
    // takes meanwhile: recorded (`OpenRgn`'s buffer), then less the bar
    // (`DiffRgn`'s) [read out: $4115E6 to $41160C].
    let h = mac.new_region()?;
    mac.set_long(GRAY_RGN, h);
    let buffer = mac.new_handle_of(256, false);
    mac.write_region(h, &rounded);
    if let Some(b) = buffer {
        mac.dispose_handle_of(b);
    }
    let size = rounded.to_bytes().len() as u32 + 10;
    let scratch = mac.new_handle_of(2 * size, false);
    mac.write_region(h, &gray);
    if let Some(b) = scratch {
        mac.dispose_handle_of(b);
    }

    mac.fill_pattern(&Region::rect(screen).diff(&rounded), [0xFF; 8]);
    mac.fill_pattern(&rounded.sect(&bar), [0; 8]);
    let line = Rect {
        top: MENU_BAR - 1,
        bottom: MENU_BAR,
        ..screen
    };
    mac.fill_pattern(&rounded.sect(&Region::rect(line)), [0xFF; 8]);
    mac.paint_desktop(&Region::rect(screen));
    // Its port left clipped to the desktop, the pen at the menu bar's
    // line's end, as the ROM's drawing leaves them [measured: `wmgrpen`
    // `windows`]. (Application Monitor's `NewPalette`, `LineTo` on a
    // Plus, draws from there.)
    mac.clip_wmgr(&gray);
    mac.set_word(port + 48, (MENU_BAR - 1) as u16);
    mac.set_word(port + 50, screen.right as u16);
    // Then `ShowCursor`: a cursor hidden as the last program quit is shown
    // again [read out: the Plus ROM's `InitWindows`, $411616, which the
    // System's patch goes on to; observed: Joliet Volume Access, which
    // relaunches without `InitCursor`, its arrow up on the Mac].
    mac.set_cursor_level((mac.cursor_level() + 1).min(0));
    // `SaveVisRgn`, a region of its own, made last [read out: $411620].
    let save = mac.new_region()?;
    mac.set_long(SAVE_VIS_RGN, save);
    Ok(Answer::Nothing)
}

/// `NewWindow(wStorage, boundsRect, title, visible, procID, behind,
/// goAwayFlag, refCon): WindowPtr` (`$A913`).
///
/// The record made (or `wStorage` used), its port opened on the screen with
/// the port's rectangle the bounds made local; its definition procedure the
/// System's `WDEF` `procID / 16`, the variation `procID mod 16` in the
/// handle's high byte; its title kept and measured in the system font; it
/// put in the list -- in front, behind `behind`, or at the back -- and its
/// regions made by its definition procedure. Shown in front, it is the
/// active window, hilited, and the one that was is not [measured: `windows`
/// `two`].
pub fn new_window(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let storage = args.long(mac);
    let bounds = mac.rect(args.long(mac));
    let title = mac.pstring(args.long(mac));
    let visible = args.boolean(mac);
    let proc_id = args.signed(mac);
    let behind = args.long(mac);
    let go_away = args.boolean(mac);
    let ref_con = args.long(mac);
    let w = mac.make_window(
        storage, bounds, &title, visible, proc_id, behind, go_away, ref_con,
    )?;
    Ok(Answer::Long(w))
}

impl Mac {
    /// `NewWindow`'s work: the window made in `storage` (or a new block),
    /// put in the list, drawn if visible; `windowKind` 8, as an
    /// application's (a dialog sets its own after).
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub(crate) fn make_window(
        &mut self,
        storage: u32,
        bounds: Rect,
        title: &[u8],
        visible: bool,
        proc_id: i16,
        behind: u32,
        go_away: bool,
        ref_con: u32,
    ) -> Result<u32, Stop> {
        let mac = self;
        let title = title.to_vec();
        let w = if storage == 0 {
            mac.allocate(WINDOW_SIZE, true)
                .ok_or_else(|| Stop::Unsupported("NewWindow: no room".into()))?
        } else {
            // The storage's high byte dropped: a locked handle's block, its
            // flags in that byte, is the window at its address -- in the
            // list, `CurActivate` and the result [measured: `growactive`
            // `flagged`; observed: Apple Personal Diagnostics' guide].
            storage & 0x00FF_FFFF
        };
        let saved = mac.the_port();
        open_port_at(mac, w)?;
        // Its text in the application font (`applFont`, 1: Geneva), not
        // `OpenPort`'s system font [measured: `testyle`: a new window's
        // `TEStylNew` keeps font 1, and its text measures as Geneva's].
        mac.set_word(w + 68, 1);
        // The port: its rectangle local, its bitmap's bounds moved so that the
        // window's top left is local (0, 0).
        mac.set_rect(
            w + PORT_RECT,
            Rect::new(0, 0, bounds.right - bounds.left, bounds.bottom - bounds.top),
        );
        let mut port_bounds = mac.rect(w + PORT_BITS + 6);
        port_bounds.offset(-bounds.left, -bounds.top);
        mac.set_rect(w + PORT_BITS + 6, port_bounds);
        let vis = mac.long(w + VIS_RGN);
        mac.write_region(vis, &Region::empty());

        mac.set_word(w + WINDOW_KIND, 8);
        mac.set_long(w + CONTROL_LIST, 0);
        mac.set_flag(w, VISIBLE, visible);
        mac.set_flag(w, HILITED, false);
        mac.set_flag(w, GO_AWAY, go_away);
        mac.set_byte(w + GO_AWAY + 1, 0);
        for at in [STRUC_RGN, CONT_RGN, UPDATE_RGN] {
            let h = mac.new_region()?;
            mac.set_long(w + at, h);
        }
        // A definition there is no `WDEF` for: the standard one, `WDEF` 0,
        // its variation kept [read out: the Plus ROM, $4116C4; observed:
        // Action Files' order form, `WDEF` 128]. `WDEF` 0 the ROM's, not
        // locked, where the program has none of its own (`rom_resource`).
        let id = proc_id >> 4;
        let own = if id == 0 {
            None
        } else {
            mac.resource(*b"WDEF", id)
        };
        let wdef = if let Some(h) = own {
            h
        } else {
            mac.rom_resource(*b"WDEF", 0)
                .ok_or_else(|| Stop::Unsupported("NewWindow: no WDEF 0".into()))?
        };
        // Locked, but for the ROM's.
        if !mac.rom_resources.values().any(|&r| r == wdef) {
            let flags = mac.byte(wdef) | crate::managers::memory::LOCKED;
            mac.set_byte(wdef, flags);
        }
        mac.set_long(
            w + DEF_PROC,
            ((proc_id as u32 & 15) << 24) | (wdef & 0x00FF_FFFF),
        );
        let title_h = mac
            .new_handle_of(title.len() as u32 + 1, true)
            .ok_or_else(|| Stop::Unsupported("NewWindow: no room for the title".into()))?;
        let block = mac.deref(title_h);
        mac.set_byte(block, title.len() as u8);
        mac.set_bytes(block + 1, &title);
        mac.set_long(w + TITLE, title_h);
        mac.set_long(w + REF_CON, ref_con);

        // The title's width, in the Window Manager port's font: the system font.
        let wmgr = mac.long(lowmem::WMGR_PORT);
        mac.set_the_port(wmgr);
        let width = mac.text_width(&title)?;
        mac.set_word(w + TITLE_WIDTH, width as u16);

        // Into the list.
        let list = mac.windows();
        let front = behind == 0xFFFF_FFFF;
        if front || list.is_empty() {
            mac.set_long(w + NEXT_WINDOW, mac.long(WINDOW_LIST));
            mac.set_long(WINDOW_LIST, w);
        } else {
            let after = if behind == 0 {
                *list.last().unwrap()
            } else {
                behind
            };
            mac.set_long(w + NEXT_WINDOW, mac.long(after + NEXT_WINDOW));
            mac.set_long(after + NEXT_WINDOW, w);
        }

        mac.call_wdef(w, W_NEW, 0)?;
        // An invisible window's structure and content are empty until it is
        // shown [measured: `wincalls` `invisible`].
        if visible {
            mac.call_wdef(w, W_CALC_RGNS, 0)?;
        }
        if visible {
            if mac.long(WINDOW_LIST) == w {
                // The window that was active deactivated, this one activated
                // [measured: `events` `new`, `second`].
                for other in mac.windows().into_iter().skip(1) {
                    if mac.flag(other, HILITED) {
                        mac.set_long(CUR_DEACTIVE, other);
                    }
                    mac.hilite(other, 0)?;
                }
                mac.set_long(CUR_ACTIVATE, w);
                mac.set_byte(w + HILITED, 1);
            }
            let struc = mac.region(mac.long(w + STRUC_RGN));
            mac.paint_window(w, &struc)?;
        }
        mac.calc_vis();
        mac.set_the_port(saved);
        Ok(w)
    }
}

/// `DisposeWindow(w)` (`$A914`): taken out of the list, what it covered
/// repainted -- the windows behind it and the desktop -- and its memory
/// given up.
pub fn dispose_window(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    mac.dispose_window_at(w, true)?;
    Ok(Answer::Nothing)
}

/// `CloseWindow(w)` (`$A92D`): `DisposeWindow` but for the record's own
/// memory, the caller's [documented: Inside Macintosh I-283; measured:
/// `closescroll` `close`, the window behind in front and the record's
/// port left as it was].
pub fn close_window(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    mac.dispose_window_at(w, false)?;
    Ok(Answer::Nothing)
}

impl Mac {
    /// `DisposeWindow`'s work -- `CloseWindow`'s, where `free` is false and
    /// the record's own memory is kept.
    pub(crate) fn dispose_window_at(&mut self, w: u32, free: bool) -> Result<(), Stop> {
        dispose_in(self, w, free)
    }
}

fn dispose_in(mac: &mut Mac, w: u32, free: bool) -> Result<(), Stop> {
    let struc = mac.region(mac.long(w + STRUC_RGN));
    let shown = mac.flag(w, VISIBLE);
    // Its controls go with it, as `KillControls` would take them, but with
    // nothing drawn.
    mac.forget_controls(w)?;
    mac.call_wdef(w, W_DISPOSE, 0)?;
    let list = mac.windows();
    if let Some(i) = list.iter().position(|&x| x == w) {
        let next = mac.long(w + NEXT_WINDOW);
        if i == 0 {
            mac.set_long(WINDOW_LIST, next);
        } else {
            mac.set_long(list[i - 1] + NEXT_WINDOW, next);
        }
    }
    mac.calc_vis();
    // A window gone that is to be activated or deactivated: spent, its
    // high bit set, the address kept [read out: the ROM's, $41175C, the
    // two compared in their low three bytes].
    for at in [CUR_ACTIVATE, CUR_DEACTIVE] {
        let cur = mac.long(at);
        if (cur ^ w) & 0x00FF_FFFF == 0 {
            mac.set_long(at, cur | 0x8000_0000);
        }
    }
    if shown {
        mac.paint_behind(&struc)?;
    }
    // The front window gone, the next is activated, and highlighted
    // [measured: `events` `dispose`; its `hilited` byte, $FF, inferred from
    // `SelectWindow`'s].
    if list.first() == Some(&w)
        && let Some(next) = mac.windows().into_iter().find(|&x| mac.flag(x, VISIBLE))
    {
        mac.set_long(CUR_ACTIVATE, next);
        mac.hilite(next, 0xFF)?;
    }
    for at in [STRUC_RGN, CONT_RGN, UPDATE_RGN, VIS_RGN, CLIP_RGN] {
        let h = mac.long(w + at);
        mac.dispose_handle_of(h);
    }
    if free {
        mac.dispose_block(w);
    }
    if mac.the_port() == w {
        let wmgr = mac.long(lowmem::WMGR_PORT);
        mac.set_the_port(wmgr);
    }
    Ok(())
}

/// `SelectWindow(w)` (`$A91F`): brought to the front, made the active
/// window -- hilited, the one that was not -- and what was covered of it
/// repainted.
pub fn select_window(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    select(mac, w)?;
    Ok(Answer::Nothing)
}

/// `SelectWindow`'s work, as the ROM's: the window brought to the front
/// of the list, visible or not; the window that was active -- the first
/// visible (`FrontWindow`), not the list's first -- unhighlighted and
/// made `CurDeactive`, unless a deactivate not yet taken is waiting there;
/// then the window highlighted and made `CurActivate` -- not when it was
/// the active one already, highlighted all the same [measured:
/// `selecthidden`; read: the Plus ROM's `SelectWindow`, $411BF4].
pub(crate) fn select(mac: &mut Mac, w: u32) -> Result<(), Stop> {
    let list = mac.windows();
    let Some(i) = list.iter().position(|&x| x == w) else {
        return Ok(());
    };
    let old = list.iter().copied().find(|&x| mac.flag(x, VISIBLE));
    if i > 0 {
        let front = list[0];
        let gray = mac.region(mac.long(GRAY_RGN));
        let struc = mac.region(mac.long(w + STRUC_RGN));
        let before = struc.sect(&gray).diff(&mac.in_front(w));
        // Out of its place, into the front.
        let next = mac.long(w + NEXT_WINDOW);
        mac.set_long(list[i - 1] + NEXT_WINDOW, next);
        mac.set_long(w + NEXT_WINDOW, front);
        mac.set_long(WINDOW_LIST, w);
        mac.calc_vis();
        if mac.flag(w, VISIBLE) {
            let exposed = struc.sect(&gray).diff(&before);
            mac.paint_window(w, &exposed)?;
        }
    }
    if let Some(old) = old
        && old != w
    {
        mac.hilite(old, 0)?;
        if mac.long(CUR_DEACTIVE) as i32 <= 0 {
            mac.set_long(CUR_DEACTIVE, old);
        }
    }
    if old != Some(w) {
        mac.set_long(CUR_ACTIVATE, w);
    }
    // Selected, `hilited` is $FF; made in front by `NewWindow`, 1
    // [measured: `windows` `port`].
    let was = mac.flag(w, HILITED);
    mac.set_byte(w + HILITED, 0xFF);
    if i > 0 || !was {
        mac.redraw_frame(w)?;
    }
    Ok(())
}

/// `HiliteWindow(w, fHilite)` (`$A91C`).
pub fn hilite_window(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    // A Pascal Boolean: its word's high byte, as it is.
    let flag = (args.word(mac) >> 8) as u8;
    mac.hilite(w, flag)?;
    Ok(Answer::Nothing)
}

/// `FrontWindow: WindowPtr` (`$A924`): the first visible window.
pub fn front_window(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    Ok(Answer::Long(mac.front_window()))
}

impl Mac {
    /// The first visible window, or 0 (`FrontWindow`).
    pub(crate) fn front_window(&self) -> u32 {
        self.windows()
            .into_iter()
            .find(|&w| self.flag(w, VISIBLE))
            .unwrap_or(0)
    }
}

/// `GetWMgrPort(VAR wPort)` (`$A910`).
pub fn get_wmgr_port(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let var = args.long(mac);
    let port = mac.long(lowmem::WMGR_PORT);
    mac.set_long(var, port);
    Ok(Answer::Nothing)
}

/// `BeginUpdate(w)` (`$A922`): the visible region narrowed to what needs
/// drawing -- itself and the update region, made local -- and the update
/// region emptied; `EndUpdate` puts the visible region back [measured:
/// `events` `update`].
pub fn begin_update(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    mac.begin_update_at(w);
    Ok(Answer::Nothing)
}

/// `EndUpdate(w)` (`$A923`).
pub fn end_update(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    mac.end_update_at(w);
    Ok(Answer::Nothing)
}

impl Mac {
    /// `BeginUpdate`'s work.
    pub(crate) fn begin_update_at(&mut self, w: u32) {
        let mac = self;
        let vis_h = mac.long(w + VIS_RGN);
        let vis = mac.region(vis_h);
        let (dh, dv) = mac.origin(w);
        let update_h = mac.long(w + UPDATE_RGN);
        let update = mac.region(update_h).offset(-dh, -dv);
        mac.write_region(vis_h, &vis.sect(&update));
        mac.write_region(update_h, &Region::empty());
        mac.updating.insert(w, vis);
    }

    /// `EndUpdate`'s work.
    pub(crate) fn end_update_at(&mut self, w: u32) {
        if let Some(vis) = self.updating.remove(&w) {
            let h = self.long(w + VIS_RGN);
            self.write_region(h, &vis);
        }
    }
}

impl Mac {
    /// A local region added to the current window's update region.
    pub(crate) fn inval_local(&mut self, local: &Region) {
        change_update(self, local, true);
    }
}

/// The current port's update region, a local region added to it or taken
/// from it.
fn change_update(mac: &mut Mac, local: &Region, add: bool) {
    let w = mac.the_port();
    let (dh, dv) = mac.origin(w);
    let h = mac.long(w + UPDATE_RGN);
    let global = local.offset(dh, dv);
    let old = mac.region(h);
    let new = if add {
        old.union(&global)
    } else {
        old.diff(&global)
    };
    mac.write_region(h, &new);
}

/// `InvalRect(badRect)` (`$A928`): added to the update region, made global
/// [measured: `events` `inval`].
pub fn inval_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let r = Region::rect(mac.rect(args.long(mac)));
    change_update(mac, &r, true);
    Ok(Answer::Nothing)
}

/// `InvalRgn(badRgn)` (`$A927`).
pub fn inval_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let r = mac.region(args.long(mac));
    change_update(mac, &r, true);
    Ok(Answer::Nothing)
}

/// `ValidRect(goodRect)` (`$A92A`): taken from the update region [measured:
/// `events` `valid`].
pub fn valid_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let r = Region::rect(mac.rect(args.long(mac)));
    change_update(mac, &r, false);
    Ok(Answer::Nothing)
}

/// `ValidRgn(goodRgn)` (`$A929`).
pub fn valid_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let r = mac.region(args.long(mac));
    change_update(mac, &r, false);
    Ok(Answer::Nothing)
}

// FindWindow's parts.
const IN_DESK: u16 = 0;
const IN_MENU_BAR: u16 = 1;
const W_HIT: u16 = 1;
const IN_SYS_WINDOW: u16 = 2;

/// `wInGoAway`: a definition procedure's close box, as `W_HIT` answers it
/// and `W_DRAW` takes it -- to draw the box highlighted, or not again.
const W_IN_GO_AWAY: u32 = 4;
/// `Mouse`: where the mouse is, global.
const MOUSE: u32 = 0x830;

impl Mac {
    /// The close box drawn highlighted, or no longer (`wDraw` given
    /// `wInGoAway` toggles it).
    fn toggle_go_away(&mut self, w: u32) -> Result<(), Stop> {
        let gray = self.region(self.long(GRAY_RGN));
        let clip = self
            .region(self.long(w + STRUC_RGN))
            .sect(&gray)
            .diff(&self.in_front(w));
        self.clip_wmgr(&clip);
        self.call_wdef(w, W_DRAW, W_IN_GO_AWAY)?;
        Ok(())
    }

    /// `TrackGoAway`'s work: the close box highlighted while the mouse is in
    /// it and the button down; whether the button came up in it, the box
    /// unhighlighted again [documented: Inside Macintosh I-288].
    pub(crate) fn track_go_away(&mut self, w: u32) -> Result<bool, Stop> {
        self.toggle_go_away(w)?;
        let mut lit = true;
        loop {
            self.idle(1)?;
            let inside = self.call_wdef(w, W_HIT, self.long(MOUSE))? == W_IN_GO_AWAY;
            if inside != lit {
                self.toggle_go_away(w)?;
                lit = inside;
            }
            if !self.button_down() {
                if lit {
                    self.toggle_go_away(w)?;
                }
                return Ok(lit);
            }
        }
    }
}

impl Mac {
    /// `DragGrayRgn`'s work, in the Window Manager's port clipped to the
    /// desktop: the region's outline drawn in gray by `patXor` -- a gray
    /// whose dots fall where x + y is odd on the screen, the other phase
    /// from `qd.gray`'s [measured: `teachtext-calculator-dragging`] --
    /// moved with the mouse -- pinned to `limit`, gone while it is outside
    /// `slop`, along one axis if asked -- until the button comes up; the
    /// offset then, `$8000_8000` where it was outside `slop` [documented:
    /// Inside Macintosh I-294].
    pub(crate) fn drag_gray_region(
        &mut self,
        rgn: &Region,
        start: (i16, i16),
        limit: Rect,
        slop: Rect,
        axis: u16,
        action: u32,
    ) -> Result<u32, Stop> {
        let saved = self.the_port();
        let wmgr = self.long(lowmem::WMGR_PORT);
        self.set_the_port(wmgr);
        let gray = self.region(self.long(GRAY_RGN));
        self.clip_wmgr(&gray);
        let pattern = DRAG_GRAY;
        let outline = rgn.diff(&rgn.inset(1, 1));
        let inside =
            |r: Rect, v: i16, h: i16| v >= r.top && v < r.bottom && h >= r.left && h < r.right;
        let offset_at = |v: i16, h: i16| {
            let v = v.clamp(limit.top, (limit.bottom - 1).max(limit.top));
            let h = h.clamp(limit.left, (limit.right - 1).max(limit.left));
            let dv = if axis == 1 { 0 } else { v - start.0 };
            let dh = if axis == 2 { 0 } else { h - start.1 };
            (dv, dh)
        };
        // What is drawn: the offset the outline is at, if it is.
        let mut shown = Some((0i16, 0i16));
        self.xor_pattern(&outline, pattern);
        let result = loop {
            self.idle(1)?;
            let m = self.long(MOUSE);
            let (v, h) = ((m >> 16) as i16, m as i16);
            let want = inside(slop, v, h).then(|| offset_at(v, h));
            if want != shown {
                if let Some((dv, dh)) = shown {
                    self.xor_pattern(&outline.offset(dh, dv), pattern);
                }
                if let Some((dv, dh)) = want {
                    self.xor_pattern(&outline.offset(dh, dv), pattern);
                }
                shown = want;
            }
            if action != 0 {
                self.call_guest(action, &[], 0)?;
            }
            if !self.button_down() {
                if let Some((dv, dh)) = shown {
                    self.xor_pattern(&outline.offset(dh, dv), pattern);
                }
                break match shown {
                    Some((dv, dh)) => (u32::from(dv as u16) << 16) | u32::from(dh as u16),
                    None => 0x8000_8000,
                };
            }
        };
        self.set_the_port(saved);
        Ok(result)
    }

    /// `DragWindow`'s work: its outline dragged within `bounds`; moved
    /// there, and brought to the front unless the Command key is down.
    pub(crate) fn drag_window(
        &mut self,
        w: u32,
        start: (i16, i16),
        bounds: Rect,
    ) -> Result<(), Stop> {
        let command = self.modifiers() & 0x0100 != 0;
        let struc = self.region(self.long(w + STRUC_RGN));
        let offset = self.drag_gray_region(&struc, start, bounds, bounds, 0, 0)?;
        if offset != 0x8000_8000 && offset != 0 {
            let (dv, dh) = ((offset >> 16) as i16, offset as i16);
            let (pv, ph) = self.place(w);
            let r = self.rect(w + PORT_RECT);
            self.reshape(w, pv + dv, ph + dh, r.right - r.left, r.bottom - r.top)?;
        }
        if !command {
            select(self, w)?;
        }
        Ok(())
    }
}

/// `DragGrayRgn(theRgn, startPt, limitRect, slopRect, axis, actionProc):
/// LONGINT` (`$A905`).
pub fn drag_gray_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let rgn = mac.region(args.long(mac));
    let start = args.long(mac);
    let limit = mac.rect(args.long(mac));
    let slop = mac.rect(args.long(mac));
    let axis = args.word(mac);
    let action = args.long(mac);
    let r = mac.drag_gray_region(
        &rgn,
        ((start >> 16) as i16, start as i16),
        limit,
        slop,
        axis,
        action,
    )?;
    Ok(Answer::Long(r))
}

/// `DragWindow(theWindow, startPt, boundsRect)` (`$A925`).
pub fn drag_window(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    let start = args.long(mac);
    let bounds = mac.rect(args.long(mac));
    mac.drag_window(w, ((start >> 16) as i16, start as i16), bounds)?;
    Ok(Answer::Nothing)
}

/// `TrackGoAway(theWindow, thePt): Boolean` (`$A91E`).
pub fn track_go_away(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    let _pt = args.long(mac);
    Ok(Answer::Boolean(mac.track_go_away(w)?))
}

/// Which part of a window a point (global, `v` high) is in, by its
/// definition procedure: `wInContent` 1, `wInDrag` 2, `wInGrow` 3,
/// `wInGoAway` 4, 0 for none.
pub(crate) fn hit(mac: &mut Mac, w: u32, point: u32) -> Result<u32, Stop> {
    mac.call_wdef(w, W_HIT, point)
}

/// `FindWindow(thePoint, VAR whichWindow): INTEGER` (`$A92C`): the menu bar
/// above `MBarHeight`; else the frontmost visible window whose structure
/// holds the point and whose definition procedure finds a part there --
/// its `wHit`, 1 content, 2 drag, 3 grow, 4 go-away, 5 and 6 zoom, given
/// back as 3 to 8 -- else the desk, with no window [measured: `menuselect`
/// `find`: the shadow's corner is the desk].
pub fn find_window(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let point = args.long(mac);
    let var = args.long(mac);
    let (v, h) = ((point >> 16) as i16, point as i16);
    mac.set_long(var, 0);
    if v < mac.word(MBAR_HEIGHT) as i16 {
        return Ok(Answer::Word(IN_MENU_BAR));
    }
    let at = crate::quickdraw::rect::Point { v, h };
    for w in mac.windows() {
        if !mac.flag(w, VISIBLE) || !mac.region(mac.long(w + STRUC_RGN)).contains(at) {
            continue;
        }
        let part = mac.call_wdef(w, W_HIT, point)? as u16;
        if part != 0 {
            mac.set_long(var, w);
            // A desk accessory's window, its `windowKind` negative: any
            // part of it `inSysWindow` [documented: Inside Macintosh I-287].
            if mac.word(w + WINDOW_KIND) & 0x8000 != 0 {
                return Ok(Answer::Word(IN_SYS_WINDOW));
            }
            return Ok(Answer::Word(part + 2));
        }
    }
    Ok(Answer::Word(IN_DESK))
}

const W_DRAW_GICON: u16 = 6;

impl Mac {
    /// A window's place on the screen made `(v, h)` (its port's top left,
    /// global), and its size `(width, height)`; its regions worked out
    /// again by its definition procedure, every window's visible region
    /// after.
    fn place_window(
        &mut self,
        w: u32,
        v: i16,
        h: i16,
        width: i16,
        height: i16,
    ) -> Result<(), Stop> {
        // The port rectangle's top left put at (v, h), global -- the
        // origin as `SetOrigin` left it [measured: `moveorigin` `move`].
        let mut bounds = self.rect(w + PORT_BITS + 6);
        let mut r = self.rect(w + PORT_RECT);
        let (dv, dh) = (r.top - v - bounds.top, r.left - h - bounds.left);
        bounds.offset(dh, dv);
        self.set_rect(w + PORT_BITS + 6, bounds);
        r.right = r.left + width;
        r.bottom = r.top + height;
        self.set_rect(w + PORT_RECT, r);
        if self.flag(w, VISIBLE) {
            self.call_wdef(w, W_CALC_RGNS, 0)?;
        } else {
            // A hidden window's regions, empty, moved all the same: their
            // boxes go with it [measured: `moveorigin` `hidden`].
            for at in [STRUC_RGN, CONT_RGN] {
                let block = self.deref(self.long(w + at));
                let mut bbox = self.rect(block + 2);
                bbox.offset(-dh, -dv);
                if self.word(block) == 10 {
                    self.set_rect(block + 2, bbox);
                } else {
                    let moved = self.region(self.long(w + at)).offset(-dh, -dv);
                    self.write_region(self.long(w + at), &moved);
                }
            }
        }
        self.calc_vis();
        Ok(())
    }

    /// A window moved to `(v, h)` and sized `width` by `height`, as the
    /// Window Manager does it [measured: `wincalls` `sized`, `moved`]: its
    /// update region moved with it; the bits of its content that showed
    /// copied to the new place, not drawn again; what is newly in view
    /// erased and added to the update region; its frame drawn; and what it
    /// left repainted -- the desktop and the windows behind.
    fn reshape(&mut self, w: u32, v: i16, h: i16, width: i16, height: i16) -> Result<(), Stop> {
        if !self.flag(w, VISIBLE) {
            return self.place_window(w, v, h, width, height);
        }
        let gray = self.region(self.long(GRAY_RGN));
        let old_struc = self.region(self.long(w + STRUC_RGN));
        let old_cont = self.region(self.long(w + CONT_RGN));
        let old_shown = old_cont.sect(&gray).diff(&self.in_front(w));
        let (pv, ph) = self.place(w);
        self.place_window(w, v, h, width, height)?;
        let (dv, dh) = (v - pv, h - ph);
        let update_h = self.long(w + UPDATE_RGN);
        let moved_update = self.region(update_h).offset(dh, dv);
        self.write_region(update_h, &moved_update);
        let new_struc = self.region(self.long(w + STRUC_RGN));
        let new_cont = self.region(self.long(w + CONT_RGN));
        let new_shown = new_cont.sect(&gray).diff(&self.in_front(w));
        let kept = old_shown.offset(dh, dv).sect(&new_shown);
        let wmgr = self.long(lowmem::WMGR_PORT);
        if (dv, dh) != (0, 0) && !kept.is_empty() {
            let saved = self.the_port();
            self.set_the_port(wmgr);
            self.clip_wmgr(&kept);
            let from = old_shown.bbox();
            let mut to = from;
            to.offset(dh, dv);
            self.copy_bits_at(wmgr + PORT_BITS, wmgr + PORT_BITS, from, to, 0, 0);
            self.set_the_port(saved);
        }
        self.paint_behind(&old_struc.diff(&new_struc))?;
        self.redraw_frame(w)?;
        let fresh = new_shown.diff(&kept);
        if !fresh.is_empty() {
            let saved = self.the_port();
            self.set_the_port(wmgr);
            let everything = Region::rect(self.screen_rect());
            self.clip_wmgr(&everything);
            self.fill_pattern(&fresh, [0; 8]);
            self.set_the_port(saved);
            let grown = self.region(update_h).union(&fresh);
            self.write_region(update_h, &grown);
        }
        Ok(())
    }
}

/// `SetWTitle(theWindow, title)` (`$A91A`): the title, its width in the
/// system font, and the frame drawn again.
pub fn set_w_title(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    let title = mac.pstring(args.long(mac));
    let h = mac.long(w + TITLE);
    mac.resize_handle(h, title.len() as u32 + 1);
    let block = mac.deref(h);
    mac.set_byte(block, title.len() as u8);
    mac.set_bytes(block + 1, &title);
    let saved = mac.the_port();
    let wmgr = mac.long(lowmem::WMGR_PORT);
    mac.set_the_port(wmgr);
    let width = mac.text_width(&title)?;
    mac.set_the_port(saved);
    mac.set_word(w + TITLE_WIDTH, width as u16);
    mac.redraw_frame(w)?;
    Ok(Answer::Nothing)
}

/// `GetWTitle(theWindow, VAR title)` (`$A919`).
pub fn get_w_title(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    let out = args.long(mac);
    let title = mac.pstring(mac.deref(mac.long(w + TITLE)));
    mac.set_byte(out, title.len() as u8);
    mac.set_bytes(out + 1, &title);
    Ok(Answer::Nothing)
}

/// `GetNewWindow(windowID, wStorage, behind): WindowPtr` (`$A9BD`): a
/// window as its `WIND` resource describes it -- bounds, procID, visible,
/// goAwayFlag, refCon, title.
pub fn get_new_window(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    let storage = args.long(mac);
    let behind = args.long(mac);
    let wind = mac
        .resource(*b"WIND", id)
        .ok_or_else(|| Stop::Unsupported(format!("GetNewWindow: no WIND {id}")))?;
    let p = mac.deref(wind);
    let bounds = mac.rect(p);
    let proc_id = mac.word(p + 8) as i16;
    let visible = mac.byte(p + 10) != 0;
    let go_away = mac.byte(p + 12) != 0;
    let ref_con = mac.long(p + 14);
    let title = mac.pstring(p + 18);
    let w = mac.make_window(
        storage, bounds, &title, visible, proc_id, behind, go_away, ref_con,
    )?;
    Ok(Answer::Long(w))
}

/// `ShowWindow(theWindow)` (`$A915`): made visible and drawn, its content
/// to be updated; the front window, it is highlighted and activated.
pub fn show_window(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    show(mac, w)?;
    Ok(Answer::Nothing)
}

/// `ShowWindow`'s work, as the ROM's: a window no visible window is in
/// front of is selected first (`SelectWindow`: to the front of the list,
/// before any invisible window, highlighted, `CurActivate`); then it is
/// made visible and drawn [measured: `selecthidden` `shown`; read: the
/// Plus ROM's `ShowWindow`, $411812].
pub(crate) fn show(mac: &mut Mac, w: u32) -> Result<(), Stop> {
    if mac.flag(w, VISIBLE) {
        return Ok(());
    }
    let first = mac
        .windows()
        .into_iter()
        .find(|&x| x == w || mac.flag(x, VISIBLE));
    if first == Some(w) {
        select(mac, w)?;
    }
    // `visible` 1, where `NewWindow` makes it $FF [measured: `wincalls`
    // `shown`]; its regions made now.
    mac.set_byte(w + VISIBLE, 1);
    mac.call_wdef(w, W_CALC_RGNS, 0)?;
    mac.calc_vis();
    let struc = mac.region(mac.long(w + STRUC_RGN));
    mac.paint_window(w, &struc)?;
    Ok(())
}

/// `HideWindow(theWindow)` (`$A916`): made invisible, what it covered
/// repainted; the front window, the next is activated.
pub fn hide_window(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    if !mac.flag(w, VISIBLE) {
        return Ok(Answer::Nothing);
    }
    let was_front = mac.windows().into_iter().find(|&x| mac.flag(x, VISIBLE)) == Some(w);
    mac.set_flag(w, VISIBLE, false);
    let struc = mac.region(mac.long(w + STRUC_RGN));
    // Its structure and content emptied, its update region kept
    // [measured: `wincalls` `hidden`].
    for at in [STRUC_RGN, CONT_RGN] {
        let rgn = mac.long(w + at);
        mac.write_region(rgn, &Region::empty());
    }
    mac.calc_vis();
    mac.paint_behind(&struc)?;
    if was_front {
        mac.hilite(w, 0)?;
        if let Some(next) = mac.windows().into_iter().find(|&x| mac.flag(x, VISIBLE)) {
            mac.set_long(CUR_ACTIVATE, next);
            mac.hilite(next, 0xFF)?;
        }
    }
    Ok(Answer::Nothing)
}

/// `MoveWindow(theWindow, hGlobal, vGlobal, front)` (`$A91B`): its port's
/// top left put there; brought to the front too if `front`.
pub fn move_window(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    let (h, v) = (args.signed(mac), args.signed(mac));
    let front = args.boolean(mac);
    let r = mac.rect(w + PORT_RECT);
    mac.reshape(w, v, h, r.right - r.left, r.bottom - r.top)?;
    if front {
        // Brought forward and made active as `SelectWindow` does it, but
        // `hilited` left 1 [measured: `wincalls` `movefront`].
        select(mac, w)?;
        mac.set_byte(w + HILITED, 1);
    }
    Ok(Answer::Nothing)
}

/// `ZoomWindow(theWindow, partCode, front)` (`$A83A`), as the ROM does it
/// ($411B18): the rectangle from the `WStateData` its `dataHandle` holds
/// -- the user state for `inZoomIn` (7), else the standard state, 8 bytes
/// on -- the window moved to its top left and made its size, brought to
/// the front and made active if `front`, and its whole port rectangle
/// invalidated -- in the current port [read out: the Plus ROM].
pub fn zoom_window(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    let part = args.signed(mac);
    let front = args.boolean(mac);
    let state = mac.deref(mac.long(w + DATA_HANDLE)) + if part == 7 { 0 } else { 8 };
    let r = mac.rect(state);
    mac.reshape(w, r.top, r.left, r.right - r.left, r.bottom - r.top)?;
    if front {
        select(mac, w)?;
    }
    // `InvalRect` of its port rectangle in the current port, whichever
    // that is: another window's, that one's update region takes it
    // [measured: `zoomwin` `update`].
    let whole = Region::rect(mac.rect(w + PORT_RECT));
    if mac.windows().contains(&mac.the_port()) {
        mac.inval_local(&whole);
    }
    Ok(Answer::Nothing)
}

/// `SizeWindow(theWindow, w, h, fUpdate)` (`$A91D`): its port's rectangle
/// made `w` by `h`, the window drawn again.
pub fn size_window(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    let (width, height) = (args.signed(mac), args.signed(mac));
    let _update = args.word(mac);
    if width == 0 || height == 0 {
        return Ok(Answer::Nothing);
    }
    // The ROM's adds the window's port rectangle in by words: an odd
    // window is the 68000's address error [read out: $411ADA; observed:
    // Adventure Island's `CTab2Palette` ($AB1D), whose number wraps to
    // this, with its palette's handle and a colour table's].
    if w & 1 != 0 {
        return Err(mac.system_error(2));
    }
    let (v, h) = mac.place(w);
    mac.reshape(w, v, h, width, height)?;
    Ok(Answer::Nothing)
}

/// `DrawGrowIcon(theWindow)` (`$A904`): its definition procedure's grow
/// icon (and, for a document window, the lines that bound its scroll
/// bars), clipped to what shows of the window.
pub fn draw_grow_icon(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    if !mac.flag(w, VISIBLE) {
        return Ok(Answer::Nothing);
    }
    let gray = mac.region(mac.long(GRAY_RGN));
    let clip = mac
        .region(mac.long(w + STRUC_RGN))
        .sect(&gray)
        .diff(&mac.in_front(w));
    mac.clip_wmgr(&clip);
    mac.call_wdef(w, W_DRAW_GICON, 0)?;
    Ok(Answer::Nothing)
}

/// `BringToFront(theWindow)` (`$A920`): in front of every other, drawn
/// where it was covered; its highlighting and activation left as they are.
pub fn bring_to_front(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    let list = mac.windows();
    let Some(i) = list.iter().position(|&x| x == w) else {
        return Ok(Answer::Nothing);
    };
    if i == 0 {
        return Ok(Answer::Nothing);
    }
    let gray = mac.region(mac.long(GRAY_RGN));
    let struc = mac.region(mac.long(w + STRUC_RGN));
    let before = struc.sect(&gray).diff(&mac.in_front(w));
    let next = mac.long(w + NEXT_WINDOW);
    mac.set_long(list[i - 1] + NEXT_WINDOW, next);
    mac.set_long(w + NEXT_WINDOW, list[0]);
    mac.set_long(WINDOW_LIST, w);
    mac.calc_vis();
    if mac.flag(w, VISIBLE) {
        mac.paint_window(w, &struc.sect(&gray).diff(&before))?;
    }
    Ok(Answer::Nothing)
}

/// `GetWRefCon(theWindow): LONGINT` (`$A917`): the program's own long.
pub fn get_w_ref_con(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    Ok(Answer::Long(mac.long(w + REF_CON)))
}

/// `SetWRefCon(theWindow, data)` (`$A918`).
pub fn set_w_ref_con(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    let data = args.long(mac);
    mac.set_long(w + REF_CON, data);
    Ok(Answer::Nothing)
}

/// `ShowHide(theWindow, showFlag)` (`$A908`): a window shown or hidden as
/// `ShowWindow` and `HideWindow` do, but no window's highlighting changed
/// and none activated [documented: Inside Macintosh I-285].
pub fn show_hide(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    let show_flag = args.boolean(mac);
    if show_flag == mac.flag(w, VISIBLE) {
        return Ok(Answer::Nothing);
    }
    if show_flag {
        mac.set_byte(w + VISIBLE, 1);
        mac.call_wdef(w, W_CALC_RGNS, 0)?;
        mac.calc_vis();
        let struc = mac.region(mac.long(w + STRUC_RGN));
        mac.paint_window(w, &struc)?;
    } else {
        mac.set_flag(w, VISIBLE, false);
        let struc = mac.region(mac.long(w + STRUC_RGN));
        for at in [STRUC_RGN, CONT_RGN] {
            let rgn = mac.long(w + at);
            mac.write_region(rgn, &Region::empty());
        }
        mac.calc_vis();
        mac.paint_behind(&struc)?;
    }
    Ok(Answer::Nothing)
}

/// `GetWVariant(theWindow): INTEGER` (`$A80A`): its variation code, kept in
/// the high byte of its `windowDefProc` [measured: `variant`; documented:
/// Inside Macintosh V-207].
pub fn get_w_variant(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    Ok(Answer::Word(u16::from(
        (mac.long(w + DEF_PROC) >> 24) as u8,
    )))
}

/// Where `SaveOld` keeps a window's regions for `DrawNew`.
const OLD_STRUCTURE: u32 = 0x9E6;
const OLD_CONTENT: u32 = 0x9EA;

/// `SaveOld(window)` (`$A90E`): copies of the window's structure and
/// content regions, at `OldStructure` and `OldContent` [read out: the
/// Plus ROM's, at $41140E].
pub fn save_old(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    let structure = mac.new_region()?;
    let content = mac.new_region()?;
    let (s, c) = (
        mac.region(mac.long(w + STRUC_RGN)),
        mac.region(mac.long(w + CONT_RGN)),
    );
    mac.write_region(structure, &s);
    mac.write_region(content, &c);
    mac.set_long(OLD_STRUCTURE, structure);
    mac.set_long(OLD_CONTENT, content);
    Ok(Answer::Nothing)
}

/// `PaintOne(window, clobbered)` (`$A90C`): the window's frame drawn and
/// its content erased where the global region meets what of it shows, the
/// content added to its update region if `SaveUpdate` (`$09DA`) is set; a
/// nil window the desktop so painted [measured: `paintbehind`].
pub fn paint_one(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    let area = mac.region(args.long(mac));
    if w == 0 {
        mac.paint_desktop(&area);
    } else {
        let update = mac.byte(SAVE_UPDATE) != 0;
        mac.paint_one(w, &area, update)?;
    }
    Ok(Answer::Nothing)
}

/// `PaintBehind(startWindow, clobbered)` (`$A90D`): `PaintOne` for that
/// window and each behind it, then the desktop [measured: `paintbehind`].
pub fn paint_behind(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let start = args.long(mac);
    let area = mac.region(args.long(mac));
    let update = mac.byte(SAVE_UPDATE) != 0;
    let list = mac.windows();
    let from = list.iter().position(|&x| x == start).unwrap_or(list.len());
    for &w in &list[from..] {
        mac.paint_one(w, &area, update)?;
    }
    mac.paint_desktop(&area);
    Ok(Answer::Nothing)
}

/// `CalcVis(window)` (`$A909`): the window's visible region worked out
/// again [measured: `calcvis`].
pub fn calc_vis(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let target = args.long(mac);
    mac.calc_vis_where(|w, _| w == target);
    Ok(Answer::Nothing)
}

/// `CalcVisBehind(startWindow, clobbered)` (`$A90A`): `CalcVis` for that
/// window, always, and each behind it whose structure meets the global
/// region [measured: `calcvis`].
pub fn calc_vis_behind(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let start = args.long(mac);
    let area = mac.region(args.long(mac));
    let mut behind = false;
    mac.calc_vis_where(|w, structure| {
        if w == start {
            behind = true;
            return true;
        }
        behind && !structure.sect(&area).is_empty()
    });
    Ok(Answer::Nothing)
}

/// `SaveUpdate`: whether painting a window adds its content to its update
/// region.
const SAVE_UPDATE: u32 = 0x9DA;

/// `DrawNew(window, update)` (`$A90F`): where the window's regions differ
/// from those `SaveOld` kept -- or, the window hidden, where they were --
/// the window painted, its content added to its update region only if
/// `update`; the windows behind and the desktop painted there; the visible
/// regions worked out again; the copies disposed of, the globals left
/// [read out: the Plus ROM's, at $41143C; measured: `saveold`].
pub fn draw_new(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    let update = args.boolean(mac);
    let (structure, content) = (mac.long(OLD_STRUCTURE), mac.long(OLD_CONTENT));
    let mut old_s = mac.region(structure);
    let mut old_c = mac.region(content);
    if mac.flag(w, VISIBLE) {
        old_s = old_s.xor(&mac.region(mac.long(w + STRUC_RGN)));
        old_c = old_c.xor(&mac.region(mac.long(w + CONT_RGN)));
    }
    let area = old_c.union(&old_s);
    mac.paint_one(w, &area, update)?;
    let next = mac.long(w + NEXT_WINDOW);
    mac.paint_behind_from(next, &area)?;
    mac.calc_vis();
    for h in [structure, content] {
        mac.dispose_handle_of(h);
    }
    Ok(Answer::Nothing)
}

/// `ClipAbove(window)` (`$A90B`): the Window Manager port's clip -- as it
/// is, not reset -- held to the desktop, less the windows in front of
/// this one that are shown (nil: every one) [read out: the Plus ROM's, at
/// $4112D4; measured: `clipabove`].
pub fn clip_above(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    let wmgr = mac.long(lowmem::WMGR_PORT);
    let h = mac.long(wmgr + CLIP_RGN);
    let gray = mac.region(mac.long(GRAY_RGN));
    let clip = mac.region(h).sect(&gray).diff(&mac.in_front(w));
    mac.write_region(h, &clip);
    Ok(Answer::Nothing)
}
