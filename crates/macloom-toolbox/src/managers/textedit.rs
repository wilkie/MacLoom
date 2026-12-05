//! TextEdit, as far as `TextBox`: text broken into lines to fit a width,
//! each justified and drawn [measured: `textbox`].
//!
//! TextEdit is ROM code with no definition procedure to run, so its rules
//! are MacLoom's own, fitted to the oracle's records. Not yet: edit
//! records (`TENew`, `TEKey`, `TEClick`, selection, the caret, scrolling).

use crate::dispatch::{Answer, Args};
use crate::mac::{Mac, Stop};
use crate::quickdraw::rect::Rect;
use crate::quickdraw::region::Region;

const RETURN: u8 = b'\r';

/// A line of text: where it starts and ends, and whether it ended because
/// the next character would not fit.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Line {
    pub start: usize,
    pub end: usize,
    pub wrapped: bool,
}

/// The left and right of the rectangle TextEdit erases a line by: edge to
/// edge, the view clipping it [measured: `grafprocs`].
const LINE_EDGE: i16 = 32766;

impl Mac {
    /// A text broken into lines to fit `width` in the current font
    /// [measured: `tebreaks`, all 1818 records: every break of nine texts
    /// at every width from 16 to 216, in Chicago 12 and Geneva 9]:
    ///
    /// - a letter stays on the line while its middle is left of `width - 1`
    ///   -- the edge found as `PixelToChar` finds a click;
    /// - a space, a return, or the end of the text stays while its left edge
    ///   is inside the width; a run of spaces hangs once its first stays,
    ///   and the end past hanging spaces is not measured; a return that
    ///   stays ends its line;
    /// - what does not stay begins the next line: a letter from the start
    ///   of its word, the rest from the start of the word before them --
    ///   unless that word began the line, which then breaks where it
    ///   stopped.
    pub(crate) fn lines(&mut self, text: &[u8], width: i16) -> Result<Vec<Line>, Stop> {
        self.lines_by(text, width, &mut |mac: &mut Self, a, b| {
            mac.text_width(&text[a..b])
        })
    }

    /// `lines`, the text's widths by `measure` (from one offset to
    /// another): a styled record's, run by run.
    pub(crate) fn lines_by(
        &mut self,
        text: &[u8],
        width: i16,
        measure: &mut dyn FnMut(&mut Self, usize, usize) -> Result<i16, Stop>,
    ) -> Result<Vec<Line>, Stop> {
        let letter = |c: u8| c != b' ' && c != RETURN;
        let mut lines = Vec::new();
        let mut start = 0;
        while start < text.len() {
            let end;
            let wrapped;
            let mut i = start;
            loop {
                let c = text.get(i).copied();
                let fits = match c {
                    Some(b' ') => {
                        if i > start && text[i - 1] == b' ' {
                            i += 1;
                            continue;
                        }
                        measure(self, start, i)? < width
                    }
                    Some(RETURN) | None => {
                        let hanging = c.is_none() && i > start && text[i - 1] == b' ';
                        if hanging || measure(self, start, i)? < width {
                            end = if c.is_none() { text.len() } else { i + 1 };
                            // Spaces hanging past the edge, at the end.
                            wrapped = hanging && measure(self, start, i)? > width;
                            break;
                        }
                        false
                    }
                    Some(ch) => {
                        let left = measure(self, start, i)?;
                        let adv = measure(self, i, i + 1)?;
                        let _ = ch;
                        2 * i32::from(left) + i32::from(adv) < 2 * i32::from(width) - 2
                    }
                };
                if !fits {
                    wrapped = true;
                    let mut j = i;
                    if !c.is_some_and(letter) {
                        while j > start && text[j - 1] == b' ' {
                            j -= 1;
                        }
                    }
                    while j > start && letter(text[j - 1]) {
                        j -= 1;
                    }
                    end = if j > start { j } else { i.max(start + 1) };
                    break;
                }
                i += 1;
            }
            lines.push(Line {
                start,
                end,
                wrapped,
            });
            start = end;
        }
        Ok(lines)
    }
}

/// `TEInit` (`$A9CC`): TextEdit's hooks set (`TE_HOOK_ADDRESS`), which
/// the boot leaves -1 and a launch leaves as they were [measured:
/// `altscreen` `hook`, `lowmem`].
pub fn te_init(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    mac.set_long(
        macloom_machine::lowmem::TE_DO_TEXT,
        crate::mac::TE_HOOK_ADDRESS,
    );
    mac.set_long(
        macloom_machine::lowmem::TE_RECAL,
        crate::mac::TE_HOOK_ADDRESS,
    );
    // The TextEdit scrap: empty, `TEScrpLength` nought, `TEScrpHandle` a
    // handle of nothing [read out: the Plus ROM's `TEInit`, $41609A].
    mac.set_word(0xAB0, 0);
    let scrap = mac.new_handle_of(0, false).unwrap_or(0);
    mac.set_long(0xAB4, scrap);
    Ok(Answer::Nothing)
}

impl Mac {
    /// TextEdit's hooks, before work that goes through them: with no
    /// `TEInit` they are -1, and the ROM's return through `TERecal` an
    /// address error [observed: Vanlandingham's `TextBox`, the Mac's
    /// saved frame an RTS to $FFFFFFFF].
    pub(crate) fn te_hooks(&mut self) -> Result<(), Stop> {
        if self.long(macloom_machine::lowmem::TE_RECAL) & 1 != 0
            || self.long(macloom_machine::lowmem::TE_DO_TEXT) & 1 != 0
        {
            return Err(self.system_error(2));
        }
        Ok(())
    }
}

/// `TETextBox(text, length, box, just)` (`$A9CE`, `TextBox`): the box
/// erased, the text broken into lines to fit it (`Mac::lines`), each
/// drawn at the box's left -- or centred, or at its right -- its first
/// baseline the box's top and the font's ascent, the rest a line height
/// (ascent, descent and leading) apart, clipped to the box.
pub fn text_box(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    mac.te_hooks()?;
    let text_at = args.long(mac);
    let len = args.long(mac);
    let r = mac.rect(args.long(mac));
    let just = args.signed(mac);
    let text = mac.bytes(text_at, len as usize);
    mac.text_box(&text, r, just)?;
    Ok(Answer::Nothing)
}

impl Mac {
    /// `TextBox`'s work, in the current port.
    pub(crate) fn text_box(&mut self, text: &[u8], r: Rect, just: i16) -> Result<(), Stop> {
        text_box_in(self, text, r, just)
    }
}

fn text_box_in(mac: &mut Mac, text: &[u8], r: Rect, just: i16) -> Result<(), Stop> {
    let port = mac.the_port();
    let box_rgn = Region::rect(r);
    mac.erase_region_in_port(&box_rgn);
    let clip_h = mac.long(port + 28);
    let saved_clip = mac.region(clip_h);
    mac.write_region(clip_h, &saved_clip.sect(&box_rgn));

    let [ascent, descent, _, leading] = mac.font_info()?;
    let line_height = ascent + descent + leading;
    let width = r.right - r.left;
    let mut lines = mac.lines(text, width)?;
    if lines.is_empty() {
        lines.push(Line {
            start: 0,
            end: 0,
            wrapped: false,
        });
    }
    let count = lines.len();
    for (n, l) in lines.into_iter().enumerate() {
        let mut line = &text[l.start..l.end];
        if line.last() == Some(&RETURN) {
            line = &line[..line.len() - 1];
        }
        // Right justified, trailing spaces are left out -- but for a text of
        // one line that does not pass the edge -- and centring counts them
        // always [measured: `textbox` 1, 3 and 5; the last line of several
        // from one case only, "s     " in 40].
        let mut measured = line;
        if just == -1 && (l.wrapped || count > 1) {
            while measured.last() == Some(&b' ') {
                measured = &measured[..measured.len() - 1];
            }
        }
        let w = mac.text_width(measured)?;
        let h = match just {
            1 => r.left + (width - w + 1).div_euclid(2),
            -1 => r.right - w,
            _ => r.left + 1,
        };
        let v = r.top + ascent + line_height * n as i16;
        mac.draw_text_at(h, v, line)?;
    }

    mac.write_region(clip_h, &saved_clip);
    Ok(())
}

// A TE record's fields (Inside Macintosh I, "TextEdit") [documented].
const DEST_RECT: u32 = 0;
const VIEW_RECT: u32 = 8;
const LINE_HEIGHT: u32 = 24;
const FONT_ASCENT: u32 = 26;
const SEL_START: u32 = 32;
const SEL_END: u32 = 34;
const TE_LENGTH: u32 = 60;
const H_TEXT: u32 = 62;
const TX_FONT: u32 = 74;
const TX_FACE: u32 = 76;
const TX_MODE: u32 = 78;
const TX_SIZE: u32 = 80;
const IN_PORT: u32 = 82;
const N_LINES: u32 = 94;
const LINE_STARTS: u32 = 96;
/// A new record's size, room for four line starts: the System's `TENew`
/// ($D906) [measured: `tesize`].
const TE_REC_SIZE: u32 = 104;

// The same in a GrafPort.
const PORT_TX_FONT: u32 = 68;
const PORT_TX_FACE: u32 = 70;
const PORT_TX_MODE: u32 = 72;
const PORT_TX_SIZE: u32 = 74;

impl Mac {
    /// Whether a record is styled (`TEStylNew`'s): `txSize` -1, its style
    /// handle in `txFont` and `txFace`.
    pub(crate) fn te_styled(&self, h: u32) -> bool {
        self.word(self.deref(h) + TX_SIZE) as i16 == -1
    }

    /// A styled record's first run's style, as an address in its style
    /// table.
    fn te_first_style(&self, h: u32) -> u32 {
        let sh = self.long(self.deref(h) + TX_FONT);
        let p = self.deref(sh);
        let index = u32::from(self.word(p + 22));
        let index = if index == 0xFFFF { 0 } else { index };
        self.deref(self.long(p + 4)) + 18 * index
    }

    /// The font, face and size a record's text is in: its own, or a styled
    /// record's first style's -- the one it is laid out and drawn in
    /// (per-run styles not yet: a known gap, `testyle`).
    fn te_style(&self, h: u32) -> (u16, u8, u16) {
        let te = self.deref(h);
        if self.te_styled(h) {
            let st = self.te_first_style(h);
            (self.word(st + 6), self.byte(st + 8), self.word(st + 10))
        } else {
            (
                self.word(te + TX_FONT),
                self.byte(te + TX_FACE),
                self.word(te + TX_SIZE),
            )
        }
    }

    /// A styled record's runs: each its start, end and style (an address in
    /// its style table), to the end of the text.
    fn te_runs(&self, h: u32) -> Vec<(usize, usize, u32)> {
        let sh = self.long(self.deref(h) + TX_FONT);
        let p = self.deref(sh);
        let n = u32::from(self.word(p));
        let table = self.deref(self.long(p + 4));
        let len = usize::from(self.word(self.deref(h) + TE_LENGTH));
        (0..n)
            .map(|i| {
                let start = usize::from(self.word(p + 20 + 4 * i));
                let end = if i + 1 < n {
                    usize::from(self.word(p + 24 + 4 * i))
                } else {
                    len
                };
                let index = u32::from(self.word(p + 22 + 4 * i));
                (start, end.max(start), table + 18 * index)
            })
            .collect()
    }

    /// `f` with the current port's text in a style table entry's font,
    /// face and size.
    fn in_style<T>(
        &mut self,
        h: u32,
        st: u32,
        f: impl FnOnce(&mut Self) -> Result<T, Stop>,
    ) -> Result<T, Stop> {
        let te = self.deref(h);
        let port = self.long(te + IN_PORT);
        let saved_port = self.the_port();
        self.set_the_port(port);
        let saved = self.bytes(port + PORT_TX_FONT, 8);
        self.set_word(port + PORT_TX_FONT, self.word(st + 6));
        self.set_word(port + PORT_TX_FACE, u16::from(self.byte(st + 8)) << 8);
        self.set_word(port + PORT_TX_SIZE, self.word(st + 10));
        let result = f(self);
        self.set_bytes(port + PORT_TX_FONT, &saved);
        self.set_the_port(saved_port);
        result
    }

    /// The width of a record's text from `a` to `b`: in its font; a styled
    /// record's run by run, each in its own style.
    #[allow(clippy::many_single_char_names)]
    pub(crate) fn te_width(
        &mut self,
        h: u32,
        text: &[u8],
        a: usize,
        b: usize,
    ) -> Result<i16, Stop> {
        let b = b.min(text.len());
        if a >= b {
            return Ok(0);
        }
        if !self.te_styled(h) {
            return self.in_te_font(h, |mac| mac.text_width(&text[a..b]));
        }
        let mut w = 0;
        for (rs, re, st) in self.te_runs(h) {
            let (x, y) = (rs.max(a), re.min(b));
            if x < y {
                w += self.in_style(h, st, |mac| mac.text_width(&text[x..y]))?;
            }
        }
        Ok(w)
    }

    /// Each line's top, height and ascent: a plain record's all its own; a
    /// styled record's each the tallest of the styles on it.
    pub(crate) fn te_line_boxes(&self, h: u32) -> Vec<(i16, i16, i16)> {
        let te = self.deref(h);
        let dest = self.rect(te + DEST_RECT);
        let n = usize::from(self.word(te + N_LINES));
        let starts: Vec<usize> = (0..=n)
            .map(|i| usize::from(self.word(te + LINE_STARTS + 2 * i as u32)))
            .collect();
        let runs = if self.te_styled(h) {
            self.te_runs(h)
        } else {
            Vec::new()
        };
        let mut top = dest.top;
        let mut out = Vec::with_capacity(n);
        for i in 0..n.max(1) {
            let (height, ascent) = if runs.is_empty() {
                (self.te_line_height(h), self.te_ascent(h))
            } else {
                let (ls, le) = (
                    starts.get(i).copied().unwrap_or(0),
                    starts.get(i + 1).copied().unwrap_or(0),
                );
                let le = le.max(ls + 1);
                runs.iter()
                    .filter(|&&(rs, re, _)| rs < le && (re > ls || rs == ls))
                    .fold((0i16, 0i16), |(hh, aa), &(_, _, st)| {
                        (
                            hh.max(self.word(st + 2) as i16),
                            aa.max(self.word(st + 4) as i16),
                        )
                    })
            };
            out.push((top, height, ascent));
            top += height;
        }
        out
    }

    /// Its lines' height: its own, or a styled record's first style's.
    pub(crate) fn te_line_height(&self, h: u32) -> i16 {
        if self.te_styled(h) {
            self.word(self.te_first_style(h) + 2) as i16
        } else {
            self.word(self.deref(h) + LINE_HEIGHT) as i16
        }
    }

    fn te_ascent(&self, h: u32) -> i16 {
        if self.te_styled(h) {
            self.word(self.te_first_style(h) + 4) as i16
        } else {
            self.word(self.deref(h) + FONT_ASCENT) as i16
        }
    }

    /// Runs `f` with the current port's text set to a TE record's -- as
    /// The record's port left in its text's font, face, size and mode, as
    /// TextEdit leaves it after the calls that take a record -- not
    /// `TEDispose` [measured: `teport`, every call it makes]. Not a styled
    /// record's, not measured.
    fn te_port_text(&mut self, h: u32) {
        if h == 0 || self.deref(h) == 0 || self.te_styled(h) {
            return;
        }
        let te = self.deref(h);
        let port = self.long(te + IN_PORT);
        self.set_word(port + PORT_TX_FONT, self.word(te + TX_FONT));
        self.set_word(port + PORT_TX_FACE, u16::from(self.byte(te + TX_FACE)) << 8);
        self.set_word(port + PORT_TX_MODE, self.word(te + TX_MODE));
        self.set_word(port + PORT_TX_SIZE, self.word(te + TX_SIZE));
    }

    /// TextEdit measures and draws in its own font -- and puts it back.
    fn in_te_font<T>(
        &mut self,
        h: u32,
        f: impl FnOnce(&mut Self) -> Result<T, Stop>,
    ) -> Result<T, Stop> {
        let te = self.deref(h);
        let port = self.long(te + IN_PORT);
        let saved_port = self.the_port();
        self.set_the_port(port);
        let saved = self.bytes(port + PORT_TX_FONT, 8);
        let (font, face, size) = self.te_style(h);
        self.set_word(port + PORT_TX_FONT, font);
        self.set_word(port + PORT_TX_FACE, u16::from(face) << 8);
        self.set_word(port + PORT_TX_MODE, self.word(te + TX_MODE));
        self.set_word(port + PORT_TX_SIZE, size);
        let result = f(self);
        self.set_bytes(port + PORT_TX_FONT, &saved);
        self.set_the_port(saved_port);
        result
    }

    /// `TECalText`: the record's lines worked out again for its text and
    /// its destRect's width, the record sized to hold them.
    pub(crate) fn te_cal_text(&mut self, h: u32) -> Result<(), Stop> {
        self.te_own_hooks(h, &[0, 2])?;
        // The text's length its handle's size: a program may fill `hText`
        // itself and call `TECalText`, as TeachText reads a document
        // [measured: `teachtext-notes`: TeachText never writes `teLength`,
        // and its text is shown].
        let te = self.deref(h);
        let text_h = self.long(te + H_TEXT);
        let size = self.handle_size(text_h).unwrap_or(0).min(32767);
        self.set_word(te + TE_LENGTH, size as u16);
        let te = self.deref(h);
        let dest = self.rect(te + DEST_RECT);
        let len = usize::from(self.word(te + TE_LENGTH));
        let text = self.bytes(self.deref(self.long(te + H_TEXT)), len);
        let lines = self.lines_by(
            &text,
            dest.right - dest.left,
            &mut |mac: &mut Self, a, b| mac.te_width(h, &text, a, b),
        )?;
        // The record grows and shrinks by a word a line, the line starts
        // spliced in by `Munger`; an empty text splices nothing. Then, with
        // eight or more starts to spare, it shrinks to fit ($FD82)
        // [measured: `tesize`].
        let old_lines = u32::from(self.word(self.deref(h) + N_LINES));
        let had = self.handle_size(h).unwrap_or(TE_REC_SIZE);
        let n = lines.len() as u32;
        let mut want = if len == 0 {
            had
        } else {
            (had + 2 * n).saturating_sub(2 * old_lines)
        };
        if want.saturating_sub(TE_REC_SIZE) / 2 >= n + 8 {
            want = TE_REC_SIZE + 2 * n;
        }
        self.resize_handle(h, want.max(LINE_STARTS + 2 * (n + 1)));
        let te = self.deref(h);
        self.set_word(te + N_LINES, lines.len() as u16);
        for (n, l) in lines.iter().enumerate() {
            self.set_word(te + LINE_STARTS + 2 * n as u32, l.start as u16);
        }
        self.set_word(te + LINE_STARTS + 2 * lines.len() as u32, len as u16);
        Ok(())
    }
}

/// `TENew(destRect, viewRect): TEHandle` (`$A9D2`): a record for the
/// current port, in its font [measured: `tebreaks` `record`: lineHeight
/// ascent, descent and leading; fontAscent the ascent; txFont, txFace,
/// txMode and txSize the port's; just, active and crOnly 0], with no text.
pub fn te_new(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let dest = mac.rect(args.long(mac));
    let view = mac.rect(args.long(mac));
    Ok(Answer::Long(mac.te_new(dest, view)?))
}

impl Mac {
    /// `TENew`'s work.
    pub(crate) fn te_new(&mut self, dest: Rect, view: Rect) -> Result<u32, Stop> {
        te_new_in(self, dest, view)
    }

    /// `TESetText`'s work.
    pub(crate) fn te_set_text(&mut self, h: u32, bytes: &[u8]) -> Result<(), Stop> {
        let te = self.deref(h);
        let text = self.long(te + H_TEXT);
        self.resize_handle(text, bytes.len() as u32);
        let block = self.deref(text);
        self.set_bytes(block, bytes);
        let te = self.deref(h);
        let len = bytes.len() as u16;
        self.set_word(te + TE_LENGTH, len);
        self.set_word(te + SEL_START, len);
        self.set_word(te + SEL_END, len);
        self.te_cal_text(h)
    }

    /// The character offset a click (local) falls at, as `TEClick` finds
    /// it: the line it is in, and in that line the boundary nearest it --
    /// a character's own if the click is left of its middle.
    pub(crate) fn te_offset_at(&mut self, h: u32, v: i16, x: i16) -> Result<i32, Stop> {
        self.te_own_hooks(h, &[3])?;
        let te = self.deref(h);
        let dest = self.rect(te + DEST_RECT);
        let n = usize::from(self.word(te + N_LINES));
        let starts: Vec<usize> = (0..=n)
            .map(|i| usize::from(self.word(te + LINE_STARTS + 2 * i as u32)))
            .collect();
        let text = self.te_text(h);
        if n == 0 {
            return Ok(0);
        }
        let boxes = self.te_line_boxes(h);
        let line = boxes
            .iter()
            .rposition(|&(top, _, _)| top <= v)
            .unwrap_or(0)
            .min(n - 1);
        let _ = dest;
        let (ls, le) = (starts[line], starts[line + 1]);
        let mut left = dest.left;
        for i in ls..le {
            let adv = self.te_width(h, &text, i, i + 1)?;
            if x < left + adv / 2 {
                return Ok(i as i32);
            }
            left += adv;
        }
        Ok(le as i32)
    }

    /// A TE record's text.
    pub(crate) fn te_text(&self, h: u32) -> Vec<u8> {
        let te = self.deref(h);
        let len = usize::from(self.word(te + TE_LENGTH));
        self.bytes(self.deref(self.long(te + H_TEXT)), len)
    }

    /// A dialog's record given its first edit item's text: the item's
    /// handle its own, the item's rect its view, and its destination as
    /// wide again to the right [measured: `dlgte` `new`: 63..250 makes
    /// 63..437, 20..100 makes 20..180]; its lines worked out.
    pub(crate) fn te_attach(&mut self, h: u32, text: u32, r: Rect) -> Result<(), Stop> {
        let te = self.deref(h);
        let len = self.handle_size(text).unwrap_or(0).min(32767);
        self.set_long(te + H_TEXT, text);
        self.set_word(te + TE_LENGTH, len as u16);
        self.set_rect(te + VIEW_RECT, r);
        let width = r.right - r.left;
        self.set_rect(
            te + DEST_RECT,
            Rect::new(r.left, r.top, r.left + 2 * width, r.bottom),
        );
        self.te_cal_text(h)
    }

    /// Whether a record's text is this handle; if so its length made the
    /// handle's, and its lines worked out again.
    pub(crate) fn te_text_changed(&mut self, h: u32, text: u32) -> Result<(), Stop> {
        let te = self.deref(h);
        if self.long(te + H_TEXT) != text {
            return Ok(());
        }
        let len = self.handle_size(text).unwrap_or(0).min(32767);
        self.set_word(te + TE_LENGTH, len as u16);
        self.te_cal_text(h)
    }

    /// A TE record's selection, held to its text.
    pub(crate) fn te_set_select(&mut self, h: u32, start: i32, end: i32) {
        let te = self.deref(h);
        let len = i32::from(self.word(te + TE_LENGTH));
        let start = start.clamp(0, len);
        let end = end.clamp(start, len);
        self.set_word(te + SEL_START, start as u16);
        self.set_word(te + SEL_END, end as u16);
    }

    /// A TE record's selection highlighted -- inverted -- in its port: on
    /// each line it covers, from the selection's start to its end, each a
    /// pixel right of its character's left as the pen is; from the
    /// destRect's left where it begins the line, to its right where it runs
    /// past the line [measured: `tedisplay` `select`, `across`].
    pub(crate) fn te_highlight(&mut self, h: u32) -> Result<(), Stop> {
        let te = self.deref(h);
        let (start, end) = (
            usize::from(self.word(te + SEL_START)),
            usize::from(self.word(te + SEL_END)),
        );
        if start >= end {
            return Ok(());
        }
        let dest = self.rect(te + DEST_RECT);
        let boxes = self.te_line_boxes(h);
        let n = usize::from(self.word(te + N_LINES));
        let starts: Vec<usize> = (0..=n)
            .map(|i| usize::from(self.word(te + LINE_STARTS + 2 * i as u32)))
            .collect();
        let text = self.te_text(h);
        for i in 0..n {
            let (ls, le) = (starts[i], starts[i + 1]);
            if end <= ls || start >= le {
                continue;
            }
            let pen = self.te_line_pen(h, &text, ls, le)?;
            let x0 = if start > ls {
                pen + self.te_width(h, &text, ls, start)?
            } else {
                dest.left
            };
            let x1 = if end < le {
                pen + self.te_width(h, &text, ls, end)?
            } else {
                dest.right
            };
            let (top, line_height, _) = boxes[i];
            let r = Rect::new(x0, top, x1, top + line_height);
            // Within the view, as TextEdit clips all it draws.
            let view = self.rect(self.deref(h) + VIEW_RECT);
            self.invert_region_in_port(&Region::rect(r).sect(&Region::rect(view)));
        }
        Ok(())
    }
}

fn te_new_in(mac: &mut Mac, dest: Rect, view: Rect) -> Result<u32, Stop> {
    let h = mac
        .new_handle_of(TE_REC_SIZE, true)
        .ok_or_else(|| Stop::Unsupported("TENew: no room".into()))?;
    let text = mac
        .new_handle_of(0, true)
        .ok_or_else(|| Stop::Unsupported("TENew: no room for its text".into()))?;
    let [ascent, descent, _, leading] = mac.font_info()?;
    let port = mac.the_port();
    let te = mac.deref(h);
    mac.set_rect(te + DEST_RECT, dest);
    mac.set_rect(te + VIEW_RECT, view);
    mac.set_word(te + LINE_HEIGHT, (ascent + descent + leading) as u16);
    mac.set_word(te + FONT_ASCENT, ascent as u16);
    mac.set_long(te + H_TEXT, text);
    mac.set_word(te + TX_FONT, mac.word(port + PORT_TX_FONT));
    mac.set_byte(te + TX_FACE, (mac.word(port + PORT_TX_FACE) >> 8) as u8);
    mac.set_word(te + TX_MODE, mac.word(port + PORT_TX_MODE));
    mac.set_word(te + TX_SIZE, mac.word(port + PORT_TX_SIZE));
    mac.set_long(te + IN_PORT, port);
    // Its hooks, in a handle of their own at recalBack: EOL, draw, width,
    // hit test, two longs of nought, and one more hook -- TextEdit's own
    // [measured: `tehook` `hooks`, 28 bytes in the application heap].
    let dispatch = mac
        .new_handle_of(DISPATCH_SIZE, true)
        .ok_or_else(|| Stop::Unsupported("TENew: no room for its hooks".into()))?;
    let own = crate::mac::TE_HOOK_ADDRESS;
    let hooks = mac.deref(dispatch);
    for (i, v) in [own, own, own, own, 0, 0, own].into_iter().enumerate() {
        mac.set_long(hooks + 4 * i as u32, v);
    }
    let te = mac.deref(h);
    mac.set_long(te + DISPATCH, dispatch);
    Ok(h)
}

/// The record's hooks' handle, at recalBack and recalLines, and its size.
const DISPATCH: u32 = 66;
const DISPATCH_SIZE: u32 = 28;
/// The draw hook's place among them.
pub(crate) const DRAW_HOOK: u32 = 1;

impl Mac {
    /// A record's hook (0 EOL, 1 draw, 2 width, 3 hit test): a program's,
    /// or `TE_HOOK_ADDRESS`, TextEdit's own.
    pub(crate) fn te_hook(&self, h: u32, which: u32) -> u32 {
        let dispatch = self.long(self.deref(h) + DISPATCH);
        if dispatch == 0 {
            return crate::mac::TE_HOOK_ADDRESS;
        }
        self.long(self.deref(dispatch) + 4 * which)
    }

    /// The hook put in, the one it replaces answered.
    pub(crate) fn te_set_hook(&mut self, h: u32, which: u32, address: u32) -> u32 {
        let dispatch = self.long(self.deref(h) + DISPATCH);
        if dispatch == 0 {
            return crate::mac::TE_HOOK_ADDRESS;
        }
        let at = self.deref(dispatch) + 4 * which;
        let old = self.long(at);
        self.set_long(at, address);
        old
    }

    /// TextEdit's work that goes through the EOL, width or hit test hook:
    /// a program's stops MacLoom by name, as MacLoom does that work itself.
    pub(crate) fn te_own_hooks(&self, h: u32, which: &[u32]) -> Result<(), Stop> {
        for &w in which {
            if self.te_hook(h, w) != crate::mac::TE_HOOK_ADDRESS {
                return Err(Stop::Unsupported(format!(
                    "TextEdit: a program's hook {w} (TECustomHook)"
                )));
            }
        }
        Ok(())
    }
}

/// `TESetText(text, length, hTE)` (`$A9CF`): the text copied in, the
/// selection put at its end [measured: `tebreaks` `record`], and the lines
/// worked out.
pub fn te_set_text(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let at = args.long(mac);
    let len = args.long(mac);
    let h = args.long(mac);
    mac.te_port_text(h);
    let bytes = mac.bytes(at, len as usize);
    mac.te_set_text(h, &bytes)?;
    if mac.te_styled(h) {
        crate::managers::testyle::one_run(mac, h);
    }
    Ok(Answer::Nothing)
}

/// `TECalText(hTE)` (`$A9D0`): the length taken from the text's handle,
/// then the lines [measured: `dlgte` `statics:cal`, a record whose hText a
/// 43-byte control record took: its length 43].
pub fn te_cal_text(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    mac.te_port_text(h);
    let te = mac.deref(h);
    let text = mac.long(te + H_TEXT);
    let size = mac.handle_size(text).unwrap_or(0).min(32767);
    mac.set_word(te + TE_LENGTH, size as u16);
    mac.te_cal_text(h)?;
    Ok(Answer::Nothing)
}

/// `TEDispose(hTE)` (`$A9CD`): the record and its text given up.
pub fn te_dispose(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let text = mac.long(mac.deref(h) + H_TEXT);
    let dispatch = mac.long(mac.deref(h) + DISPATCH);
    for handle in [text, dispatch, h] {
        if handle == 0 {
            continue;
        }
        mac.dispose_handle_of(handle);
    }
    Ok(Answer::Nothing)
}

// A TE record's display fields.
const ACTIVE: u32 = 36;
const CARET_TIME_FIELD: u32 = 52;
const CARET_STATE: u32 = 56;
const JUST: u32 = 58;

/// `CaretTime`: ticks between the caret's blinks [measured: `lowmem`, 32].
const CARET_TIME: u32 = 0x2F4;

impl Mac {
    /// Where a line's pen starts, by the record's justification: a pixel in
    /// from the left; centred; or at the right -- as `te_draw` draws it.
    fn te_line_pen(&mut self, h: u32, text: &[u8], ls: usize, le: usize) -> Result<i16, Stop> {
        let te = self.deref(h);
        let dest = self.rect(te + DEST_RECT);
        let just = self.word(te + JUST) as i16;
        let le = le.min(text.len());
        let le = if le > ls && text[le - 1] == RETURN {
            le - 1
        } else {
            le
        };
        let w = self.te_width(h, text, ls, le)?;
        let width = dest.right - dest.left;
        Ok(match just {
            1 => dest.left + (width - w + 1).div_euclid(2),
            -1 => dest.right - w,
            _ => dest.left + 1,
        })
    }

    /// Where the caret goes for an offset: the line it is on, and its
    /// left edge there.
    fn te_caret_at(&mut self, h: u32, offset: usize) -> Result<Rect, Stop> {
        let te = self.deref(h);
        let dest = self.rect(te + DEST_RECT);
        let boxes = self.te_line_boxes(h);
        let n = usize::from(self.word(te + N_LINES));
        let starts: Vec<usize> = (0..=n)
            .map(|i| usize::from(self.word(te + LINE_STARTS + 2 * i as u32)))
            .collect();
        let line = (0..n.max(1))
            .rev()
            .find(|&i| starts.get(i).is_some_and(|&s| s <= offset))
            .unwrap_or(0);
        let text = self.te_text(h);
        let start = starts.first().map_or(0, |_| starts[line]).min(offset);
        let end = starts.get(line + 1).copied().unwrap_or(text.len());
        let pen = self.te_line_pen(h, &text, start, end)?;
        let x = pen - 1 + self.te_width(h, &text, start, offset)?;
        let (top, line_height, _) = boxes.get(line).copied().unwrap_or((dest.top, 0, 0));
        Ok(Rect::new(x, top, x + 1, top + line_height))
    }

    /// The selection shown, or hidden -- the same inversion: its highlight,
    /// or the caret where it is empty and blinked on.
    pub(crate) fn te_invert_selection(&mut self, h: u32) -> Result<(), Stop> {
        let te = self.deref(h);
        let (start, end) = (self.word(te + SEL_START), self.word(te + SEL_END));
        let port = self.long(te + IN_PORT);
        let saved = self.the_port();
        self.set_the_port(port);
        let result = if start == end {
            let r = self.te_caret_at(h, usize::from(start))?;
            self.invert_region_in_port(&Region::rect(r));
            Ok(())
        } else {
            self.te_highlight(h)
        };
        self.set_the_port(saved);
        result
    }

    /// Whether the selection is on the screen now: highlighted, or the
    /// caret blinked on.
    pub(crate) fn te_shown(&self, h: u32) -> bool {
        let te = self.deref(h);
        if self.word(te + ACTIVE) == 0 {
            return false;
        }
        self.word(te + SEL_START) != self.word(te + SEL_END) || self.word(te + CARET_STATE) != 0
    }

    /// The selection taken off the screen, if it is on it.
    fn te_hide(&mut self, h: u32) -> Result<(), Stop> {
        if self.te_shown(h) {
            self.te_invert_selection(h)?;
        }
        let te = self.deref(h);
        self.set_word(te + CARET_STATE, 0);
        Ok(())
    }

    /// The selection put on the screen, an active record's: the caret on,
    /// from now.
    fn te_show(&mut self, h: u32) -> Result<(), Stop> {
        let te = self.deref(h);
        if self.word(te + ACTIVE) == 0 {
            return Ok(());
        }
        let caret = self.word(te + SEL_START) == self.word(te + SEL_END);
        if caret {
            self.set_word(te + CARET_STATE, 0xFF00);
            let now = self.long(macloom_machine::lowmem::TICKS);
            self.set_long(te + CARET_TIME_FIELD, now);
        }
        self.te_invert_selection(h)
    }

    /// The record's lines drawn where they meet `within`, in its port, as
    /// `TextBox` draws them.
    ///
    /// With `erase`, as `TEUpdate`: the lines `within` meets drawn whole,
    /// each line's band across the view erased first -- the view's width,
    /// past `within`, and nothing below the last line [measured: `teerase`
    /// `update`, `teoffscreen`, `hidepen` `TEUpdate`].
    ///
    /// With `span`, an offset and a line: the lines from the offset's to
    /// that one (not it), the first from the offset -- as an edit redraws
    /// what it changed; for a program's draw hook, that is what it is
    /// given.
    ///
    /// A program's draw hook draws each line's text, or each run's of it,
    /// in place of TextEdit: called with A0 the text's address there, D0
    /// nought, D1 its length (the line's return too), A3 the record and A4
    /// its handle, the pen at its start on the baseline and the port's text
    /// the record's [measured: `tehook` `draw`, `insert`; HyperCard's does
    /// nothing, and draws the text itself].
    #[allow(clippy::many_single_char_names, clippy::too_many_lines)]
    pub(crate) fn te_draw(
        &mut self,
        h: u32,
        within: &Region,
        erase: bool,
        span: Option<(usize, usize)>,
    ) -> Result<(), Stop> {
        let hook = self.te_hook(h, DRAW_HOOK);
        let hooked = hook != crate::mac::TE_HOOK_ADDRESS;
        let area = within.bbox();
        let te = self.deref(h);
        let n = usize::from(self.word(te + N_LINES));
        let starts: Vec<usize> = (0..=n)
            .map(|i| usize::from(self.word(te + LINE_STARTS + 2 * i as u32)))
            .collect();
        let text = self.te_text(h);
        let boxes = self.te_line_boxes(h);
        let styled = self.te_styled(h);
        let runs = if styled { self.te_runs(h) } else { Vec::new() };
        let port = self.long(te + IN_PORT);
        let saved = self.the_port();
        self.set_the_port(port);
        let clip_h = self.long(port + 28);
        let saved_clip = self.region(clip_h);
        // Within the view, as TextEdit clips all it draws [observed: the
        // Labyrinth readme's last line, cut at its view on the Mac].
        let view = self.rect(te + VIEW_RECT);
        let shown = if erase {
            Region::rect(view)
        } else {
            within.sect(&Region::rect(view))
        };
        self.write_region(clip_h, &saved_clip.sect(&shown));
        let mut result = Ok(());
        let (from, first, last) = match span {
            Some((from, last)) => {
                let first = (0..n).rev().find(|&i| starts[i] <= from).unwrap_or(0);
                (from, first, last.min(n))
            }
            None => (0, 0, n),
        };
        for i in first..last {
            let (top, line_height, ascent) = boxes[i];
            let meets = top < area.bottom && top + line_height > area.top;
            if !meets && (span.is_none() || !hooked) {
                continue;
            }
            if hooked {
                let ls = starts[i].max(from);
                let le = starts[i + 1].min(text.len());
                if let Err(e) =
                    self.te_call_draw_hook(h, hook, &text, &runs, i, ls, le, top + ascent)
                {
                    result = Err(e);
                    break;
                }
                continue;
            }
            if erase {
                // The line's band, edge to edge and clipped to the view, by
                // `EraseRect` -- so by the port's own `rectProc`, where it
                // has one [measured: `grafprocs` `TEUpdate`].
                let band = Rect::new(-LINE_EDGE, top, LINE_EDGE, top + line_height);
                if let Err(e) = self.erase_rect_in_port(band) {
                    result = Err(e);
                    break;
                }
            }
            let (ls, mut le) = (starts[i], starts[i + 1].min(text.len()));
            if le > ls && text[le - 1] == RETURN {
                le -= 1;
            }
            let pen = match self.te_line_pen(h, &text, ls, le) {
                Ok(p) => p,
                Err(e) => {
                    result = Err(e);
                    break;
                }
            };
            let line = &text[ls..le];
            let drawn = if styled {
                // Run by run, each in its style, the pen carried on.
                let mut x = pen;
                let mut r = Ok(());
                for &(rs, re, st) in &runs {
                    let (a, b) = (rs.max(ls), re.min(le));
                    if a >= b {
                        continue;
                    }
                    let seg = &text[a..b];
                    r = self
                        .in_style(h, st, |mac| {
                            mac.draw_text_at(x, top + ascent, seg)?;
                            mac.text_width(seg)
                        })
                        .map(|w| x += w);
                    if r.is_err() {
                        break;
                    }
                }
                r
            } else {
                self.in_te_font(h, |mac| mac.draw_text_at(pen, top + ascent, line))
            };
            if let Err(e) = drawn {
                result = Err(e);
                break;
            }
        }
        self.write_region(clip_h, &saved_clip);
        self.set_the_port(saved);
        result
    }
}

/// `TEActivate(hTE)` (`$A9D8`): the record made active, its selection
/// shown -- highlighted, or the caret on.
pub fn te_activate(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    mac.te_port_text(h);
    let te = mac.deref(h);
    if mac.word(te + ACTIVE) == 0 {
        mac.set_word(te + ACTIVE, 1);
        // A selection is highlighted; a caret waits for `TEIdle` to blink
        // it on [measured: `tedisplay` `activate`].
        if mac.word(te + SEL_START) == mac.word(te + SEL_END) {
            mac.set_word(te + CARET_STATE, 0);
            mac.set_long(te + CARET_TIME_FIELD, 0);
        } else {
            mac.te_invert_selection(h)?;
        }
    }
    Ok(Answer::Nothing)
}

/// `TEDeactivate(hTE)` (`$A9D9`): its selection taken off the screen.
pub fn te_deactivate(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    mac.te_port_text(h);
    mac.te_hide(h)?;
    let te = mac.deref(h);
    mac.set_word(te + ACTIVE, 0);
    Ok(Answer::Nothing)
}

/// `TEIdle(hTE)` (`$A9DA`): an active record's caret blinked, once every
/// `CaretTime` ticks.
pub fn te_idle(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    mac.te_port_text(h);
    let te = mac.deref(h);
    if mac.word(te + ACTIVE) == 0 || mac.word(te + SEL_START) != mac.word(te + SEL_END) {
        return Ok(Answer::Nothing);
    }
    let now = mac.long(macloom_machine::lowmem::TICKS);
    let interval = mac.long(CARET_TIME);
    if now.wrapping_sub(mac.long(te + CARET_TIME_FIELD)) >= interval {
        mac.te_invert_selection(h)?;
        let te = mac.deref(h);
        let state = mac.word(te + CARET_STATE);
        mac.set_word(te + CARET_STATE, if state == 0 { 0xFF00 } else { 0 });
        mac.set_long(te + CARET_TIME_FIELD, now);
    }
    Ok(Answer::Nothing)
}

/// `TEUpdate(rUpdate, hTE)` (`$A9D3`): the lines in `rUpdate` drawn, and
/// the selection, if the record is active.
pub fn te_update(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let area = mac.rect(args.long(mac));
    let h = args.long(mac);
    mac.te_port_text(h);
    mac.te_draw(h, &Region::rect(area), true, None)?;
    if mac.te_shown(h) {
        mac.te_invert_selection(h)?;
    }
    Ok(Answer::Nothing)
}

/// `TESetSelect(selStart, selEnd, hTE)` (`$A9D1`): the selection moved,
/// held to the text, and shown where the record is active.
pub fn te_set_select_trap(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let start = args.long(mac) as i32;
    let end = args.long(mac) as i32;
    let h = args.long(mac);
    mac.te_port_text(h);
    mac.te_hide(h)?;
    mac.te_set_select(h, start.min(32767), end.min(32767));
    mac.te_show(h)?;
    Ok(Answer::Nothing)
}

/// `TESetJust(just, hTE)` (`$A9DF`, `TESetAlignment`).
pub fn te_set_just(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let just = args.word(mac);
    let h = args.long(mac);
    let te = mac.deref(h);
    mac.set_word(te + JUST, just);
    Ok(Answer::Nothing)
}

/// `TEGetText(hTE): CharsHandle` (`$A9CB`): the record's text itself.
pub fn te_get_text(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    Ok(Answer::Long(mac.long(mac.deref(h) + H_TEXT)))
}

impl Mac {
    /// A record's text from `start` to `end` replaced by `bytes`, the
    /// selection made `caret` to `caret`: the selection hidden, the lines
    /// worked out again, the lines from the one changed to the end erased
    /// and drawn again, and the selection shown.
    fn te_replace(
        &mut self,
        h: u32,
        start: usize,
        end: usize,
        bytes: &[u8],
        caret: usize,
    ) -> Result<(), Stop> {
        self.te_hide(h)?;
        let mut text = self.te_text(h);
        let (start, end) = (start.min(text.len()), end.min(text.len()));
        text.splice(start..end, bytes.iter().copied());
        let te = self.deref(h);
        let old_lines = usize::from(self.word(te + N_LINES));
        let old_starts: Vec<usize> = (0..=old_lines)
            .map(|i| usize::from(self.word(te + LINE_STARTS + 2 * i as u32)))
            .collect();
        let delta = bytes.len() as isize - (end - start) as isize;
        let first = (0..old_lines)
            .rev()
            .find(|&i| usize::from(self.word(te + LINE_STARTS + 2 * i as u32)) <= start)
            .unwrap_or(0);
        let at_line_start = usize::from(self.word(te + LINE_STARTS + 2 * first as u32)) == start;
        let port = self.long(te + IN_PORT);
        let saved = self.the_port();
        self.set_the_port(port);
        self.te_set_text(h, &text)?;
        self.te_set_select(h, caret as i32, caret as i32);
        let te = self.deref(h);
        let lines = usize::from(self.word(te + N_LINES)).max(old_lines);
        let dest = self.rect(te + DEST_RECT);
        let view = self.rect(te + VIEW_RECT);
        let boxes = self.te_line_boxes(h);
        let bottom = boxes.last().map_or(dest.top, |&(t, hh, _)| t + hh);
        let old_bottom = bottom.max(dest.top + self.te_line_height(h).max(0) * lines as i16);
        // What is redrawn: the changed line from the change on -- the
        // whole line, a change at its start -- and the lines below it that
        // changed, to the first that starts where one did before, the
        // change's length on; all within the view. Past the last line, to
        // where the old ones ended [measured: `teerase`, the view's width
        // cleared, wider than the destination, and in "HeXYllo" nothing
        // left of the "X"; `tehook` `insert`, a line below whose breaks
        // are the same neither erased nor drawn].
        let n = usize::from(self.word(te + N_LINES));
        let starts: Vec<usize> = (0..=n)
            .map(|i| usize::from(self.word(te + LINE_STARTS + 2 * i as u32)))
            .collect();
        let same = (first + 1..=n)
            .find(|&k| {
                let was = starts[k] as isize - delta;
                was >= end as isize && old_starts.contains(&(was as usize))
            })
            .unwrap_or(n);
        let (top, height) = boxes.get(first).map_or((dest.top, 0), |b| (b.0, b.1));
        let from = if at_line_start {
            -LINE_EDGE
        } else {
            self.te_caret_at(h, start)?.left
        };
        let first_line = Rect::new(from, top, LINE_EDGE, top + height);
        let below_end = if same >= n {
            old_bottom
        } else {
            boxes.get(same).map_or(old_bottom, |b| b.0)
        };
        let below = Rect::new(-LINE_EDGE, top + height, LINE_EDGE, below_end);
        let changed = Region::rect(first_line)
            .union(&Region::rect(below))
            .sect(&Region::rect(view));
        // Erased by `EraseRect`, the port clipped to the view [measured:
        // `grafprocs` `TEInsert`, the line edge to edge].
        let clip_h = self.long(port + 28);
        let saved_clip = self.region(clip_h);
        self.write_region(clip_h, &saved_clip.sect(&Region::rect(view)));
        let mut erased = Ok(());
        for r in [first_line, below] {
            if !r.is_empty() && erased.is_ok() {
                erased = self.erase_rect_in_port(r);
            }
        }
        self.write_region(clip_h, &saved_clip);
        self.set_the_port(saved);
        erased?;
        // Drawn from the character before the change [measured: `tehook`
        // `insert`, the draw hook's text from there].
        self.te_draw(h, &changed, false, Some((start.saturating_sub(1), same)))?;
        self.te_show(h)
    }

    /// `TEGetPoint`'s point for an offset: the character's left edge, the
    /// bottom of its line, as `(v, h)`.
    pub(crate) fn te_caret_point(&mut self, h: u32, offset: usize) -> Result<(i16, i16), Stop> {
        let r = self.te_caret_at(h, offset)?;
        Ok((r.bottom, r.left + 1))
    }

    /// `TEInsert`'s work: the text put in before the selection, the
    /// selection after it.
    pub(crate) fn te_insert_at(&mut self, h: u32, bytes: &[u8]) -> Result<(), Stop> {
        let (start, _) = self.te_selection(h);
        self.te_replace(h, start, start, bytes, start + bytes.len())
    }

    fn te_selection(&self, h: u32) -> (usize, usize) {
        let te = self.deref(h);
        (
            usize::from(self.word(te + SEL_START)),
            usize::from(self.word(te + SEL_END)),
        )
    }
}

/// `TEKey(key, hTE)` (`$A9DC`): the selection replaced by the character, or
/// -- Backspace -- taken away, or the character before the caret
/// [measured: `tedisplay` `typed`, `backspace`].
pub fn te_key(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let key = args.word(mac) as u8;
    let h = args.long(mac);
    mac.te_port_text(h);
    let (start, end) = mac.te_selection(h);
    if key == 8 {
        if start < end {
            mac.te_replace(h, start, end, &[], start)?;
        } else if start > 0 {
            mac.te_replace(h, start - 1, start, &[], start - 1)?;
        }
    } else {
        mac.te_replace(h, start, end, &[key], start + 1)?;
    }
    Ok(Answer::Nothing)
}

/// `TEDelete(hTE)` (`$A9D7`): the selection taken away [measured:
/// `tedisplay` `delete`].
pub fn te_delete(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    mac.te_port_text(h);
    let (start, end) = mac.te_selection(h);
    if start < end {
        mac.te_replace(h, start, end, &[], start)?;
    }
    Ok(Answer::Nothing)
}

/// `TEInsert(text, length, hTE)` (`$A9DE`): the text put in before the
/// selection, the selection after it [measured: `tedisplay` `insert`].
pub fn te_insert(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let at = args.long(mac);
    let len = args.long(mac);
    let h = args.long(mac);
    mac.te_port_text(h);
    let bytes = mac.bytes(at, len as usize);
    let (start, _) = mac.te_selection(h);
    mac.te_replace(h, start, start, &bytes, start + bytes.len())?;
    Ok(Answer::Nothing)
}

/// `TEScroll(dh, dv, hTE)` (`$A9DD`): the text moved by `dh`, `dv` -- its
/// destRect offset -- and the view drawn again: erased in the record's
/// port and the text drawn, the selection with it [inferred: what the
/// ROM's scrolling of the bits and drawing of what they uncover leaves].
pub fn te_scroll(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let dh = args.signed(mac);
    let dv = args.signed(mac);
    let h = args.long(mac);
    let te = mac.deref(h);
    let mut dest = mac.rect(te + DEST_RECT);
    dest.offset(dh, dv);
    mac.set_rect(te + DEST_RECT, dest);
    if dh == 0 && dv == 0 {
        return Ok(Answer::Nothing);
    }
    let view = mac.rect(te + VIEW_RECT);
    let port = mac.long(te + IN_PORT);
    let saved = mac.the_port();
    mac.set_the_port(port);
    let erased = mac.erase_rect_in_port(view);
    mac.set_the_port(saved);
    erased?;
    mac.te_draw(h, &Region::rect(view), false, None)?;
    if mac.te_shown(h) {
        mac.te_invert_selection(h)?;
    }
    Ok(Answer::Nothing)
}

/// `TEAutoView(auto, hTE)` (`$A813`): whether a record scrolls itself to
/// keep the selection in view [documented: Inside Macintosh IV-57]. Not
/// yet: MacLoom's records never scroll by themselves, and the flag is not
/// kept.
pub fn te_auto_view(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let _auto = args.boolean(mac);
    let _h = args.long(mac);
    Ok(Answer::Nothing)
}

impl Mac {
    /// A program's draw hook called for a line's text from `ls` to `le`
    /// (line `line`, its baseline `v`): once, or a styled record's run by
    /// run, each in its style (`te_draw`).
    #[allow(clippy::too_many_arguments)]
    fn te_call_draw_hook(
        &mut self,
        h: u32,
        hook: u32,
        text: &[u8],
        runs: &[(usize, usize, u32)],
        line: usize,
        ls: usize,
        le: usize,
        v: i16,
    ) -> Result<(), Stop> {
        let te = self.deref(h);
        let line_start = usize::from(self.word(te + LINE_STARTS + 2 * line as u32));
        let pen = self.te_line_pen(h, text, line_start, le)?;
        let mut x = pen + self.te_width(h, text, line_start, ls)?;
        let pieces: Vec<(usize, usize, Option<u32>)> = if self.te_styled(h) {
            runs.iter()
                .map(|&(rs, re, st)| (rs.max(ls), re.min(le), Some(st)))
                .filter(|&(a, b, _)| a < b)
                .collect()
        } else {
            vec![(ls, le, None)]
        };
        for (a, b, st) in pieces {
            let call = |mac: &mut Self| -> Result<i16, Stop> {
                let te = mac.deref(h);
                let at = mac.deref(mac.long(te + H_TEXT)) + a as u32;
                let port = mac.the_port();
                mac.set_long(port + 48, (u32::from(v as u16) << 16) | u32::from(x as u16));
                mac.call_guest_with(hook, |r| {
                    r.d[0] = 0;
                    r.d[1] = (b - a) as u32;
                    r.a[0] = at;
                    r.a[3] = te;
                    r.a[4] = h;
                })?;
                let mut seg = &text[a..b];
                if seg.last() == Some(&RETURN) {
                    seg = &seg[..seg.len() - 1];
                }
                mac.text_width(seg)
            };
            let w = match st {
                Some(st) => self.in_style(h, st, call)?,
                None => self.in_te_font(h, call)?,
            };
            x += w;
        }
        Ok(())
    }
}
