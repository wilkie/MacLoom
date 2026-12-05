//! The System Error Handler's alert: "Sorry, a system error occurred." --
//! what a Plus shows when a program takes a trap it lacks, or calls
//! `SysError`, drawn from the System file's `DSAT` resources as the ROM
//! draws it [observed: the screens of `MacBrickOut` and `MegaSimpsonHomer`, the
//! same as the Mac's].
//!
//! A `DSAT` is a count of records, each an ID, a length and its data:
//!
//! - an alert (ID the error, or $7FFF for any other): its first and second
//!   texts, its icon, its procedure and its buttons, each a record's ID (0
//!   for none);
//! - a text: where it begins (`v`, `h`) and a C string, `/` beginning a new
//!   line;
//! - an icon: its rectangle and its 32 by 32 bits;
//! - a procedure: 68000 code, run with the error in `DSErrCode` -- the
//!   System's draws the error's name ("unimplemented trap") under the first
//!   text;
//! - buttons: a count, then each's title (a text record's ID: a string
//!   alone), its rectangle and its procedure.
//!
//! The alert's box is `DSAlertRect` (64, 32, 190, 480): erased, framed, and
//! framed again three pixels in with a pen two pixels square [measured: the
//! Mac's screen]. The System's error alerts are its `DSAT` 2 (0 holds the
//! startup alerts). The ROM's code draws the box, texts, icon and buttons;
//! MacLoom draws them itself and runs only the System's procedure as guest
//! code. Not yet: the buttons' procedures (the run ends at the alert, as the
//! Mac waits there for Restart), a text's further lines' spacing beyond
//! [inferred] 16 pixels.

use crate::mac::{Mac, Stop};
use crate::managers::picture::P;
use crate::quickdraw::rect::Rect;

/// `ResumeProc`, as `InitDialogs` sets it.
const RESUME_PROC: u32 = 0xA8C;
/// `DSErrCode`: the error being shown.
const DS_ERR_CODE: u32 = 0xAF0;
/// The alert's box (`DSAlertRect`, as a Plus leaves it).
const DS_ALERT_RECT: Rect = Rect {
    top: 64,
    left: 32,
    bottom: 190,
    right: 480,
};
/// The `DSAT`s: the startup's alerts, and the system errors'.
pub(crate) const STARTUP: i16 = 0;
const SYSTEM_ERRORS: i16 = 2;
/// The startup alert "Welcome to Macintosh." in `DSAT` 0.
pub(crate) const WELCOME: i16 = 40;
/// The alert for any error without its own.
const ANY_ERROR: i16 = 0x7FFF;

/// A `DSAT`'s records, by ID.
fn records(data: &[u8]) -> Vec<(i16, Vec<u8>)> {
    let word = |at: usize| {
        data.get(at..at + 2)
            .map_or(0, |b| u16::from_be_bytes([b[0], b[1]]))
    };
    let n = word(0);
    let mut at = 2;
    let mut out = Vec::new();
    for _ in 0..n {
        let id = word(at) as i16;
        let len = usize::from(word(at + 2));
        let Some(body) = data.get(at + 4..at + 4 + len) else {
            break;
        };
        out.push((id, body.to_vec()));
        at += 4 + len;
    }
    out
}

fn word_at(b: &[u8], at: usize) -> i16 {
    b.get(at..at + 2)
        .map_or(0, |x| i16::from_be_bytes([x[0], x[1]]))
}

/// A rectangle as QuickDraw keeps one: top, left, bottom, right.
fn rect_at(b: &[u8], at: usize) -> Rect {
    Rect::new(
        word_at(b, at + 2),
        word_at(b, at),
        word_at(b, at + 6),
        word_at(b, at + 4),
    )
}

impl Mac {
    /// The alert for error `id` drawn on the screen, where the System has
    /// one and the program has QuickDraw; then the run stops, as the Mac
    /// waits there.
    pub(crate) fn system_error(&mut self, id: i16) -> Stop {
        if let Err(stop) = self.draw_ds_alert(SYSTEM_ERRORS, id) {
            return stop;
        }
        Stop::SysError(id)
    }

    /// Alert `id` of the System's `DSAT` `dsat` drawn: an error's (2) or
    /// the startup's (0).
    pub(crate) fn draw_ds_alert(&mut self, dsat: i16, id: i16) -> Result<(), Stop> {
        let Some(dsat) = self
            .system
            .as_ref()
            .and_then(|s| s.get(macloom_rsrc::OsType(*b"DSAT"), dsat))
            .map(|r| r.data.clone())
        else {
            return Ok(());
        };
        let saved_regs = self.cpu.registers.clone();
        // QuickDraw's globals, which a port is made from: always the
        // handler's own, A5 pointed at them, `InitGraf` called on them,
        // `QDExist` ($8F3) kept as it was -- never the program's, which
        // before its own `InitGraf` may be anything [read out: the Plus
        // ROM, $401234; observed: the Fallout character editor's address
        // error, and AutoCat's, its A5 world unpacked but not yet set up].
        let world = self.scratch(&[0; 4 + 206])?;
        self.set_long(world, world + 4 + 202);
        self.cpu.registers.a[5] = world;
        let qd_exist = self.byte(0x8F3);
        self.call_with(0xA86E, &[P::L(world + 4 + 202)])?; // InitGraf
        self.set_byte(0x8F3, qd_exist);
        let records = records(&dsat);
        let find = |rid: i16| {
            records
                .iter()
                .find(|(r, _)| *r == rid)
                .map(|(_, b)| b.clone())
        };
        let Some(alert) = find(id).or_else(|| find(ANY_ERROR)) else {
            return Ok(());
        };
        self.set_word(DS_ERR_CODE, id as u16);

        let saved_port = self.the_port();
        let port = self.scratch(&[0; 108])?;
        crate::managers::quickdraw::open_port_at(self, port)?;
        let rect = self.scratch(&rect_bytes(DS_ALERT_RECT))?;
        self.call_with(0xA8A3, &[P::L(rect)])?; // EraseRect
        self.call_with(0xA8A1, &[P::L(rect)])?; // FrameRect
        let mut inner = DS_ALERT_RECT;
        inner.inset(3, 3);
        self.set_bytes(rect, &rect_bytes(inner));
        self.call_with(0xA89B, &[P::W(2), P::W(2)])?; // PenSize
        self.call_with(0xA8A1, &[P::L(rect)])?; // FrameRect
        self.call_with(0xA89E, &[])?; // PenNormal

        for k in 0..2 {
            let text_id = word_at(&alert, 2 * k);
            if let Some(text) = (text_id != 0).then(|| find(text_id)).flatten() {
                self.draw_ds_text(&text)?;
            }
        }
        if let Some(icon) = (word_at(&alert, 4) != 0)
            .then(|| find(word_at(&alert, 4)))
            .flatten()
        {
            self.draw_ds_icon(&icon, port)?;
        }
        if let Some(code) = (word_at(&alert, 6) != 0)
            .then(|| find(word_at(&alert, 6)))
            .flatten()
        {
            let at = self.scratch(&code)?;
            self.call_guest(at, &[], 0)?;
        }
        // With a resume procedure (`InitDialogs`'), the buttons the next
        // record has -- the System's adds Continue [read out: the Plus
        // ROM, `$4012BE`; observed: Analytica's unimplemented trap].
        let mut buttons_id = word_at(&alert, 8);
        if buttons_id != 0 && self.long(RESUME_PROC) != 0 {
            buttons_id += 1;
        }
        if let Some(buttons) = (buttons_id != 0).then(|| find(buttons_id)).flatten() {
            let n = word_at(&buttons, 0).max(0) as usize;
            for b in 0..n {
                let at = 2 + 12 * b;
                // A title is its characters alone, padded to a word with a
                // space.
                let mut title = find(word_at(&buttons, at)).unwrap_or_default();
                while matches!(title.last(), Some(b' ' | 0)) {
                    title.pop();
                }
                let r = rect_at(&buttons, at + 2);
                self.draw_ds_button(&title, r)?;
            }
            // The arrow, shown -- a hidden cursor too -- for the buttons to
            // be clicked [read out: the Plus ROM, `$4013DC`; observed:
            // Analytica's].
            let arrow = self.long(self.cpu.registers.a[5]).wrapping_sub(108);
            self.call_with(0xA851, &[P::L(arrow)])?; // SetCursor
            self.call_with(0xA853, &[])?; // ShowCursor
        }
        self.set_the_port(saved_port);
        self.cpu.registers = saved_regs;
        Ok(())
    }

    /// A text record drawn: each line from where it begins, the next 16
    /// pixels down.
    fn draw_ds_text(&mut self, text: &[u8]) -> Result<(), Stop> {
        let (v, h) = (word_at(text, 0), word_at(text, 2));
        let body = text.get(4..).unwrap_or(&[]);
        let body = &body[..body.iter().position(|&c| c == 0).unwrap_or(body.len())];
        for (i, line) in body.split(|&c| c == b'/').enumerate() {
            self.draw_text_at(h, v + 16 * i as i16, line)?;
        }
        Ok(())
    }

    /// An icon record's bits copied into its rectangle.
    fn draw_ds_icon(&mut self, icon: &[u8], port: u32) -> Result<(), Stop> {
        let r = rect_at(icon, 0);
        let bits = icon.get(8..8 + 128).unwrap_or(&[]);
        let base = self.scratch(bits)?;
        let mut map = base.to_be_bytes().to_vec();
        map.extend_from_slice(&4u16.to_be_bytes());
        map.extend_from_slice(&rect_bytes(Rect::new(0, 0, 32, 32)));
        let bitmap = self.scratch(&map)?;
        self.copy_bits_at(bitmap, port + 2, Rect::new(0, 0, 32, 32), r, 0, 0);
        self.free(bitmap);
        self.free(base);
        Ok(())
    }

    /// A button: its title drawn from 4 right of its rectangle's left and
    /// 14 below its top, then the rectangle's rounded frame (16 by 16)
    /// [read out: the Plus ROM, `$4013B0`].
    fn draw_ds_button(&mut self, title: &[u8], r: Rect) -> Result<(), Stop> {
        self.draw_text_at(r.left + 4, r.top + 14, title)?;
        let rect = self.scratch(&rect_bytes(r))?;
        self.call_with(0xA8B0, &[P::L(rect), P::W(16), P::W(16)])?; // FrameRoundRect
        self.free(rect);
        Ok(())
    }
}

fn rect_bytes(r: Rect) -> Vec<u8> {
    [r.top, r.left, r.bottom, r.right]
        .iter()
        .flat_map(|v| v.to_be_bytes())
        .collect()
}
