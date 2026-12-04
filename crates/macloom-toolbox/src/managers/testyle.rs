//! Styled TextEdit: `TEStylNew` (`$A83E`) and `_TEDispatch` (`$A83D`), its
//! calls by selector [measured: `testyle`].
//!
//! A styled record has `lineHeight`, `fontAscent` and `txSize` -1 and its
//! style handle in `txFont` and `txFace`; the handle's `TEStyleRec` holds
//! its runs (start, style index; the last at the length plus one, index
//! -1) and a style table of `STElement`s -- count of runs using it,
//! height, ascent, font, face, size, colour -- the first from the port.
//!
//! Its layout is in its first style for now: text in several styles is
//! kept, run by run, but measured and drawn in one (a known gap,
//! `testyle`).
//!
//! Selectors: 1 `TESetStyle`, 3 `TEGetStyle`, 4 `GetStylHandle`, 5
//! `SetStylHandle`, 7 `TEStylInsert`, 8 `TEGetPoint`, 9 `TEGetHeight`, 10
//! `TEContinuousStyle`, 12 `TECustomHook`. Not yet: 0 `TEStylPaste`, 2
//! `TEReplaceStyle`, 6 `GetStylScrap`, 11, 13.

use crate::dispatch::{Answer, Args};
use crate::mac::{Mac, Stop};

const LINE_HEIGHT: u32 = 24;
const FONT_ASCENT: u32 = 26;
const SEL_START: u32 = 32;
const TE_LENGTH: u32 = 60;
const TX_FONT: u32 = 74;
const TX_SIZE: u32 = 80;
const N_LINES: u32 = 94;

/// An `STElement`'s size.
const ST: u32 = 18;
/// A `ScrpSTElement`'s.
const SCRP_ST: u32 = 20;

/// `TEStylNew(destRect, viewRect): TEHandle` (`$A83E`): a record as
/// `TENew`'s, made styled -- one style, the port's text, with its height
/// and ascent; one run [measured: `testyle` `styled:new`, and with Geneva
/// 9, Monaco 9, Chicago 12, New York in the port].
pub fn te_styl_new(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let dest = mac.rect(args.long(mac));
    let view = mac.rect(args.long(mac));
    let h = mac.te_new(dest, view)?;
    let te = mac.deref(h);
    let (height, ascent) = (mac.word(te + LINE_HEIGHT), mac.word(te + FONT_ASCENT));
    let port = mac.the_port();
    let mut element = Vec::with_capacity(ST as usize);
    for w in [1u16, height, ascent, mac.word(port + 68)] {
        element.extend_from_slice(&w.to_be_bytes());
    }
    element.push((mac.word(port + 70) >> 8) as u8);
    element.push(0);
    element.extend_from_slice(&mac.word(port + 74).to_be_bytes());
    element.extend_from_slice(&[0; 6]);
    let table = handle_of(mac, &element)?;
    let lines = handle_of(mac, &height.to_be_bytes())?;
    // The null style's scrap, of no styles [measured: `tesetstyle`].
    let scrap = handle_of(mac, &[0; 2])?;
    let mut null_rec = [0u8; 8];
    null_rec[4..].copy_from_slice(&scrap.to_be_bytes());
    let null = handle_of(mac, &null_rec)?;
    let mut rec = Vec::new();
    rec.extend_from_slice(&1u16.to_be_bytes());
    rec.extend_from_slice(&1u16.to_be_bytes());
    rec.extend_from_slice(&table.to_be_bytes());
    rec.extend_from_slice(&lines.to_be_bytes());
    rec.extend_from_slice(&0u32.to_be_bytes());
    rec.extend_from_slice(&null.to_be_bytes());
    for (start, index) in [(0u16, 0u16), (1, 0xFFFF)] {
        rec.extend_from_slice(&start.to_be_bytes());
        rec.extend_from_slice(&index.to_be_bytes());
    }
    let sh = handle_of(mac, &rec)?;
    let te = mac.deref(h);
    mac.set_word(te + LINE_HEIGHT, 0xFFFF);
    mac.set_word(te + FONT_ASCENT, 0xFFFF);
    mac.set_long(te + TX_FONT, sh);
    mac.set_word(te + TX_SIZE, 0xFFFF);
    Ok(Answer::Long(h))
}

fn handle_of(mac: &mut Mac, bytes: &[u8]) -> Result<u32, Stop> {
    let h = mac
        .new_handle_of(bytes.len() as u32, false)
        .ok_or_else(|| Stop::Unsupported("styled TextEdit: no room".into()))?;
    let p = mac.deref(h);
    mac.set_bytes(p, bytes);
    Ok(h)
}

/// A styled record's runs and styles, read and written whole.
#[derive(Debug, Clone)]
struct Styles {
    /// Each run's start and style index, the end marker left off.
    runs: Vec<(u16, u16)>,
    /// Each style's 18 bytes, its count of runs first.
    table: Vec<[u8; 18]>,
}

impl Styles {
    fn read(mac: &Mac, sh: u32) -> Self {
        let p = mac.deref(sh);
        let (n, s) = (u32::from(mac.word(p)), u32::from(mac.word(p + 2)));
        let runs = (0..n)
            .map(|i| (mac.word(p + 20 + 4 * i), mac.word(p + 22 + 4 * i)))
            .collect();
        let t = mac.deref(mac.long(p + 4));
        let table = (0..s)
            .map(|i| mac.bytes(t + ST * i, ST as usize).try_into().expect("18"))
            .collect();
        Self { runs, table }
    }

    fn write(&self, mac: &mut Mac, sh: u32, length: u16) {
        let n = self.runs.len() as u32;
        mac.resize_handle(sh, 20 + 4 * (n + 1));
        let table_h = mac.long(mac.deref(sh) + 4);
        mac.resize_handle(table_h, ST * self.table.len() as u32);
        let t = mac.deref(table_h);
        for (i, e) in self.table.iter().enumerate() {
            mac.set_bytes(t + ST * i as u32, e);
        }
        let p = mac.deref(sh);
        mac.set_word(p, n as u16);
        mac.set_word(p + 2, self.table.len() as u16);
        for (i, &(start, index)) in self.runs.iter().enumerate() {
            mac.set_word(p + 20 + 4 * i as u32, start);
            mac.set_word(p + 22 + 4 * i as u32, index);
        }
        mac.set_word(p + 20 + 4 * n, length + 1);
        mac.set_word(p + 22 + 4 * n, 0xFFFF);
    }

    /// The characters from `a` to `b` given the style `index`: the runs
    /// split at both ends, those between it, and runs alike joined.
    fn apply(&mut self, a: u16, b: u16, index: u16) {
        if a >= b {
            return;
        }
        let style_at =
            |runs: &[(u16, u16)], at: u16| runs.iter().rev().find(|r| r.0 <= at).map_or(0, |r| r.1);
        let after = style_at(&self.runs, b);
        let mut runs: Vec<(u16, u16)> = self
            .runs
            .iter()
            .copied()
            .filter(|r| r.0 < a || r.0 > b)
            .collect();
        runs.push((a, index));
        runs.push((b, after));
        runs.sort_by_key(|r| r.0);
        runs.dedup_by(|later, earlier| later.0 == earlier.0);
        runs.dedup_by(|later, earlier| later.1 == earlier.1);
        self.runs = runs;
    }

    /// Each style's count made the runs that use it.
    fn recount(&mut self) {
        for (i, e) in self.table.iter_mut().enumerate() {
            let c = self.runs.iter().filter(|r| usize::from(r.1) == i).count() as u16;
            e[..2].copy_from_slice(&c.to_be_bytes());
        }
    }

    /// The style index for an element, its count aside: an equal one's,
    /// or a new one's.
    fn index_of(&mut self, e: [u8; 18]) -> u16 {
        if let Some(i) = self.table.iter().position(|t| t[2..] == e[2..]) {
            return i as u16;
        }
        self.table.push(e);
        (self.table.len() - 1) as u16
    }

    /// `len` characters put in at `at`, in the style `index` (or, None, the
    /// style of the run they go into): the runs after moved on, the run
    /// they fall in split.
    fn insert(&mut self, at: u16, len: u16, index: Option<u16>) {
        let within = self.runs.iter().rposition(|r| r.0 <= at).unwrap_or(0);
        let index = index.unwrap_or(self.runs[within].1);
        for r in &mut self.runs {
            if r.0 > at {
                r.0 += len;
            }
        }
        if self.runs[within].1 == index {
            return;
        }
        let old = self.runs[within].1;
        let mut pieces = Vec::new();
        if self.runs[within].0 < at {
            pieces.push((at, index));
            pieces.push((at + len, old));
            for (k, piece) in pieces.into_iter().enumerate() {
                self.runs.insert(within + 1 + k, piece);
            }
        } else {
            self.runs[within].1 = index;
            self.runs.insert(within + 1, (at + len, old));
        }
        self.runs.dedup_by(|b, a| a.1 == b.1);
    }
}

/// The style modes of `TESetStyle`.
const DO_FONT: u16 = 1;
const DO_FACE: u16 = 2;
const DO_SIZE: u16 = 4;
const DO_COLOR: u16 = 8;
const ADD_SIZE: u16 = 16;
const DO_TOGGLE: u16 = 32;

/// `TESetStyle(mode, newStyle, redraw, hTE)`: the selection's characters
/// given the style's font, face, size and colour as `mode` asks
/// [measured: `tesetstyle`]:
///
/// - `doFace` adds the face to each character's, plain making them plain;
///   with `doToggle`, takes it away where every character in the
///   selection has it all; `addSize` adds the size.
/// - The runs are split at the selection's ends; each run in it given its
///   new style -- an equal one in the table, else the first slot no run
///   uses, else a new one -- its old style's count taken down first; a
///   style left unused stays in the table; runs alike are joined.
/// - Each new style's height and ascent are its font's.
/// - No selection: the null style's scrap made the one style -- from the
///   character before the insertion point -- the next typing takes.
/// - A plain record is left as it is; the record's `lineHeight` and
///   `fontAscent` stay -1.
#[allow(clippy::too_many_lines)]
fn set_style(mac: &mut Mac, h: u32, mode: u16, style: u32, redraw: bool) -> Result<(), Stop> {
    if !mac.te_styled(h) {
        return Ok(());
    }
    let new = mac.bytes(style, 12);
    let te = mac.deref(h);
    let (from, to) = (mac.word(te + SEL_START), mac.word(te + SEL_START + 2));
    let length = mac.word(te + TE_LENGTH);
    let sh = mac.long(te + TX_FONT);
    let mut styles = Styles::read(mac, sh);
    let face_bits = new[2];
    let changed = |mac: &mut Mac, old: [u8; 18], toggle_off: bool| -> Result<[u8; 18], Stop> {
        let mut e = old;
        if mode & DO_FONT != 0 {
            e[6..8].copy_from_slice(&new[0..2]);
        }
        if mode & DO_FACE != 0 {
            e[8] = if face_bits == 0 {
                0
            } else if toggle_off {
                e[8] & !face_bits
            } else {
                e[8] | face_bits
            };
        }
        if mode & ADD_SIZE != 0 {
            let size = i16::from_be_bytes([e[10], e[11]]) + i16::from_be_bytes([new[4], new[5]]);
            e[10..12].copy_from_slice(&size.to_be_bytes());
        } else if mode & DO_SIZE != 0 {
            e[10..12].copy_from_slice(&new[4..6]);
        }
        if mode & DO_COLOR != 0 {
            e[12..18].copy_from_slice(&new[6..12]);
        }
        if e[6..12] != old[6..12] {
            let (height, ascent) = style_metrics(mac, &e)?;
            e[2..4].copy_from_slice(&height.to_be_bytes());
            e[4..6].copy_from_slice(&ascent.to_be_bytes());
        }
        Ok(e)
    };
    let index_at =
        |runs: &[(u16, u16)], at: u16| runs.iter().rev().find(|r| r.0 <= at).map_or(0, |r| r.1);
    if from >= to {
        let old = styles
            .table
            .get(usize::from(index_at(&styles.runs, from.saturating_sub(1))))
            .copied()
            .unwrap_or([0; 18]);
        let e = changed(mac, old, false)?;
        let null = mac.long(mac.deref(sh) + 16);
        if null == 0 {
            return Ok(());
        }
        let mut scrap = mac.long(mac.deref(null) + 4);
        if scrap == 0 {
            scrap = handle_of(mac, &[0; 2])?;
            mac.set_long(mac.deref(null) + 4, scrap);
        }
        mac.resize_handle(scrap, 2 + SCRP_ST);
        let p = mac.deref(scrap);
        mac.set_word(p, 1);
        mac.set_long(p + 2, 0);
        mac.set_bytes(p + 6, &e[2..18]);
        return Ok(());
    }
    // The runs split at the selection's ends.
    for at in [from, to] {
        if at < length && !styles.runs.iter().any(|r| r.0 == at) {
            let index = index_at(&styles.runs, at);
            styles.runs.push((at, index));
            styles.runs.sort_by_key(|r| r.0);
        }
    }
    styles.recount();
    let within: Vec<usize> = (0..styles.runs.len())
        .filter(|&i| styles.runs[i].0 >= from && styles.runs[i].0 < to)
        .collect();
    let toggle_off = mode & DO_TOGGLE != 0
        && within.iter().all(|&i| {
            let e = styles.table.get(usize::from(styles.runs[i].1));
            e.is_some_and(|e| e[8] & face_bits == face_bits)
        });
    for i in within {
        let old_index = usize::from(styles.runs[i].1);
        let Some(&old) = styles.table.get(old_index) else {
            continue;
        };
        let e = changed(mac, old, toggle_off)?;
        if e[2..] == old[2..] {
            continue;
        }
        let count = |t: &[u8; 18]| u16::from_be_bytes([t[0], t[1]]);
        let set_count = |t: &mut [u8; 18], c: u16| t[..2].copy_from_slice(&c.to_be_bytes());
        let c = count(&styles.table[old_index]).saturating_sub(1);
        set_count(&mut styles.table[old_index], c);
        let index = if let Some(k) = styles.table.iter().position(|t| t[2..] == e[2..]) {
            k
        } else if let Some(k) = styles.table.iter().position(|t| count(t) == 0) {
            styles.table[k] = e;
            set_count(&mut styles.table[k], 0);
            k
        } else {
            let mut fresh = e;
            set_count(&mut fresh, 0);
            styles.table.push(fresh);
            styles.table.len() - 1
        };
        let c = count(&styles.table[index]) + 1;
        set_count(&mut styles.table[index], c);
        styles.runs[i].1 = index as u16;
    }
    styles.runs.dedup_by(|later, earlier| later.1 == earlier.1);
    styles.recount();
    styles.write(mac, sh, length);
    if redraw {
        mac.te_cal_text(h)?;
        let view = mac.rect(mac.deref(h) + 8);
        mac.te_draw(h, &crate::quickdraw::region::Region::rect(view), true, None)?;
        if mac.te_shown(h) {
            mac.te_invert_selection(h)?;
        }
    }
    Ok(())
}

/// A style's line height and ascent: its font's ascent, descent and
/// leading in its size and face, as the port would have them.
fn style_metrics(mac: &mut Mac, e: &[u8; 18]) -> Result<(u16, u16), Stop> {
    let port = mac.the_port();
    let saved = (
        mac.word(port + 68),
        mac.word(port + 70),
        mac.word(port + 74),
    );
    mac.set_word(port + 68, u16::from_be_bytes([e[6], e[7]]));
    mac.set_word(port + 70, u16::from_be_bytes([e[8], e[9]]));
    mac.set_word(port + 74, u16::from_be_bytes([e[10], e[11]]));
    let info = mac.font_info();
    mac.set_word(port + 68, saved.0);
    mac.set_word(port + 70, saved.1);
    mac.set_word(port + 74, saved.2);
    let [ascent, descent, _, leading] = info?;
    Ok(((ascent + descent + leading) as u16, ascent as u16))
}

/// A styled record's text made one run, in the style its first run had,
/// to its length plus one -- as `TESetText` leaves it [measured: `testyle`
/// `styled:text`].
pub(crate) fn one_run(mac: &mut Mac, h: u32) {
    let sh = mac.long(mac.deref(h) + TX_FONT);
    let mut styles = Styles::read(mac, sh);
    let first = styles.runs.first().map_or(0, |r| r.1);
    styles.runs = vec![(0, first)];
    styles.recount();
    let length = mac.word(mac.deref(h) + TE_LENGTH);
    styles.write(mac, sh, length);
}

/// `_TEDispatch` (`$A83D`): the selector on top of the stack, the call's
/// parameters under it, its result's room under those.
pub fn te_dispatch(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let sp = mac.cpu.registers.sp();
    let selector = mac.word(sp);
    let (params, result) = match selector {
        1 => (12, 0),
        3 => (18, 0),
        4 => (4, 4),
        5 => (8, 0),
        7 => (16, 0),
        8 => (6, 4),
        9 => (12, 4),
        10 => (12, 2),
        12 => (10, 0),
        s => return Err(Stop::Unsupported(format!("_TEDispatch selector {s}"))),
    };
    let mut args = Args::at(sp + 2, params);
    let value = match selector {
        1 => {
            let mode = args.word(mac);
            let style = args.long(mac);
            let redraw = args.boolean(mac);
            let h = args.long(mac);
            set_style(mac, h, mode, style, redraw)?;
            None
        }
        3 => {
            let offset = args.word(mac) as i16;
            let style = args.long(mac);
            let height = args.long(mac);
            let ascent = args.long(mac);
            let h = args.long(mac);
            get_style(mac, h, offset, style, height, ascent);
            None
        }
        4 => {
            let h = args.long(mac);
            Some(if mac.te_styled(h) {
                mac.long(mac.deref(h) + TX_FONT)
            } else {
                0
            })
        }
        5 => {
            let sh = args.long(mac);
            let h = args.long(mac);
            if mac.te_styled(h) {
                let te = mac.deref(h);
                mac.set_long(te + TX_FONT, sh);
            }
            None
        }
        7 => {
            let text = args.long(mac);
            let len = args.long(mac);
            let scrap = args.long(mac);
            let h = args.long(mac);
            styl_insert(mac, h, text, len, scrap)?;
            None
        }
        8 => {
            let offset = args.word(mac) as i16;
            let h = args.long(mac);
            Some(get_point(mac, h, offset)?)
        }
        10 => {
            let mode = args.long(mac);
            let style = args.long(mac);
            let h = args.long(mac);
            Some(continuous_style(mac, h, mode, style))
        }
        // TECustomHook(which, VAR addr, hTE): the hook put in, the one it
        // replaces given back [measured: `tehook` `hooks`].
        12 => {
            let which = args.word(mac);
            let addr = args.long(mac);
            let h = args.long(mac);
            if which > 3 {
                return Err(Stop::Unsupported(format!("TECustomHook: hook {which}")));
            }
            let old = mac.te_set_hook(h, u32::from(which), mac.long(addr));
            mac.set_long(addr, old);
            None
        }
        _ => {
            let end = args.long(mac) as i32;
            let start = args.long(mac) as i32;
            let h = args.long(mac);
            Some(get_height(mac, h, end, start))
        }
    };
    let at = sp + 2 + params;
    if let Some(v) = value {
        match result {
            4 => mac.set_long(at, v),
            2 => mac.set_byte(at, v as u8),
            _ => {}
        }
    }
    mac.cpu.registers.set_sp(at);
    Ok(Answer::Nothing)
}

/// `TEGetStyle(offset, VAR theStyle, VAR lineHeight, VAR fontAscent,
/// hTE)`: the style of the run the offset is in, held to the text --
/// font, face and its filler byte, size, colour -- and that style's line
/// height and ascent [measured: `tecontin` `get`, past both ends too]. A
/// plain record's own [inferred: not measured].
fn get_style(mac: &mut Mac, h: u32, offset: i16, style: u32, height: u32, ascent: u32) {
    let te = mac.deref(h);
    let length = mac.word(te + TE_LENGTH);
    let e = if mac.te_styled(h) {
        let styles = Styles::read(mac, mac.long(te + TX_FONT));
        // Held to the last character: at the end, or past it, its style.
        let at = (offset.max(0) as u16).min(length.saturating_sub(1));
        let index = styles
            .runs
            .iter()
            .rev()
            .find(|r| r.0 <= at)
            .map_or(0, |r| r.1);
        styles
            .table
            .get(usize::from(index))
            .copied()
            .unwrap_or([0; 18])
    } else {
        let mut e = [0u8; 18];
        e[2..4].copy_from_slice(&mac.word(te + LINE_HEIGHT).to_be_bytes());
        e[4..6].copy_from_slice(&mac.word(te + FONT_ASCENT).to_be_bytes());
        e[6..8].copy_from_slice(&mac.word(te + TX_FONT).to_be_bytes());
        e[8] = mac.byte(te + TX_FONT + 2);
        e[10..12].copy_from_slice(&mac.word(te + TX_SIZE).to_be_bytes());
        e
    };
    mac.set_bytes(style, &e[6..18]);
    mac.set_bytes(height, &e[2..4]);
    mac.set_bytes(ascent, &e[4..6]);
}

/// `TEContinuousStyle(VAR mode, VAR aStyle, hTE): BOOLEAN`: the
/// selection's characters' font, face, size and colour -- each of `mode`'s
/// bits (1 font, 2 face, 4 size, 8 colour) cleared where they are not all
/// one, the face kept if they share a style bit; `aStyle` filled whole from
/// the first character's style, its face the bits all share; at an
/// insertion point, the character's before it (the first, at 0). True if
/// no bit asked was cleared [measured: `tecontin`]. Not a record's null
/// style, which MacLoom never sets.
fn continuous_style(mac: &mut Mac, h: u32, mode_at: u32, style_at: u32) -> u32 {
    let te = mac.deref(h);
    let (from, to) = (mac.word(te + SEL_START), mac.word(te + SEL_START + 2));
    let is_styled = mac.te_styled(h);
    let elements: Vec<[u8; 18]> = if is_styled {
        let styles = Styles::read(mac, mac.long(te + TX_FONT));
        let at = |c: u16| {
            let index = styles
                .runs
                .iter()
                .rev()
                .find(|r| r.0 <= c)
                .map_or(0, |r| r.1);
            styles
                .table
                .get(usize::from(index))
                .copied()
                .unwrap_or([0; 18])
        };
        if from >= to {
            vec![at(from.saturating_sub(1))]
        } else {
            let mut v: Vec<[u8; 18]> = styles
                .runs
                .iter()
                .filter(|r| r.0 > from && r.0 < to)
                .map(|r| {
                    styles
                        .table
                        .get(usize::from(r.1))
                        .copied()
                        .unwrap_or([0; 18])
                })
                .collect();
            v.insert(0, at(from));
            v
        }
    } else {
        // A plain record's text is all one style: the record's own
        // [inferred: not measured].
        let mut e = [0u8; 18];
        e[6..8].copy_from_slice(&mac.word(te + TX_FONT).to_be_bytes());
        e[8] = mac.byte(te + TX_FONT + 2);
        e[10..12].copy_from_slice(&mac.word(te + TX_SIZE).to_be_bytes());
        vec![e]
    };
    let first = elements[0];
    let face = elements.iter().fold(0xFF, |f, e| f & e[8]);
    let same = |range: std::ops::Range<usize>| {
        elements
            .iter()
            .all(|e| e[range.clone()] == first[range.clone()])
    };
    let mut mode = mac.word(mode_at);
    let asked = mode;
    if !same(6..8) {
        mode &= !1;
    }
    if !same(8..9) && face == 0 {
        mode &= !2;
    }
    if !same(10..12) {
        mode &= !4;
    }
    if !same(12..18) {
        mode &= !8;
    }
    mac.set_word(mode_at, mode);
    mac.set_bytes(style_at, &first[6..8]);
    mac.set_byte(style_at + 2, face);
    mac.set_byte(style_at + 3, first[9]);
    mac.set_bytes(style_at + 4, &first[10..18]);
    u32::from(mode & 0xF == asked & 0xF)
}

/// `TEGetHeight`: the lines from `start` to `end` (either way about,
/// counted from 1, held to the record's), their height together [measured:
/// `testyle` `height`: (0, 0) one line, (9, 1) the five there are].
fn get_height(mac: &Mac, h: u32, end: i32, start: i32) -> u32 {
    let n = i32::from(mac.word(mac.deref(h) + N_LINES)).max(1);
    let (a, b) = (start.min(end).clamp(1, n), start.max(end).clamp(1, n));
    let boxes = mac.te_line_boxes(h);
    (a..=b)
        .map(|i| i32::from(boxes.get(i as usize - 1).map_or(0, |x| x.1)))
        .sum::<i32>() as u32
}

/// `TEGetPoint`: where a character is -- its left edge, and the bottom of
/// its line; past the end, the end of the last line [measured: `testyle`
/// `point`].
fn get_point(mac: &mut Mac, h: u32, offset: i16) -> Result<u32, Stop> {
    let len = mac.word(mac.deref(h) + TE_LENGTH);
    let offset = offset.clamp(0, len as i16) as usize;
    let caret = mac.te_caret_point(h, offset)?;
    Ok((u32::from(caret.0 as u16) << 16) | u32::from(caret.1 as u16))
}

/// `TEStylInsert(text, length, hST, hTE)`: the text put in at the
/// selection, the selection after it -- as `TEInsert`; in a styled record
/// in the scrap's first style where it gives one, else in the style it
/// falls in, the runs split [measured: `testyle` `insert`].
fn styl_insert(mac: &mut Mac, h: u32, text: u32, len: u32, scrap: u32) -> Result<(), Stop> {
    let at = mac.word(mac.deref(h) + SEL_START);
    let bytes = mac.bytes(text, len as usize);
    if mac.te_styled(h) {
        let sh = mac.long(mac.deref(h) + TX_FONT);
        let mut styles = Styles::read(mac, sh);
        // The scrap's styles, each from its start in the text to the next's.
        let count = if scrap == 0 {
            0
        } else {
            u32::from(mac.word(mac.deref(scrap)))
        };
        let mut pieces = Vec::new();
        for k in 0..count {
            let e = mac.deref(scrap) + 2 + SCRP_ST * k;
            let start = mac.long(e).min(len);
            let end = if k + 1 < count {
                mac.long(e + SCRP_ST).min(len)
            } else {
                len
            };
            let mut element = [0u8; 18];
            element[2..].copy_from_slice(&mac.bytes(e + 4, (SCRP_ST - 4) as usize));
            pieces.push((start as u16, end as u16, styles.index_of(element)));
        }
        styles.insert(at, len as u16, pieces.first().map(|p| p.2));
        for &(start, end, index) in pieces.iter().skip(1) {
            styles.apply(at + start, at + end, index);
        }
        styles.recount();
        let length = mac.word(mac.deref(h) + TE_LENGTH) + len as u16;
        styles.write(mac, sh, length);
    }
    mac.te_insert_at(h, &bytes)
}
