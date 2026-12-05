//! QuickDraw's text and the Font Manager's part in it: the port's text
//! fields, metrics and widths, and glyphs drawn from the System's `FONT`
//! resources (`quickdraw::font`).
//!
//! Plain style only, so far; a font scaled from another size has its
//! metrics and widths scaled, its glyphs not yet (drawn as made).

use std::collections::HashSet;

use crate::dispatch::{Answer, Args};
use crate::mac::{Mac, Stop};
use crate::quickdraw::font::{Choice, Font, choose, style_extras};

// GrafPort fields.
const PORT_BITS: u32 = 2;
const VIS_RGN: u32 = 24;
const CLIP_RGN: u32 = 28;
const PN_LOC: u32 = 48;
const TX_FONT: u32 = 68;
const TX_FACE: u32 = 70;
const TX_MODE: u32 = 72;
const TX_SIZE: u32 = 74;
const SP_EXTRA: u32 = 76;
/// `FractEnable`: fractional widths on (`SetFractEnable`).
const FRACT_ENABLE: u32 = 0xBF4;
/// `ResLoad`.
const RES_LOAD: u32 = 0xA5E;

impl Mac {
    /// The font the current port draws in, and how it is scaled.
    fn current_font(&mut self) -> Result<(Choice, Font), Stop> {
        let port = self.the_port();
        let (family, size) = (
            self.word(port + TX_FONT) as i16,
            self.word(port + TX_SIZE) as i16,
        );
        let system = self.system.as_ref().ok_or_else(|| {
            Stop::Unsupported("text needs the System file's fonts: none was given".into())
        })?;
        // The program's fonts, then the System's.
        let forks = [&self.app, system];
        let choice = choose(&forks, family, size)
            .ok_or_else(|| Stop::Unsupported(format!("no font for family {family} at {size}")))?;
        if let std::collections::btree_map::Entry::Vacant(slot) = self.fonts.entry(choice.id) {
            let data = crate::quickdraw::font::font_resource(&forks, choice.id)
                .map(<[u8]>::to_vec)
                .unwrap_or_default();
            let font = Font::parse(&data)
                .ok_or_else(|| Stop::Unsupported(format!("FONT {} unreadable", choice.id)))?;
            slot.insert(font);
        }
        self.font_manager_reads(choice.id);
        Ok((choice, self.fonts[&choice.id].clone()))
    }

    /// The font's handle, as the Font Manager has it read whenever it
    /// swaps a font in -- an `NFNT`, else a `FONT`, with `ROMMapInsert`
    /// and `TmpResLoad` set ($7FB6-$7FFC in the System's patch) -- and
    /// given a height table (`add_height_table`). Of the fonts, the Plus's
    /// ROM has Chicago 12 alone, which needs none [read out: the ROM, its
    /// one font record $41F28C]; the rest are the System file's, read
    /// into the heap [observed: Disk Copy's Geneva 9, 2152 bytes in the
    /// System, 2594 in the Mac's heap].
    pub(crate) fn font_manager_reads(&mut self, id: i16) -> u32 {
        const ROM_FONTS: [i16; 1] = [12];
        let load = self.byte(RES_LOAD);
        self.set_byte(RES_LOAD, 0xFF);
        let h = if ROM_FONTS.contains(&id) {
            self.rom_resource(*b"FONT", id)
        } else {
            self.resource(*b"NFNT", id)
                .or_else(|| self.resource(*b"FONT", id))
        }
        .unwrap_or(0);
        self.set_byte(RES_LOAD, load);
        if h != 0 {
            self.add_height_table(h);
        }
        h
    }

    /// A font record's height table, as the Font Manager adds one where
    /// `fontType`'s bit 0 says it has none ($832A in the System's patch):
    /// the handle grown by a word for each character from `firstChar` to
    /// two past `lastChar` (after the width table, where bit 1 says there
    /// is one), bit 0 set, and each character's word its first row with
    /// ink (high byte) and how many rows on (low byte), nought where it
    /// has no columns. Its columns are looked at in 32-bit windows from
    /// the word it begins in; a window with no ink makes the word nought
    /// and ends the character. The table's last word is not written.
    fn add_height_table(&mut self, h: u32) {
        let p = self.deref(h);
        if p == 0 || p >= 0x40_0000 {
            return;
        }
        let font_type = self.word(p);
        if font_type & 1 != 0 {
            return;
        }
        let count = u32::from(
            self.word(p + 4)
                .wrapping_sub(self.word(p + 2))
                .wrapping_add(3),
        ) * 2;
        let high = self.word(p + 10) as i16;
        let ow_t_loc = if high > 0 {
            u32::from(high as u16) << 16
        } else {
            0
        } | u32::from(self.word(p + 16));
        let ow_table = ow_t_loc.wrapping_add(8).wrapping_mul(2);
        let locations = ow_table.wrapping_sub(count);
        let (mut table, mut size) = (ow_table + count, ow_table + 2 * count);
        if font_type & 2 != 0 {
            table += count;
            size += count;
        }
        if self.resize_handle(h, size) != 0 {
            return;
        }
        let p = self.deref(h);
        self.set_word(p, font_type | 1);
        let rows = u32::from(self.word(p + 14));
        let row_bytes = u32::from(self.word(p + 24)) * 2;
        let left = |bits: i32| -> u32 {
            if bits <= 0 {
                0
            } else {
                (0xFFFF_u32 << (16 - bits.min(16))) & 0xFFFF
            }
        };
        for i in 0..count / 2 - 1 {
            let at = p + locations + 2 * i;
            let mut column = self.word(at);
            let mut width = i32::from(self.word(at + 2).wrapping_sub(column) as i16);
            let (mut first, mut past) = if width == 0 { (0, 0) } else { (0xFFu8, 0u8) };
            while width != 0 {
                let window = p + 26 + u32::from(column >> 4) * 2;
                let bit = i32::from(column & 15);
                let mut mask = (0xFFFF_u32 >> bit) << 16;
                column = column.wrapping_add((16 - bit) as u16);
                width -= 16 - bit;
                if width < 0 {
                    mask &= left(width + 16) << 16;
                } else if width > 0 {
                    mask |= left(width.min(16));
                    width -= 16;
                    column = column.wrapping_add(16);
                }
                let ink = |mac: &Mac, r: u32| mac.long(window + r * row_bytes) & mask != 0;
                let Some(top) = (0..rows).find(|&r| ink(self, r)) else {
                    (first, past) = (0, 0);
                    break;
                };
                first = first.min(top as u8);
                let bottom = (0..rows).rev().find(|&r| ink(self, r)).map_or(0, |r| r + 1);
                past = past.max(bottom as u8);
                if width <= 0 {
                    break;
                }
            }
            self.set_byte(p + table + 2 * i, first);
            self.set_byte(p + table + 2 * i + 1, past.wrapping_sub(first));
        }
    }

    /// A character's advance, scaled to the size asked, with the style's
    /// extra (`style_extra`).
    fn advance(choice: Choice, font: &Font, c: u8, extra: i16) -> i16 {
        choice.scale_width(font.glyph(c).advance) + extra
    }

    /// What the current style adds to every advance, for the current font.
    fn style_extra(&self, choice: Choice) -> i16 {
        self.style_extra_at(choice.family, choice.asked)
    }

    /// What the current style adds to every advance, a family at a size.
    fn style_extra_at(&self, family: i16, size: i16) -> i16 {
        let face = self.face();
        let extras = self.system.as_ref().map_or([1, 0, 0, 1, 2, -1, 1], |s| {
            style_extras(&[&self.app, s], family, size)
        });
        (0..7)
            .filter(|k| face & (1 << k) != 0)
            .map(|k| extras[k])
            .sum()
    }

    /// With `FractEnable` ($0BF4) set, text's advances in 16.16 fixed,
    /// at the size the font was made: each the family's `FOND` width in
    /// the table for the style's bold and italic (Times has all four), the
    /// plain one where it lacks it and the `FOND`'s property for each of
    /// those styles added; and the property for each other style, outline
    /// 1/16 em -- times the size. The pen moves by them and each glyph is
    /// drawn where the pen rounds to, bold's glyph smeared as ever but no
    /// wider; the pen and a width left at the total, its fraction dropped
    /// (71.65 is 71) [measured: `glyphstate`, Times 12 "ACTION Files"
    /// plain, bold, italic, both, underline and outline, `width`]. None
    /// otherwise: the strike's whole advances.
    fn fract_advances(&self, choice: Choice) -> Option<Vec<i32>> {
        if self.byte(FRACT_ENABLE) == 0 {
            return None;
        }
        let system = self.system.as_ref()?;
        let forks = [&self.app, system];
        let face = u16::from(self.face());
        let props = crate::quickdraw::font::fond_properties(&forks, choice.family)?;
        let (widths, covered) =
            match crate::quickdraw::font::fond_widths(&forks, choice.family, face & 3) {
                Some(w) => (w, face & 3),
                None => (
                    crate::quickdraw::font::fond_widths(&forks, choice.family, 0)?,
                    0,
                ),
            };
        let extra: i32 = (0..7)
            .filter(|&k| face & (1 << k) != 0 && covered & (1 << k) == 0)
            .map(|k| i32::from(props[k]))
            .sum();
        let size = i32::from(choice.made);
        Some(
            widths
                .iter()
                .map(|&w| ((i32::from(w) + extra) * size) << 4)
                .collect(),
        )
    }

    /// The current port's style.
    fn face(&self) -> u8 {
        self.byte(self.the_port() + TX_FACE)
    }

    /// The current font's ascent, descent, widMax and leading, as
    /// `GetFontInfo` gives them. The style's part [measured: `styles`
    /// `info`, Chicago]: widMax by the style's extra; outline and shadow a
    /// row more of ascent, and outline 1 and shadow 2 rows more of descent.
    pub(crate) fn font_info(&mut self) -> Result<[i16; 4], Stop> {
        let (choice, font) = self.current_font()?;
        let face = self.face();
        let extra = self.style_extra(choice);
        let raised = i16::from(face & (OUTLINE | SHADOW) != 0);
        let lowered = i16::from(face & OUTLINE != 0) + 2 * i16::from(face & SHADOW != 0);
        Ok([
            choice.scale(font.ascent) + raised,
            choice.scale(font.descent) + lowered,
            choice.scale(font.wid_max) + extra,
            choice.scale(font.leading),
        ])
    }

    /// Text drawn at a place in the current port, the pen left after it.
    pub(crate) fn draw_text_at(&mut self, h: i16, v: i16, bytes: &[u8]) -> Result<(), Stop> {
        let port = self.the_port();
        self.set_word(port + 48, v as u16);
        self.set_word(port + 50, h as u16);
        self.draw_text(bytes)
    }

    /// The port's `spExtra`: what each space adds, 16.16.
    fn space_extra_of_port(&self) -> i32 {
        self.long(self.the_port() + SP_EXTRA) as i32
    }

    /// The width of text: its advances, and the port's `spExtra` for each
    /// space, summed in 16.16 and the fraction dropped, toward minus
    /// infinity [measured: `spaceextra` `width`, `TextWidth`,
    /// `StringWidth` and `CharWidth` alike].
    pub(crate) fn text_width(&mut self, bytes: &[u8]) -> Result<i16, Stop> {
        let (choice, font) = self.current_font()?;
        #[allow(clippy::naive_bytecount)]
        let spaces = bytes.iter().filter(|&&c| c == b' ').count() as i32;
        let added = spaces.wrapping_mul(self.space_extra_of_port());
        if let Some(fract) = self.fract_advances(choice) {
            let total: i32 = bytes.iter().map(|&c| fract[usize::from(c)]).sum();
            return Ok(choice.scale_width(((total + added) >> 16) as i16));
        }
        let extra = self.style_extra(choice);
        let whole: i32 = bytes
            .iter()
            .map(|&c| i32::from(Self::advance(choice, &font, c, extra)))
            .sum();
        Ok((((whole << 16) + added) >> 16) as i16)
    }

    /// Text drawn at the pen, the pen moved past it.
    ///
    /// In a font at the size it was made, each glyph is drawn from the
    /// strike and the pen moved by its advance [measured: `fonts` `draw`,
    /// every size the System has]. In a font scaled from another size, the
    /// line is drawn at the size made, then stretched as `StdText` stretches
    /// it (below) [measured: `fonts` `draw`, every scaled line].
    fn draw_text(&mut self, bytes: &[u8]) -> Result<(), Stop> {
        let (choice, font) = self.current_font()?;
        let port = self.the_port();
        let mode = self.word(port + TX_MODE);
        let (h, v) = (
            self.word(port + PN_LOC + 2) as i16,
            self.word(port + PN_LOC) as i16,
        );
        // Each character's advance in 16.16 -- the font's fractional
        // widths where it has them (`fract_advances`), else its whole
        // advance with the style's extra -- and the port's `spExtra` added
        // to each space. A glyph is drawn at the sum before it rounded,
        // half up; the pen left at the whole sum, its fraction dropped
        // [measured: `spaceextra` `draw`, and Chicago and bold; `glyphstate`
        // `underline12f`].
        let extra = self.style_extra_at(choice.family, choice.made);
        let space = self.space_extra_of_port();
        let fixed: Vec<i32> = match self.fract_advances(choice) {
            Some(f) => bytes.iter().map(|&c| f[usize::from(c)]).collect(),
            None => bytes
                .iter()
                .map(|&c| i32::from(font.glyph(c).advance + extra) << 16)
                .collect(),
        };
        let fixed: Vec<i32> = fixed
            .into_iter()
            .zip(bytes)
            .map(|(a, &c)| if c == b' ' { a.wrapping_add(space) } else { a })
            .collect();
        let at = |i: usize| -> i16 {
            let sum: i32 = fixed[..i].iter().sum();
            ((sum + 0x8000) >> 16) as i16
        };
        let bits = self.bitmap_of(port + PORT_BITS);
        // A hidden pen draws nothing: the line clipped away whole, the pen
        // still moved past it [measured: `hidepen`].
        let clip = if self.pen_visible() {
            self.region(self.long(port + VIS_RGN))
                .sect(&self.region(self.long(port + CLIP_RGN)))
                .sect(&crate::quickdraw::region::Region::rect(bits.2))
        } else {
            crate::quickdraw::region::Region::empty()
        };
        // The line at the size made, styled: each glyph styled on its own,
        // relative to the pen and the baseline, and all of them OR'd -- a
        // style's extra that size's [measured: `glyphstate` `bold48`, Times
        // bold 12 stretched four times].
        let face = self.face();
        let mut drawn: HashSet<(i16, i16)> = HashSet::new();
        for (i, &c) in bytes.iter().enumerate() {
            let x = at(i);
            let g = font.glyph(c);
            let start = x + font.kern_max + g.offset;
            let mut glyph: HashSet<(i16, i16)> = HashSet::new();
            for row in 0..font.height {
                for col in 0..g.image_width {
                    if font.strike_pixel(g.column + col, row) {
                        glyph.insert((start + col as i16, row as i16 - font.ascent));
                    }
                }
            }
            drawn.extend(slanted(&glyph, face, font.descent));
        }
        // The underline runs to the total rounded, the pen to it with its
        // fraction dropped [measured: `glyphstate` `underline12f`, 72 and
        // 71].
        let line_end = at(bytes.len());
        let x = (fixed.iter().sum::<i32>() >> 16) as i16;
        // The underline joins the line before it is hollowed, and is
        // outlined and shadowed with it [measured: `styles`, 25, 127].
        if face & UNDERLINE != 0 {
            let gaps = underline(&drawn, line_end);
            drawn.extend(gaps.into_iter().map(|x| (x, 1)));
        }
        let drawn = hollowed(&drawn, face);
        if choice.made == choice.asked {
            if mode.trailing_zeros() >= 2 {
                self.copy_text_box(&drawn, (h, v), x, &font, bits, &clip, mode);
            } else {
                for &(px, py) in &drawn {
                    if clip.contains(crate::quickdraw::rect::Point {
                        v: v + py,
                        h: h + px,
                    }) {
                        self.text_pixel(bits, h + px, v + py, mode);
                    }
                }
            }
            self.set_word(port + PN_LOC + 2, (h + x) as u16);
            return Ok(());
        }
        // Scaled: from the top of the font's rectangle.
        let on: HashSet<(i16, i16)> = drawn
            .into_iter()
            .map(|(px, py)| (px, py + font.ascent))
            .collect();
        self.draw_scaled(&on, choice, &font, x, (h, v), mode, bits, &clip);
        Ok(())
    }

    /// Scaled: the line drawn at the size made into a buffer, and its
    /// rectangle -- the pen's h to h plus the line's width (32 more in
    /// `srcOr`, `srcXor` and `srcBic`), the font's ascent above the
    /// baseline to its rectangle's height -- stretched to that
    /// rectangle mapped from the size made to the size asked about the
    /// pen, as `MapRect` maps it; the pen moved by the width times the
    /// sizes' ratio, the fraction dropped [read out: the Plus ROM's
    /// `StdText`, $408F26 to $409652; `MapPt`, $40E596]. The ratio is
    /// the Font Manager's, in 8.8, rounded: Geneva 11 from 12 is
    /// 235/256, Monaco 10 from 9 284/256, Times 9 from 10 230/256
    /// [measured: `fonts` `draw`, every line's pen and stretch].
    #[allow(clippy::too_many_arguments)]
    fn draw_scaled(
        &mut self,
        on: &HashSet<(i16, i16)>,
        choice: Choice,
        font: &Font,
        width: i16,
        (h, v): (i16, i16),
        mode: u16,
        bits: (u32, u32, crate::quickdraw::rect::Rect),
        clip: &crate::quickdraw::region::Region,
    ) {
        let port = self.the_port();
        let (to, from) = (i32::from(choice.asked), i32::from(choice.made));
        let (numer, denom) = ((to * 512 + from) / (2 * from), 256);
        let map = |d: i32| -> i16 {
            let m = (d.abs() * numer + denom / 2) / denom;
            (if d < 0 { -m } else { m }) as i16
        };
        let span = i32::from(width) + if (1..=3).contains(&(mode & 7)) { 32 } else { 0 };
        let src_top = -font.ascent;
        let src_h = i32::from(font.height).max(1);
        let (dst_left, dst_right) = (h, h + map(span));
        let (dst_top, dst_bottom) = (
            v + map(i32::from(src_top)),
            v + map(i32::from(src_top) + src_h),
        );
        let (dst_w, dst_h) = (
            i32::from(dst_right - dst_left),
            i32::from(dst_bottom - dst_top),
        );
        if span > 0 && dst_w > 0 && dst_h > 0 {
            let cols = crate::managers::quickdraw::stretch_map(span, dst_w, true);
            let rows = crate::managers::quickdraw::stretch_map(src_h, dst_h, false);
            let copy = mode.trailing_zeros() >= 2;
            for (dy, ys) in rows.iter().enumerate() {
                for (dx, xs) in cols.iter().enumerate() {
                    let set = ys
                        .iter()
                        .any(|&sy| xs.iter().any(|&sx| on.contains(&(sx as i16, sy as i16))));
                    let (x, y) = (dst_left + dx as i16, dst_top + dy as i16);
                    if copy {
                        if clip.contains(crate::quickdraw::rect::Point { v: y, h: x }) {
                            self.text_copy_pixel(bits, x, y, set != (mode & 4 != 0));
                        }
                    } else if set && clip.contains(crate::quickdraw::rect::Point { v: y, h: x }) {
                        self.text_pixel(bits, x, y, mode);
                    }
                }
            }
        }
        let advance = i32::from(width) * numer / denom;
        self.set_word(port + PN_LOC + 2, (i32::from(h) + advance) as u16);
    }

    /// A bitmap's base, row bytes and bounds.
    fn bitmap_of(&self, at: u32) -> (u32, u32, crate::quickdraw::rect::Rect) {
        (
            self.long(at) & 0x00FF_FFFF,
            u32::from(self.word(at + 4) & 0x3FFF),
            self.rect(at + 6),
        )
    }

    /// One of a glyph's pixels set in the text mode: `srcOr` sets it,
    /// `srcXor` inverts it, `srcBic` clears it (`srcCopy` sets it, its
    /// glyph's background not yet cleared).
    /// A line drawn in `srcCopy` (and `notSrcCopy`): made in a buffer and
    /// copied whole, as `StdText` copies it -- its box, the pen's start to
    /// its end and the font's ascent to its descent, the glyphs' white with
    /// it [measured: the Alarm Clock's seconds, drawn over the last ones,
    /// `teachtext-da-alarm`].
    #[allow(clippy::too_many_arguments)]
    fn copy_text_box(
        &mut self,
        drawn: &HashSet<(i16, i16)>,
        (h, v): (i16, i16),
        width: i16,
        font: &Font,
        bits: (u32, u32, crate::quickdraw::rect::Rect),
        clip: &crate::quickdraw::region::Region,
        mode: u16,
    ) {
        let lo = drawn.iter().map(|p| p.0).min().unwrap_or(0).min(0);
        let hi = drawn.iter().map(|p| p.0 + 1).max().unwrap_or(0).max(width);
        for py in -font.ascent..font.descent {
            for px in lo..hi {
                let (gx, gy) = (h + px, v + py);
                if clip.contains(crate::quickdraw::rect::Point { v: gy, h: gx }) {
                    self.text_copy_pixel(
                        bits,
                        gx,
                        gy,
                        drawn.contains(&(px, py)) != (mode & 4 != 0),
                    );
                }
            }
        }
    }

    /// A pixel of a line copied: the foreground where `on`, else the
    /// background.
    fn text_copy_pixel(
        &mut self,
        (base, row_bytes, bounds): (u32, u32, crate::quickdraw::rect::Rect),
        x: i16,
        y: i16,
        on: bool,
    ) {
        let col = (i32::from(x) - i32::from(bounds.left)) as u32;
        let row = (i32::from(y) - i32::from(bounds.top)) as u32;
        let at = base + row * row_bytes + col / 8;
        let bit = 0x80u8 >> (col & 7);
        let byte = self.byte(at);
        let (fg, bk) = self.port_colors();
        let black = if on { fg } else { bk };
        self.set_byte(at, if black { byte | bit } else { byte & !bit });
    }

    fn text_pixel(
        &mut self,
        (base, row_bytes, bounds): (u32, u32, crate::quickdraw::rect::Rect),
        x: i16,
        y: i16,
        mode: u16,
    ) {
        let col = (i32::from(x) - i32::from(bounds.left)) as u32;
        let row = (i32::from(y) - i32::from(bounds.top)) as u32;
        let at = base + row * row_bytes + col / 8;
        let bit = 0x80u8 >> (col & 7);
        let byte = self.byte(at);
        // In the port's colours: or draws the glyph in the foreground, bic
        // in the background (`Mac::port_colors`).
        let (fg, bk) = self.port_colors();
        let set = |on: bool| if on { byte | bit } else { byte & !bit };
        let new = match mode & 3 {
            2 => byte ^ bit,
            3 => set(bk),
            _ => set(fg),
        };
        self.set_byte(at, new);
    }
}

// The style bits of `txFace`.
const BOLD: u8 = 1;
const ITALIC: u8 = 2;
const UNDERLINE: u8 = 4;
const OUTLINE: u8 = 8;
const SHADOW: u8 = 16;

/// A glyph's pixels, relative to the pen and the baseline (y 0 the row
/// below the baseline's), made bold and italic as the style says
/// [measured: `styles` `draw`]: bold OR's the glyph with itself a pixel to
/// the right; italic moves each row right by half its height above the
/// bottom of the font's cell, `floor((descent - 1 - y) / 2)` -- a pixel for
/// every two rows up, none in the cell's last two.
fn slanted(glyph: &HashSet<(i16, i16)>, face: u8, descent: i16) -> HashSet<(i16, i16)> {
    let mut g = glyph.clone();
    if face & BOLD != 0 {
        g = g.iter().flat_map(|&(x, y)| [(x, y), (x + 1, y)]).collect();
    }
    if face & ITALIC != 0 {
        g = g
            .iter()
            .map(|&(x, y)| (x + (descent - 1 - y).div_euclid(2).max(0), y))
            .collect();
    }
    g
}

/// The line's pixels made outline or shadow, the whole line at once, so one
/// glyph's ring does not fall in its neighbour [measured: `styles` `draw`]:
/// outline is the line grown a pixel every way, less the line; shadow grown
/// a pixel up and left and two down and right; outline and shadow, three
/// down and right -- the shadow cast from the outline.
fn hollowed(line: &HashSet<(i16, i16)>, face: u8) -> HashSet<(i16, i16)> {
    if face & (OUTLINE | SHADOW) == 0 {
        return line.clone();
    }
    let high = match (face & OUTLINE != 0, face & SHADOW != 0) {
        (true, true) => 3,
        (false, true) => 2,
        _ => 1,
    };
    let mut grown = HashSet::new();
    for &(x, y) in line {
        for dy in -1..=high {
            for dx in -1..=high {
                grown.insert((x + dx, y + dy));
            }
        }
    }
    grown.difference(line).copied().collect()
}

/// The underline: the row below the baseline, from the pen's start to its
/// end, broken where a pixel drawn is at or beside it, so a descender
/// stands in a gap a pixel wide each side [measured: `styles` `draw`].
fn underline(drawn: &HashSet<(i16, i16)>, end: i16) -> Vec<i16> {
    (0..end)
        .filter(|&x| !(-1..=1).any(|dx| (0..=2).any(|y| drawn.contains(&(x + dx, y)))))
        .collect()
}

/// A Result, as each text trap ends with it.
#[allow(clippy::unnecessary_wraps)]
fn set_field(mac: &mut Mac, field: u32, value: u16) -> Result<Answer, Stop> {
    let port = mac.the_port();
    mac.set_word(port + field, value);
    Ok(Answer::Nothing)
}

/// `TextFont(font)` (`$A887`).
pub fn text_font(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let v = args.word(mac);
    set_field(mac, TX_FONT, v)
}

/// `TextFace(face)` (`$A888`): the style, a byte, kept in `txFace`.
pub fn text_face(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let face = args.word(mac) & 0xFF;
    let port = mac.the_port();
    mac.set_byte(port + TX_FACE, face as u8);
    Ok(Answer::Nothing)
}

/// `TextMode(mode)` (`$A889`).
pub fn text_mode(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let v = args.word(mac);
    set_field(mac, TX_MODE, v)
}

/// `TextSize(size)` (`$A88A`).
pub fn text_size(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let v = args.word(mac);
    set_field(mac, TX_SIZE, v)
}

/// `SpaceExtra(extra)` (`$A88E`): a Fixed, kept in `spExtra`.
pub fn space_extra(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let v = args.long(mac);
    let port = mac.the_port();
    mac.set_long(port + SP_EXTRA, v);
    Ok(Answer::Nothing)
}

/// `GetFontInfo(VAR info)` (`$A88B`): ascent, descent, widMax and leading,
/// scaled to the size asked [measured: `fonts` `info`].
pub fn get_font_info(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let info = args.long(mac);
    let values = mac.font_info()?;
    for (i, v) in values.into_iter().enumerate() {
        mac.set_word(info + 2 * i as u32, v as u16);
    }
    Ok(Answer::Nothing)
}

/// `CharWidth(ch): INTEGER` (`$A88D`): the character in the word's low
/// byte.
pub fn char_width(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.word(mac) as u8;
    Ok(Answer::Word(mac.text_width(&[c])? as u16))
}

/// `StringWidth(s): INTEGER` (`$A88C`).
pub fn string_width(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let s = mac.pstring(args.long(mac));
    Ok(Answer::Word(mac.text_width(&s)? as u16))
}

/// `TextWidth(textBuf, firstByte, byteCount): INTEGER` (`$A886`).
pub fn text_width_trap(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (buf, first, count) = (args.long(mac), args.word(mac), args.word(mac));
    let bytes = mac.bytes(buf + u32::from(first), usize::from(count));
    Ok(Answer::Word(mac.text_width(&bytes)? as u16))
}

/// `DrawChar(ch)` (`$A883`).
pub fn draw_char(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let c = args.word(mac) as u8;
    mac.draw_text(&[c])?;
    Ok(Answer::Nothing)
}

/// `DrawString(s)` (`$A884`).
pub fn draw_string(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let s = mac.pstring(args.long(mac));
    mac.draw_text(&s)?;
    Ok(Answer::Nothing)
}

/// `DrawText(textBuf, firstByte, byteCount)` (`$A885`).
pub fn draw_text(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (buf, first, count) = (args.long(mac), args.word(mac), args.word(mac));
    let bytes = mac.bytes(buf + u32::from(first), usize::from(count));
    mac.draw_text(&bytes)?;
    Ok(Answer::Nothing)
}

/// `SetFontLock(lockFlag)` (`$A903`): the current font kept in memory, or
/// let be purged -- fonts here are never purged.
pub fn set_font_lock(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let _lock = args.word(mac);
    Ok(Answer::Nothing)
}

/// `SetFScaleDisable(fontScaleDisable)` (`$A834`): `FScaleDisable` ($A63)
/// 1 or nought, and `LastSpExtra` ($B4C) -1, the width tables to be made
/// again [measured: `fscale`]. MacLoom's fonts are not yet scaled either
/// way.
pub fn set_f_scale_disable(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let disable = args.boolean(mac);
    mac.set_byte(0xA63, u8::from(disable));
    mac.set_long(0xB4C, u32::MAX);
    Ok(Answer::Nothing)
}

/// `SetFractEnable(fractEnable)` (`$A814`): `FractEnable` ($BF4) 1 or
/// nought, and `LastSpExtra` -1, as `SetFScaleDisable` [measured:
/// `fscale`]. Text in fractions: `Mac::fract_advances`.
pub fn set_fract_enable(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let enable = args.boolean(mac);
    mac.set_byte(FRACT_ENABLE, u8::from(enable));
    mac.set_long(0xB4C, u32::MAX);
    Ok(Answer::Nothing)
}

impl Mac {
    /// The font families by name: each `FOND`'s ID and name, and each
    /// size-0 `FONT`'s family (its ID / 128) and name -- the program's
    /// first, then the System's.
    fn font_families(&self) -> Vec<(i16, Vec<u8>)> {
        let mut out = Vec::new();
        for fork in [Some(&self.app), self.system.as_ref()]
            .into_iter()
            .flatten()
        {
            for r in &fork.resources {
                let Some(name) = &r.name else { continue };
                if r.kind == macloom_rsrc::OsType::new(b"FOND") {
                    out.push((r.id, name.clone()));
                } else if r.kind == macloom_rsrc::OsType::new(b"FONT") && r.id % 128 == 0 {
                    out.push((r.id / 128, name.clone()));
                }
            }
        }
        out
    }
}

/// `GetFNum(fontName, VAR theNum)` (`$A900`): the family of that name, its
/// letters' case aside; 0 where there is none [documented: Inside
/// Macintosh I-223].
pub fn get_f_num(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let name = mac.pstring(args.long(mac));
    let out = args.long(mac);
    let found = mac
        .font_families()
        .into_iter()
        .find(|(_, n)| n.eq_ignore_ascii_case(&name))
        .map_or(0, |(id, _)| id);
    mac.set_word(out, found as u16);
    Ok(Answer::Nothing)
}

/// `GetFontName(fontNum, VAR theName)` (`$A8FF`): the family's name; empty
/// where there is none.
pub fn get_font_name(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    let out = args.long(mac);
    let name = mac
        .font_families()
        .into_iter()
        .find(|(n, _)| *n == id)
        .map(|(_, name)| name)
        .unwrap_or_default();
    mac.set_byte(out, name.len() as u8);
    mac.set_bytes(out + 1, &name);
    Ok(Answer::Nothing)
}

/// `RealFont(fontNum, size): BOOLEAN` (`$A902`): whether the family has
/// that size itself, unscaled [documented: Inside Macintosh I-223]; font 1
/// is the application font, Geneva, as `choose` maps it; a size of 0 is
/// taken for 12 [measured: the `realfont` probe, true for 0 just where a
/// family has 12].
pub fn real_font(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let family = args.signed(mac);
    let size = args.signed(mac);
    let size = if size == 0 { 12 } else { size };
    let family = if family == 1 { 3 } else { family };
    let real = mac
        .system
        .as_ref()
        .is_some_and(|s| crate::quickdraw::font::sizes(&[&mac.app, s], family).contains(&size));
    Ok(Answer::Boolean(real))
}

/// Where `FMSwapFont` leaves its answer: `FOutError` ($998), the FMOutput
/// record.
const FM_OUTPUT: u32 = 0x998;

/// `FMSwapFont(inRec): FMOutPtr` (`$A901`): the font for a family, size
/// and face, as QuickDraw asks for it [measured: `swapfont`]. The size is
/// the FMInput's times its numer over denom (v); the strike chosen as text
/// is drawn in (`choose`: family 1 or one not there, Geneva; size 0, 12).
/// The answer, at `FOutError`: no error; the strike's handle; for each
/// style bit of the face the low-memory style table's additions to
/// `boldPixels` .. `shadowPixels` and to `extra`, and underlining's three
/// where underlined; the strike's own ascent, descent, widMax and leading,
/// unscaled; the face; and numer over denom, in 256ths, the size asked
/// over the strike's, rounded (Geneva 13 from 14: 238/256). What a family's
/// `FOND` gives a style, and scaling turned off (`SetFScaleDisable`), are
/// not yet measured here.
pub fn fm_swap_font(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let input = args.long(mac);
    let family = mac.word(input) as i16;
    let size = mac.word(input + 2) as i16;
    let face = mac.byte(input + 4);
    let (numer, denom) = (mac.word(input + 8) as i16, mac.word(input + 12) as i16);
    let asked = if numer > 0 && denom > 0 && size > 0 {
        (i32::from(size) * i32::from(numer) / i32::from(denom)) as i16
    } else {
        size
    };
    let system = mac.system.as_ref().ok_or_else(|| {
        Stop::Unsupported("FMSwapFont needs the System file's fonts: none was given".into())
    })?;
    let forks = [&mac.app, system];
    let choice = choose(&forks, family, asked)
        .ok_or_else(|| Stop::Unsupported(format!("FMSwapFont: no font for {family} at {asked}")))?;
    let data = crate::quickdraw::font::font_resource(&forks, choice.id)
        .map(<[u8]>::to_vec)
        .unwrap_or_default();
    let font = Font::parse(&data)
        .ok_or_else(|| Stop::Unsupported(format!("FONT {} unreadable", choice.id)))?;
    let handle = mac.font_manager_reads(choice.id);
    // The style bits' additions, as the ROM adds them.
    let mut fields = [0u8; 7];
    let table = mac.bytes(0x9B6, 24);
    for bit in 0..7 {
        if face & (1 << bit) != 0 {
            let (field, add, extra) = (table[3 * bit], table[3 * bit + 1], table[3 * bit + 2]);
            if let Some(f) = fields.get_mut(usize::from(field)) {
                *f = f.wrapping_add(add);
            }
            fields[6] = fields[6].wrapping_add(extra);
        }
    }
    if face & 4 != 0 {
        fields[2..5].copy_from_slice(&table[21..24]);
    }
    let made = i32::from(choice.made);
    let ratio = if choice.made == choice.asked {
        256
    } else {
        ((i32::from(choice.asked) << 9) + made) / (2 * made)
    } as u16;
    mac.set_word(FM_OUTPUT, 0);
    mac.set_long(FM_OUTPUT + 2, handle);
    mac.set_bytes(FM_OUTPUT + 6, &fields);
    mac.set_bytes(
        FM_OUTPUT + 13,
        &[
            font.ascent as u8,
            font.descent as u8,
            font.wid_max as u8,
            font.leading as u8,
            face,
        ],
    );
    for (at, v) in [(18, ratio), (20, ratio), (22, 256), (24, 256)] {
        mac.set_word(FM_OUTPUT + at, v);
    }
    Ok(Answer::Long(FM_OUTPUT))
}
