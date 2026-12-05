//! The Control Manager: controls in guest memory, drawn and hit-tested by
//! their definition procedures -- the System's `CDEF` 0 (buttons, check
//! boxes, radio buttons) and 1 (scroll bars) -- run as guest code, as on a
//! Mac [measured: `controls`].
//!
//! A control is a handle: `nextControl`, `contrlOwner`, `contrlRect`,
//! `contrlVis` ($FF shown), `contrlHilite` (0, a part, or 255 inactive),
//! `contrlValue`, `contrlMin`, `contrlMax`, `contrlDefProc` (the `CDEF`'s
//! handle, the variation in its high byte), `contrlData`, `contrlAction`,
//! `contrlRfCon`, `contrlTitle`. A window's controls are a list from its
//! `controlList`, the newest first.
//!
//! Not yet: `TrackControl` and `DragControl` (the mouse), `GetNewControl`
//! from `CNTL` resources, colour tables.

use crate::dispatch::{Answer, Args};
use crate::mac::{Arg, Mac, Stop};
use crate::quickdraw::rect::Rect;

// A control's fields.
const NEXT: u32 = 0;
const OWNER: u32 = 4;
const RECT: u32 = 8;
const VIS: u32 = 16;
const HILITE: u32 = 17;
const VALUE: u32 = 18;
const MIN: u32 = 20;
const MAX: u32 = 22;
const DEF_PROC: u32 = 24;
const ACTION: u32 = 32;
const REF_CON: u32 = 36;
const TITLE: u32 = 40;

/// A window's `controlList`.
const CONTROL_LIST: u32 = 140;

// The definition procedure's messages.
const DRAW: u16 = 0;
const TEST: u16 = 1;
const INIT: u16 = 3;
const DISPOSE: u16 = 4;

/// `contrlHilite` for an inactive control.
const INACTIVE: u8 = 255;

impl Mac {
    fn ctl(&self, c: u32) -> u32 {
        self.deref(c)
    }

    fn ctl_word(&self, c: u32, at: u32) -> i16 {
        self.word(self.ctl(c) + at) as i16
    }

    fn set_ctl_word(&mut self, c: u32, at: u32, v: i16) {
        let p = self.ctl(c);
        self.set_word(p + at, v as u16);
    }

    /// A window's controls, as its list holds them (newest first).
    pub(crate) fn controls(&self, w: u32) -> Vec<u32> {
        let mut list = Vec::new();
        let mut c = self.long(w + CONTROL_LIST);
        while c != 0 && list.len() < 1000 {
            list.push(c);
            c = self.long(self.ctl(c) + NEXT);
        }
        list
    }

    /// Calls a control's definition procedure, in its owner's port: read in
    /// again if it was purged, and locked only while it runs, as the ROM
    /// calls it ($412E42-$412E68) [observed: the Mac's heap under Disk
    /// Copy, its `CDEF` 0 unlocked].
    fn call_cdef(&mut self, c: u32, message: u16, param: u32) -> Result<u32, Stop> {
        let proc = self.long(self.ctl(c) + DEF_PROC);
        let variant = (proc >> 24) as u16;
        let h = proc & 0x00FF_FFFF;
        if self.long(h) & 0x00FF_FFFF == 0 {
            self.load_resource_handle(h)?;
        }
        let flags = self.byte(h);
        self.set_byte(h, flags | crate::managers::memory::LOCKED);
        let code = self.deref(h);
        let owner = self.long(self.ctl(c) + OWNER);
        let saved = self.the_port();
        self.set_the_port(owner);
        let result = self.call_guest(
            code,
            &[
                Arg::Word(variant),
                Arg::Long(c),
                Arg::Word(message),
                Arg::Long(param),
            ],
            4,
        );
        let flags = self.byte(h);
        self.set_byte(h, flags & !crate::managers::memory::LOCKED);
        self.set_the_port(saved);
        result
    }

    /// A control drawn, if it is shown.
    pub(crate) fn draw_control(&mut self, c: u32) -> Result<(), Stop> {
        if self.byte(self.ctl(c) + VIS) != 0 {
            self.call_cdef(c, DRAW, 0)?;
        }
        Ok(())
    }

    /// A shown control taken off the screen: its rectangle erased in its
    /// owner, and added to the owner's update region.
    fn erase_control(&mut self, c: u32) {
        let owner = self.long(self.ctl(c) + OWNER);
        let r = self.rect(self.ctl(c) + RECT);
        let saved = self.the_port();
        self.set_the_port(owner);
        let shape = crate::quickdraw::region::Region::rect(r);
        self.erase_region_in_port(&shape);
        self.inval_local(&shape);
        self.set_the_port(saved);
    }

    /// The part of a control under a point (local), 0 for none: nothing for
    /// a hidden or inactive control [measured: `controls` `test`, `find`].
    fn test_control(&mut self, c: u32, v: i16, h: i16) -> Result<i16, Stop> {
        let p = self.ctl(c);
        if self.byte(p + VIS) == 0 || self.byte(p + HILITE) == INACTIVE {
            return Ok(0);
        }
        let point = (u32::from(v as u16) << 16) | u32::from(h as u16);
        Ok(self.call_cdef(c, TEST, point)? as i16)
    }
}

/// `GetCVariant(theControl): INTEGER` (`$A809`): its variation code, kept
/// in the high byte of its `contrlDefProc` [measured: `variant`; observed:
/// Action Files' order form].
pub fn get_c_variant(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    let p = mac.deref(c);
    Ok(Answer::Word(u16::from(mac.byte(p + DEF_PROC))))
}

/// `NewControl(theWindow, boundsRect, title, visible, value, min, max,
/// procID, refCon): ControlHandle` (`$A954`): put at the head of the
/// window's list, its definition procedure the System's `CDEF` `procID /
/// 16`, told to begin, and drawn if shown. The value is kept as given, even
/// outside the range [measured: `controls` `ctl` `made`].
pub fn new_control(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    let bounds = mac.rect(args.long(mac));
    let title = mac.pstring(args.long(mac));
    let visible = args.boolean(mac);
    let value = args.signed(mac);
    let min = args.signed(mac);
    let max = args.signed(mac);
    let proc_id = args.signed(mac);
    let ref_con = args.long(mac);
    let c = mac.make_control(
        w,
        bounds,
        &title,
        visible,
        [value, min, max],
        proc_id,
        ref_con,
    )?;
    Ok(Answer::Long(c))
}

impl Mac {
    /// `NewControl`'s work.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn make_control(
        &mut self,
        w: u32,
        bounds: Rect,
        title: &[u8],
        visible: bool,
        [value, min, max]: [i16; 3],
        proc_id: i16,
        ref_con: u32,
    ) -> Result<u32, Stop> {
        make_control_in(
            self,
            w,
            bounds,
            title,
            visible,
            [value, min, max],
            proc_id,
            ref_con,
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn make_control_in(
    mac: &mut Mac,
    w: u32,
    bounds: Rect,
    title: &[u8],
    visible: bool,
    [value, min, max]: [i16; 3],
    proc_id: i16,
    ref_con: u32,
) -> Result<u32, Stop> {
    let c = mac
        .new_handle_of(TITLE + 1 + title.len() as u32, true)
        .ok_or_else(|| Stop::Unsupported("NewControl: no room".into()))?;
    let cdef = mac
        .resource(*b"CDEF", proc_id >> 4)
        .ok_or_else(|| Stop::Unsupported(format!("NewControl: no CDEF {}", proc_id >> 4)))?;
    let p = mac.deref(c);
    mac.set_long(p + NEXT, mac.long(w + CONTROL_LIST));
    mac.set_long(w + CONTROL_LIST, c);
    mac.set_long(p + OWNER, w);
    mac.set_rect(p + RECT, bounds);
    mac.set_byte(p + VIS, if visible { 0xFF } else { 0 });
    mac.set_byte(p + HILITE, 0);
    mac.set_word(p + VALUE, value as u16);
    mac.set_word(p + MIN, min as u16);
    mac.set_word(p + MAX, max as u16);
    mac.set_long(
        p + DEF_PROC,
        ((proc_id as u32 & 15) << 24) | (cdef & 0x00FF_FFFF),
    );
    mac.set_long(p + REF_CON, ref_con);
    mac.set_byte(p + TITLE, title.len() as u8);
    mac.set_bytes(p + TITLE + 1, title);
    mac.call_cdef(c, INIT, 0)?;
    mac.draw_control(c)?;
    Ok(c)
}

/// `DisposeControl(theControl)` (`$A955`): taken off the screen, told to
/// end, out of its window's list, and given up.
pub fn dispose_control(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    dispose(mac, c)?;
    Ok(Answer::Nothing)
}

fn dispose(mac: &mut Mac, c: u32) -> Result<(), Stop> {
    if mac.byte(mac.ctl(c) + VIS) != 0 {
        mac.erase_control(c);
    }
    mac.call_cdef(c, DISPOSE, 0)?;
    let owner = mac.long(mac.ctl(c) + OWNER);
    let next = mac.long(mac.ctl(c) + NEXT);
    let list = mac.controls(owner);
    if let Some(i) = list.iter().position(|&x| x == c) {
        if i == 0 {
            mac.set_long(owner + CONTROL_LIST, next);
        } else {
            let before = mac.ctl(list[i - 1]);
            mac.set_long(before + NEXT, next);
        }
    }
    mac.dispose_handle_of(c);
    Ok(())
}

impl Mac {
    /// A window's controls let go as the window is: each told to end and
    /// given up, nothing erased.
    pub(crate) fn forget_controls(&mut self, w: u32) -> Result<(), Stop> {
        for c in self.controls(w) {
            self.call_cdef(c, DISPOSE, 0)?;
            self.dispose_handle_of(c);
        }
        self.set_long(w + CONTROL_LIST, 0);
        Ok(())
    }
}

/// `KillControls(theWindow)` (`$A956`): every one disposed of.
pub fn kill_controls(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    for c in mac.controls(w) {
        dispose(mac, c)?;
    }
    Ok(Answer::Nothing)
}

/// `ShowControl(theControl)` (`$A957`).
pub fn show_control(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    let p = mac.ctl(c);
    if mac.byte(p + VIS) == 0 {
        mac.set_byte(p + VIS, 0xFF);
        mac.draw_control(c)?;
    }
    Ok(Answer::Nothing)
}

/// `HideControl(theControl)` (`$A958`): `contrlVis` 0 [measured: `controls`
/// `moved`], its rectangle erased.
pub fn hide_control(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    let p = mac.ctl(c);
    if mac.byte(p + VIS) != 0 {
        mac.erase_control(c);
        mac.set_byte(p + VIS, 0);
    }
    Ok(Answer::Nothing)
}

impl Mac {
    /// A control shown, or hidden, as `ShowControl` and `HideControl` do.
    pub(crate) fn set_control_shown(&mut self, c: u32, shown: bool) -> Result<(), Stop> {
        let p = self.ctl(c);
        let now = self.byte(p + VIS) != 0;
        if shown && !now {
            self.set_byte(p + VIS, 0xFF);
            self.draw_control(c)?;
        } else if !shown && now {
            self.erase_control(c);
            self.set_byte(p + VIS, 0);
        }
        Ok(())
    }
}

/// A shown control changed: erased, changed, drawn again.
fn redrawn(mac: &mut Mac, c: u32, change: impl FnOnce(&mut Mac)) -> Result<(), Stop> {
    let shown = mac.byte(mac.ctl(c) + VIS) != 0;
    if shown {
        mac.erase_control(c);
    }
    change(mac);
    if shown {
        mac.draw_control(c)?;
    }
    Ok(())
}

/// `MoveControl(theControl, h, v)` (`$A959`): its top left made (h, v).
pub fn move_control(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    let (h, v) = (args.signed(mac), args.signed(mac));
    redrawn(mac, c, |mac| {
        let at = mac.ctl(c) + RECT;
        let mut r = mac.rect(at);
        r.offset(h - r.left, v - r.top);
        mac.set_rect(at, r);
    })?;
    Ok(Answer::Nothing)
}

/// `SizeControl(theControl, w, h)` (`$A95C`).
pub fn size_control(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    let (w, h) = (args.signed(mac), args.signed(mac));
    redrawn(mac, c, |mac| {
        let at = mac.ctl(c) + RECT;
        let r = mac.rect(at);
        mac.set_rect(at, Rect::new(r.left, r.top, r.left + w, r.top + h));
    })?;
    Ok(Answer::Nothing)
}

/// `HiliteControl(theControl, hiliteState)` (`$A95D`): drawn again in its
/// new state.
pub fn hilite_control(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    let state = args.word(mac) as u8;
    let p = mac.ctl(c);
    if mac.byte(p + HILITE) != state {
        mac.set_byte(p + HILITE, state);
        mac.draw_control(c)?;
    }
    Ok(Answer::Nothing)
}

/// `SetCtlValue(theControl, theValue)` (`$A963`): held to the range
/// [measured: `controls` `values`], and drawn again.
pub fn set_ctl_value(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    let v = args.signed(mac);
    let (min, max) = (mac.ctl_word(c, MIN), mac.ctl_word(c, MAX));
    let v = v.min(max).max(min);
    if v != mac.ctl_word(c, VALUE) {
        mac.set_ctl_word(c, VALUE, v);
        mac.draw_control(c)?;
    }
    Ok(Answer::Nothing)
}

/// `SetCtlMin` (`$A964`) and `SetCtlMax` (`$A965`): the value kept as it
/// is, though outside the range [measured: `controls` `values` 11].
fn set_limit(mac: &mut Mac, args: &mut Args, at: u32) -> Result<Answer, Stop> {
    let c = args.long(mac);
    let v = args.signed(mac);
    mac.set_ctl_word(c, at, v);
    mac.draw_control(c)?;
    Ok(Answer::Nothing)
}

pub fn set_ctl_min(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    set_limit(mac, args, MIN)
}

pub fn set_ctl_max(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    set_limit(mac, args, MAX)
}

fn get(mac: &mut Mac, args: &mut Args, at: u32) -> Answer {
    let c = args.long(mac);
    Answer::Word(mac.ctl_word(c, at) as u16)
}

/// `GetCtlValue` (`$A960`).
#[allow(clippy::unnecessary_wraps)]
pub fn get_ctl_value(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    Ok(get(mac, args, VALUE))
}

/// `GetCtlMin` (`$A961`).
#[allow(clippy::unnecessary_wraps)]
pub fn get_ctl_min(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    Ok(get(mac, args, MIN))
}

/// `GetCtlMax` (`$A962`).
#[allow(clippy::unnecessary_wraps)]
pub fn get_ctl_max(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    Ok(get(mac, args, MAX))
}

/// `GetCRefCon` (`$A95A`).
pub fn get_c_ref_con(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    Ok(Answer::Long(mac.long(mac.ctl(c) + REF_CON)))
}

/// `SetCRefCon` (`$A95B`).
pub fn set_c_ref_con(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    let v = args.long(mac);
    let p = mac.ctl(c);
    mac.set_long(p + REF_CON, v);
    Ok(Answer::Nothing)
}

/// `GetCtlAction` (`$A96A`).
pub fn get_ctl_action(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    Ok(Answer::Long(mac.long(mac.ctl(c) + ACTION)))
}

/// `SetCtlAction` (`$A96B`).
pub fn set_ctl_action(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    let v = args.long(mac);
    let p = mac.ctl(c);
    mac.set_long(p + ACTION, v);
    Ok(Answer::Nothing)
}

/// `GetCTitle(theControl, VAR title)` (`$A95E`).
pub fn get_c_title(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    let out = args.long(mac);
    let title = mac.pstring(mac.ctl(c) + TITLE);
    mac.set_byte(out, title.len() as u8);
    mac.set_bytes(out + 1, &title);
    Ok(Answer::Nothing)
}

/// `SetCTitle(theControl, title)` (`$A95F`): drawn again.
pub fn set_c_title(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    let title = mac.pstring(args.long(mac));
    redrawn(mac, c, |mac| {
        mac.resize_handle(c, TITLE + 1 + title.len() as u32);
        let p = mac.ctl(c);
        mac.set_byte(p + TITLE, title.len() as u8);
        mac.set_bytes(p + TITLE + 1, &title);
    })?;
    Ok(Answer::Nothing)
}

/// `DrawControls(theWindow)` (`$A969`): every shown control, oldest first.
pub fn draw_controls(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    for c in mac.controls(w).into_iter().rev() {
        mac.draw_control(c)?;
    }
    Ok(Answer::Nothing)
}

/// `UpdtControl(theWindow, updateRgn)` (`$A953`, `UpdateControls`): as
/// `DrawControls`, but only the controls whose rectangle `RectInRgn` finds
/// in the region, local to the window [read out: the Plus ROM, $41324E,
/// `DrawControls`' own loop with the test].
pub fn update_controls(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let w = args.long(mac);
    let rgn = mac.region(args.long(mac));
    for c in mac.controls(w).into_iter().rev() {
        let r = mac.rect(mac.deref(c) + 8);
        if rgn.touches(r) {
            mac.draw_control(c)?;
        }
    }
    Ok(Answer::Nothing)
}

/// `Draw1Control(theControl)` (`$A96D`).
pub fn draw1_control(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    mac.draw_control(c)?;
    Ok(Answer::Nothing)
}

/// `TestControl(theControl, thePoint): INTEGER` (`$A966`).
pub fn test_control(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    let point = args.long(mac);
    let part = mac.test_control(c, (point >> 16) as i16, point as i16)?;
    Ok(Answer::Word(part as u16))
}

/// `FindControl(thePoint, theWindow, VAR whichControl): INTEGER`
/// (`$A96C`): the first control in the list with a part under the point
/// (local), and the part; nil and 0 for none [measured: `controls`
/// `find`].
pub fn find_control(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let point = args.long(mac);
    let w = args.long(mac);
    let var = args.long(mac);
    let (v, h) = ((point >> 16) as i16, point as i16);
    for c in mac.controls(w) {
        let part = mac.test_control(c, v, h)?;
        if part != 0 {
            mac.set_long(var, c);
            return Ok(Answer::Word(part as u16));
        }
    }
    mac.set_long(var, 0);
    Ok(Answer::Word(0))
}

// The definition procedure's tracking messages.
const POS: u16 = 5;
const THUMB: u16 = 6;

/// The thumb's part codes begin here.
const IN_THUMB: i16 = 129;

impl Mac {
    /// The mouse, local to a window's port.
    fn mouse_in(&self, w: u32) -> (i16, i16) {
        let m = self.long(0x830);
        let bounds = self.rect(w + 8);
        ((m >> 16) as i16 + bounds.top, m as i16 + bounds.left)
    }

    fn set_hilite(&mut self, c: u32, state: u8) -> Result<(), Stop> {
        let p = self.ctl(c);
        if self.byte(p + HILITE) != state {
            self.set_byte(p + HILITE, state);
            self.draw_control(c)?;
        }
        Ok(())
    }

    /// `TrackControl`'s work: see `track_control`.
    pub(crate) fn track(&mut self, c: u32, v: i16, h: i16, action: u32) -> Result<i16, Stop> {
        let part = self.test_control(c, v, h)?;
        if part == 0 {
            return Ok(0);
        }
        let owner = self.long(self.ctl(c) + OWNER);
        if part >= IN_THUMB {
            // The thumb: its limits from the definition procedure, given
            // the point pressed; dragged until the button comes up.
            let info = self
                .scratch_allocate(18)
                .ok_or_else(|| Stop::Unsupported("TrackControl: no room".into()))?;
            self.set_word(info, v as u16);
            self.set_word(info + 2, h as u16);
            self.call_cdef(c, THUMB, info)?;
            let (limit, slop, axis) = (self.rect(info), self.rect(info + 8), self.word(info + 16));
            self.dispose_block(info);
            while self.button_down() {
                self.idle(1)?;
            }
            let (ev, eh) = self.mouse_in(owner);
            let inside =
                |r: Rect, v: i16, h: i16| v >= r.top && v < r.bottom && h >= r.left && h < r.right;
            if !inside(slop, ev, eh) {
                return Ok(0);
            }
            let ev = ev.clamp(limit.top, (limit.bottom - 1).max(limit.top));
            let eh = eh.clamp(limit.left, (limit.right - 1).max(limit.left));
            let dv = if axis == 1 { 0 } else { ev - v };
            let dh = if axis == 2 { 0 } else { eh - h };
            self.call_cdef(c, POS, (u32::from(dv as u16) << 16) | u32::from(dh as u16))?;
            return Ok(part);
        }
        // Any other part: highlighted while the mouse is in it.
        self.set_hilite(c, part as u8)?;
        loop {
            self.idle(1)?;
            let (mv, mh) = self.mouse_in(owner);
            let now = self.test_control(c, mv, mh)?;
            self.set_hilite(c, if now == part { part as u8 } else { 0 })?;
            if action != 0 && now == part {
                self.call_guest(action, &[Arg::Long(c), Arg::Word(part as u16)], 0)?;
            }
            if !self.button_down() {
                self.set_hilite(c, 0)?;
                return Ok(if now == part { part } else { 0 });
            }
        }
    }
}

/// `TrackControl(theControl, startPt, actionProc): INTEGER` (`$A968`): the
/// control followed while the button is down [measured: `trackcontrol`].
///
/// A button, check box, arrow or page: the part highlighted while the mouse
/// is in it -- the action procedure called each pass it is -- and the part
/// the answer if the button comes up in it, else 0; the value left to the
/// application. A thumb: dragged, its limits (`thumbCntl`) given by the
/// definition procedure; let go outside its slop rect, nothing moves and
/// the answer is 0; else the offset, pinned to its limits along its axis,
/// is given to the definition procedure (`posCntl`), which sets the value.
pub fn track_control(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.long(mac);
    let point = args.long(mac);
    let action = args.long(mac);
    let part = mac.track(c, (point >> 16) as i16, point as i16, action)?;
    Ok(Answer::Word(part as u16))
}

/// `GetNewControl(controlID, theWindow): ControlHandle` (`$A9BE`): the
/// `CNTL` resource made a control -- its rectangle, value, visibility,
/// maximum, minimum, definition, reference and title, in that order
/// [documented: Inside Macintosh I-321]; nil where there is none.
pub fn get_new_control(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    let w = args.long(mac);
    let Some(h) = mac.resource(*b"CNTL", id) else {
        return Ok(Answer::Long(0));
    };
    let p = mac.deref(h);
    let bounds = mac.rect(p);
    let value = mac.word(p + 8) as i16;
    let visible = mac.byte(p + 10) != 0;
    let max = mac.word(p + 12) as i16;
    let min = mac.word(p + 14) as i16;
    let proc_id = mac.word(p + 16) as i16;
    let ref_con = mac.long(p + 18);
    let title = mac.pstring(p + 22);
    let c = mac.make_control(
        w,
        bounds,
        &title,
        visible,
        [value, min, max],
        proc_id,
        ref_con,
    )?;
    Ok(Answer::Long(c))
}
