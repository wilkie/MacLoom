//! QuickDraw pictures played back: `DrawPicture`, a version-1 `PICT`'s
//! opcodes interpreted [documented: Inside Macintosh I-158, "Picture
//! Format"; V-92, the opcodes' data].
//!
//! Each drawing opcode is the QuickDraw call it recorded, made again: its
//! parameters pushed on the guest's stack, the trap called through the
//! dispatch -- so a picture draws exactly as its calls would. Coordinates
//! are mapped from the picture's frame to the rectangle asked, as
//! `MapRect` maps them. The port's pen and text state are kept and put
//! back after; playback begins with the pen normal and the text the port's
//! defaults.
//!
//! Version 2 (`$0011 $02FF` at its start), as System 6 draws it on a Plus:
//! its opcodes words, each's data padded to a word; its header passed
//! over; colour opcodes passed over; a pixmap's pixels made black or white
//! by their colour table, the dark ones black [inferred: a 1-bit pixmap
//! white and black, Big Race USA's footer].
//!
//! Bits are unpacked in MacLoom's own room in the System heap, not the
//! program's: a program that has taken the whole heap still has its
//! pictures drawn [observed: Blockade's splash] (`copy_picture_bits`).
//!
//! `BitsRgn` and `PackBitsRgn` (`$91`, `$99`) copy through their mask
//! region, mapped as the destination is (Mystery Box); `DirectBitsRgn`
//! (`$9B`) is passed over as `$9A` is (Spherules).
//!
//! The picture's clip region, mapped, is drawn within, inside the port's
//! own; until its opcode comes, nothing is drawn [measured: `fontname`].
//! `fontName` (`$2C`) is passed over: the Plus draws a picture's font IDs
//! as they are, whatever name it gives them [measured: `fontname`
//! `remapped`, Monaco's ID named Geneva and drawn in Monaco].
//!
//! Not yet: text ratios, pixmaps of more than one plane.

use crate::dispatch::{Answer, Args};
use crate::mac::{Mac, Stop};
use crate::quickdraw::rect::Rect;
use crate::quickdraw::region::Region;

/// A port's `clipRgn`.
const CLIP_RGN: u32 = 28;

/// A port's `portBits`.
const PORT_BITS: u32 = 2;

fn word(b: &[u8], at: usize) -> Result<u16, Stop> {
    b.get(at..at + 2)
        .map(|x| u16::from_be_bytes([x[0], x[1]]))
        .ok_or_else(|| Stop::Unsupported("DrawPicture: its data ends inside an opcode".into()))
}

/// A long, 0 past the end.
fn long_at(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4)
        .map_or(0, |x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]))
}

fn rect_at(b: &[u8], at: usize) -> Result<Rect, Stop> {
    Ok(Rect {
        top: word(b, at)? as i16,
        left: word(b, at + 2)? as i16,
        bottom: word(b, at + 4)? as i16,
        right: word(b, at + 6)? as i16,
    })
}

fn bytes_at(b: &[u8], at: usize, n: usize) -> Result<&[u8], Stop> {
    b.get(at..at + n)
        .ok_or_else(|| Stop::Unsupported("DrawPicture: its data ends inside an opcode".into()))
}

/// One row of `PackBits` data unpacked: `n` bytes.
fn unpack_row(data: &[u8], n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    while out.len() < n && i < data.len() {
        let c = data[i] as i8;
        i += 1;
        if c >= 0 {
            let k = c as usize + 1;
            out.extend_from_slice(&data[i..(i + k).min(data.len())]);
            i += k;
        } else if c != -128 {
            let k = (-i32::from(c)) as usize + 1;
            out.extend(std::iter::repeat_n(data.get(i).copied().unwrap_or(0), k));
            i += 1;
        }
    }
    out.truncate(n);
    out.resize(n, 0);
    out
}

/// A parameter of a call made again.
#[derive(Clone, Copy, Debug)]
pub(crate) enum P {
    W(u16),
    L(u32),
}

/// The mapping from the picture's frame to the destination.
#[derive(Clone, Copy, Debug)]
struct Map {
    frame: Rect,
    dst: Rect,
    /// The picture's own origin, moved by `origin` opcodes.
    dh: i16,
    dv: i16,
}

impl Map {
    fn axis(x: i16, from: (i16, i16), to: (i16, i16)) -> i16 {
        let fw = i32::from(from.1) - i32::from(from.0);
        if fw == 0 {
            return to.0;
        }
        let tw = i32::from(to.1) - i32::from(to.0);
        (i32::from(to.0) + (i32::from(x) - i32::from(from.0)) * tw / fw) as i16
    }

    fn h(&self, x: i16) -> i16 {
        Self::axis(
            x.wrapping_sub(self.dh),
            (self.frame.left, self.frame.right),
            (self.dst.left, self.dst.right),
        )
    }

    fn v(&self, y: i16) -> i16 {
        Self::axis(
            y.wrapping_sub(self.dv),
            (self.frame.top, self.frame.bottom),
            (self.dst.top, self.dst.bottom),
        )
    }

    fn rect(&self, r: Rect) -> Rect {
        Rect {
            top: self.v(r.top),
            left: self.h(r.left),
            bottom: self.v(r.bottom),
            right: self.h(r.right),
        }
    }

    /// A size (an oval's, a pen's) scaled, not moved.
    fn size(&self, w: i16, h: i16) -> (i16, i16) {
        let sw = |x: i16, f: i16, t: i16| {
            if f == 0 {
                x
            } else {
                (i32::from(x) * i32::from(t) / i32::from(f)) as i16
            }
        };
        (
            sw(
                w,
                self.frame.right - self.frame.left,
                self.dst.right - self.dst.left,
            ),
            sw(
                h,
                self.frame.bottom - self.frame.top,
                self.dst.bottom - self.dst.top,
            ),
        )
    }
}

/// What a picture's playback keeps between opcodes.
#[derive(Debug)]
struct Play {
    map: Map,
    last_rect: Rect,
    oval: (i16, i16),
    fill_pat: [u8; 8],
    pen: (i16, i16),
    text: (i16, i16),
    last_poly: Vec<u8>,
    last_rgn: Vec<u8>,
    /// The port's own clip region, as playback began.
    port_clip: Region,
}

impl Mac {
    /// A trap called with its parameters pushed, first declared first.
    pub(crate) fn call_with(&mut self, word: u16, params: &[P]) -> Result<(), Stop> {
        let sp = self.cpu.registers.sp();
        for p in params {
            match *p {
                P::W(w) => {
                    let s = self.cpu.registers.sp().wrapping_sub(2);
                    self.cpu.registers.set_sp(s);
                    self.set_word(s, w);
                }
                P::L(l) => self.push_long(l),
            }
        }
        crate::dispatch::call(self, word)?;
        self.cpu.registers.set_sp(sp);
        Ok(())
    }

    /// Bytes put in a block of the heap for a call; let go by `free`.
    pub(crate) fn scratch(&mut self, bytes: &[u8]) -> Result<u32, Stop> {
        let at = self
            .scratch_allocate(bytes.len().max(1) as u32)
            .ok_or_else(|| Stop::Unsupported("DrawPicture: no room".into()))?;
        self.set_bytes(at, bytes);
        Ok(at)
    }

    /// Bytes put in a handle for a call.
    fn scratch_handle(&mut self, bytes: &[u8]) -> Result<u32, Stop> {
        let h = self
            .system_new_handle(bytes.len() as u32)
            .ok_or_else(|| Stop::Unsupported("DrawPicture: no room".into()))?;
        let p = self.deref(h);
        self.set_bytes(p, bytes);
        Ok(h)
    }

    pub(crate) fn free(&mut self, block: u32) {
        self.dispose_block(block);
    }

    fn rect_bytes(r: Rect) -> Vec<u8> {
        [r.top, r.left, r.bottom, r.right]
            .iter()
            .flat_map(|v| v.to_be_bytes())
            .collect()
    }

    /// A shape opcode: the verb (0 frame ... 4 fill) on the shape, by the
    /// shape's five traps starting at `first`.
    fn shape_call(
        &mut self,
        first: u16,
        verb: u8,
        lead: &[P],
        tail: &[P],
        fill: [u8; 8],
    ) -> Result<(), Stop> {
        let mut params = lead.to_vec();
        params.extend_from_slice(tail);
        let pat = if verb == 4 {
            let at = self.scratch(&fill)?;
            params.push(P::L(at));
            Some(at)
        } else {
            None
        };
        self.call_with(first + u16::from(verb), &params)?;
        if let Some(at) = pat {
            self.free(at);
        }
        Ok(())
    }

    /// `DrawPicture`'s work.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn draw_picture(&mut self, pic: &[u8], dst: Rect) -> Result<(), Stop> {
        let frame = rect_at(pic, 2)?;
        let port = self.the_port();
        let saved = self.bytes(port + 32, 56);
        // The port as a picture starts from, whatever the program left in
        // it: bkPat white, fillPat black, the pen at (0, 0), 1 by 1,
        // patCopy, black; txFont, txFace and txSize nought, txMode srcOr,
        // no spExtra; black on white (the System's `DrawPicture`,
        // $AFA4-$AFD6) [observed: Absynth's manual, its text drawn in
        // srcOr from a picture played in a port left in srcCopy].
        let mut start = vec![0u8; 56];
        start[8..16].fill(0xFF); // fillPat
        start[20..24].copy_from_slice(&[0, 1, 0, 1]); // pnSize
        start[24..26].copy_from_slice(&8u16.to_be_bytes()); // pnMode
        start[26..34].fill(0xFF); // pnPat
        start[34..36].copy_from_slice(&saved[34..36]); // pnVis kept
        start[40..42].copy_from_slice(&1u16.to_be_bytes()); // txMode
        start[48..52].copy_from_slice(&33u32.to_be_bytes()); // fgColor
        start[52..56].copy_from_slice(&30u32.to_be_bytes()); // bkColor
        self.set_bytes(port + 32, &start);
        let mut play = Play {
            map: Map {
                frame,
                dst,
                dh: 0,
                dv: 0,
            },
            last_rect: Rect::EMPTY,
            oval: (0, 0),
            fill_pat: [0xFF; 8],
            pen: (0, 0),
            text: (0, 0),
            last_poly: Vec::new(),
            last_rgn: Vec::new(),
            port_clip: self.region(self.long(port + CLIP_RGN)),
        };
        // Until its clip region opcode, a picture draws nothing [measured:
        // `fontname` `v1`].
        let clip_at = self.long(port + CLIP_RGN);
        self.write_region(clip_at, &Region::empty());
        let mut at = 10;
        let two = pic.get(10..14) == Some(&[0x00, 0x11, 0x02, 0xFF]);
        if two {
            at = 14;
        }
        let result = loop {
            // A picture whose data ends before its end opcode -- an empty
            // one, ten bytes of nought (Aspirin's) -- has drawn all it has.
            let Some(op) = pic.get(at).copied() else {
                break Ok(());
            };
            at += 1;
            if two {
                // A word: the version-1 opcodes in its low byte, the rest
                // passed over by their lengths.
                let Some(&low) = pic.get(at) else {
                    break Ok(());
                };
                at += 1;
                let word = u16::from(op) << 8 | u16::from(low);
                let skip = match word {
                    0x00FF => break Ok(()),
                    0x0C00 => Some(24),
                    0x8000..=0x80FF => Some(0),
                    0x0100..=0x7FFF => Some(2 * usize::from(word >> 8)),
                    0x8100..=0xFFFF => Some(4 + long_at(pic, at) as usize),
                    _ => None,
                };
                if let Some(n) = skip {
                    at += n;
                } else {
                    match self.opcode(pic, &mut at, low, &mut play) {
                        Ok(true) => {}
                        Ok(false) => break Ok(()),
                        Err(e) => break Err(e),
                    }
                }
                at += at & 1;
                continue;
            }
            match self.opcode(pic, &mut at, op, &mut play) {
                Ok(true) => {}
                Ok(false) => break Ok(()),
                Err(e) => break Err(e),
            }
        };
        let port = self.the_port();
        self.set_bytes(port + 32, &saved);
        self.write_region(clip_at, &play.port_clip);
        result
    }

    /// One opcode played, `at` moved past its data; false at the end.
    #[allow(clippy::too_many_lines)]
    fn opcode(
        &mut self,
        pic: &[u8],
        at: &mut usize,
        op: u8,
        play: &mut Play,
    ) -> Result<bool, Stop> {
        let at0 = *at;
        let pattern = |from: usize| -> Result<[u8; 8], Stop> {
            Ok(bytes_at(pic, from, 8)?.try_into().expect("eight"))
        };
        match op {
            0x00 => {}
            0xFF => return Ok(false),
            0x11 => *at += 1,
            0xA0 => *at += 2,
            0xA1 => *at += 4 + usize::from(word(pic, at0 + 2)?),
            // fontName, lineJustify, glyphState and the reserved $2F: a
            // length word and data, passed over -- in a version 1 picture
            // too, as later QuickDraws write them there (ZTerm's)
            // [documented: Inside Macintosh V-94; measured: `fontname`
            // `v1named`, $2C and $2E].
            0x2C..=0x2F => *at += 2 + usize::from(word(pic, at0)?),
            // The clip region: mapped as the destination is, within the
            // port's own clip [measured: `fontname` `v1clip`, the picture's
            // frame].
            0x01 => {
                let size = usize::from(word(pic, at0)?);
                let map = &play.map;
                let rgn = Region::from_bytes(bytes_at(pic, at0, size)?)
                    .map(|x| map.h(x), |y| map.v(y))
                    .sect(&play.port_clip);
                let clip_at = self.long(self.the_port() + CLIP_RGN);
                self.write_region(clip_at, &rgn);
                *at += size;
            }
            0x02 | 0x09 => {
                let p = self.scratch(&pattern(at0)?)?;
                self.call_with(if op == 0x02 { 0xA87C } else { 0xA89D }, &[P::L(p)])?;
                self.free(p);
                *at += 8;
            }
            0x0A => {
                play.fill_pat = pattern(at0)?;
                *at += 8;
            }
            0x03 => {
                self.call_with(0xA887, &[P::W(word(pic, at0)?)])?;
                *at += 2;
            }
            0x04 => {
                self.call_with(0xA888, &[P::W(u16::from(pic[at0]))])?;
                *at += 1;
            }
            0x05 => {
                self.call_with(0xA889, &[P::W(word(pic, at0)?)])?;
                *at += 2;
            }
            0x06 => {
                let l = (u32::from(word(pic, at0)?) << 16) | u32::from(word(pic, at0 + 2)?);
                self.call_with(0xA88E, &[P::L(l)])?;
                *at += 4;
            }
            0x07 => {
                let (h, v) = play
                    .map
                    .size(word(pic, at0 + 2)? as i16, word(pic, at0)? as i16);
                self.call_with(0xA89B, &[P::W(h as u16), P::W(v as u16)])?;
                *at += 4;
            }
            0x08 => {
                self.call_with(0xA89C, &[P::W(word(pic, at0)?)])?;
                *at += 2;
            }
            0x0B => {
                play.oval = (word(pic, at0 + 2)? as i16, word(pic, at0)? as i16);
                *at += 4;
            }
            0x0C => {
                play.map.dh = play.map.dh.wrapping_add(word(pic, at0)? as i16);
                play.map.dv = play.map.dv.wrapping_add(word(pic, at0 + 2)? as i16);
                *at += 4;
            }
            0x0D => {
                self.call_with(0xA88A, &[P::W(word(pic, at0)?)])?;
                *at += 2;
            }
            0x0E | 0x0F => {
                let l = (u32::from(word(pic, at0)?) << 16) | u32::from(word(pic, at0 + 2)?);
                self.call_with(if op == 0x0E { 0xA862 } else { 0xA863 }, &[P::L(l)])?;
                *at += 4;
            }
            // RGBFgCol and RGBBkCol: the colour as the old QuickDraw's
            // nearest, by `ForeColor` and `BackColor` -- each component's
            // top bit picking among the eight (white, red, ...); on a Plus
            // all but white draw black. HiliteMode, HiliteColor, DefHilite
            // and OpColor change nothing it draws [measured: `pictcolor`,
            // red and white and black; inferred: the others' nearest].
            0x1A | 0x1B => {
                let bit =
                    |i: usize| -> Result<u8, Stop> { Ok(u8::from(word(pic, at0 + i)? >= 0x8000)) };
                let classic = match (bit(0)?, bit(2)?, bit(4)?) {
                    (0, 0, 0) => 33,
                    (1, 1, 1) => 30,
                    (1, 0, 0) => 205,
                    (0, 1, 0) => 341,
                    (0, 0, 1) => 409,
                    (0, 1, 1) => 273,
                    (1, 0, 1) => 137,
                    _ => 69,
                };
                self.call_with(if op == 0x1A { 0xA862 } else { 0xA863 }, &[P::L(classic)])?;
                *at += 6;
            }
            0x1C | 0x1E | 0x17..=0x19 => {}
            0x15 | 0x16 => *at += 2,
            0x1D | 0x1F => *at += 6,
            0x10 => *at += 8,
            // Lines: from at0 point, or from the pen; short ones by bytes.
            0x20..=0x23 => {
                let (from, to, len) = match op {
                    0x20 => {
                        let from = (word(pic, at0 + 2)? as i16, word(pic, at0)? as i16);
                        (
                            Some(from),
                            (word(pic, at0 + 6)? as i16, word(pic, at0 + 4)? as i16),
                            8,
                        )
                    }
                    0x21 => (
                        None,
                        (word(pic, at0 + 2)? as i16, word(pic, at0)? as i16),
                        4,
                    ),
                    0x22 => {
                        let from = (word(pic, at0 + 2)? as i16, word(pic, at0)? as i16);
                        let (dh, dv) =
                            (i16::from(pic[at0 + 4] as i8), i16::from(pic[at0 + 5] as i8));
                        (Some(from), (from.0 + dh, from.1 + dv), 6)
                    }
                    _ => {
                        let (dh, dv) = (i16::from(pic[at0] as i8), i16::from(pic[at0 + 1] as i8));
                        (None, (play.pen.0 + dh, play.pen.1 + dv), 2)
                    }
                };
                if let Some((h, v)) = from {
                    self.call_with(
                        0xA893,
                        &[P::W(play.map.h(h) as u16), P::W(play.map.v(v) as u16)],
                    )?;
                }
                self.call_with(
                    0xA891,
                    &[P::W(play.map.h(to.0) as u16), P::W(play.map.v(to.1) as u16)],
                )?;
                play.pen = to;
                *at += len;
            }
            // Text, at at0 point or moved from the last.
            0x28..=0x2B => {
                let (dh, dv, skip) = match op {
                    0x28 => {
                        play.text = (word(pic, at0 + 2)? as i16, word(pic, at0)? as i16);
                        (0, 0, 4)
                    }
                    0x29 => (i16::from(pic[at0]), 0, 1),
                    0x2A => (0, i16::from(pic[at0]), 1),
                    _ => (i16::from(pic[at0]), i16::from(pic[at0 + 1]), 2),
                };
                play.text = (play.text.0 + dh, play.text.1 + dv);
                let n = usize::from(pic[at0 + skip]);
                let text = bytes_at(pic, at0 + skip + 1, n)?.to_vec();
                self.call_with(
                    0xA893,
                    &[
                        P::W(play.map.h(play.text.0) as u16),
                        P::W(play.map.v(play.text.1) as u16),
                    ],
                )?;
                let buf = self.scratch(&text)?;
                self.call_with(0xA885, &[P::L(buf), P::W(0), P::W(n as u16)])?;
                self.free(buf);
                *at += skip + 1 + n;
            }
            // Rectangles, rounded rectangles, ovals, arcs: the shape given
            // or the last one.
            0x30..=0x6C if op & 0x07 <= 4 => {
                let verb = op & 0x07;
                let given = op & 0x08 == 0;
                if given {
                    play.last_rect = rect_at(pic, at0)?;
                    *at += 8;
                }
                let r = play.map.rect(play.last_rect);
                let rb = self.scratch(&Self::rect_bytes(r))?;
                let fill = play.fill_pat;
                match op & 0xF0 {
                    0x30 => self.shape_call(0xA8A1, verb, &[P::L(rb)], &[], fill)?,
                    0x40 => {
                        let (w, h) = play.map.size(play.oval.0, play.oval.1);
                        self.shape_call(
                            0xA8B0,
                            verb,
                            &[P::L(rb)],
                            &[P::W(w as u16), P::W(h as u16)],
                            fill,
                        )?;
                    }
                    0x50 => self.shape_call(0xA8B7, verb, &[P::L(rb)], &[], fill)?,
                    _ => {
                        let (start, angle) = (word(pic, *at)?, word(pic, *at + 2)?);
                        *at += 4;
                        self.shape_call(
                            0xA8BE,
                            verb,
                            &[P::L(rb)],
                            &[P::W(start), P::W(angle)],
                            fill,
                        )?;
                    }
                }
                self.free(rb);
            }
            // Polygons and regions, given or the last, their points mapped.
            0x70..=0x8C if op & 0x07 <= 4 => {
                let verb = op & 0x07;
                let poly = op < 0x80;
                if op & 0x08 == 0 {
                    let size = usize::from(word(pic, at0)?);
                    let data = bytes_at(pic, at0, size)?.to_vec();
                    if poly {
                        play.last_poly = data;
                    } else {
                        play.last_rgn = data;
                    }
                    *at += size;
                }
                let h = if poly {
                    let mut d = play.last_poly.clone();
                    // The box and each point after it, moved.
                    let mut i = 2;
                    while i + 3 < d.len() {
                        let (v, hh) = (
                            i16::from_be_bytes([d[i], d[i + 1]]),
                            i16::from_be_bytes([d[i + 2], d[i + 3]]),
                        );
                        d[i..i + 2].copy_from_slice(&play.map.v(v).to_be_bytes());
                        d[i + 2..i + 4].copy_from_slice(&play.map.h(hh).to_be_bytes());
                        i += 4;
                    }
                    self.scratch_handle(&d)?
                } else {
                    let h = self.scratch_handle(&play.last_rgn)?;
                    let m = play.map;
                    let mapped = self.region(h).map(|x| m.h(x), |y| m.v(y));
                    self.write_region(h, &mapped);
                    h
                };
                let first = if poly { 0xA8C6 } else { 0xA8D2 };
                self.shape_call(first, verb, &[P::L(h)], &[], play.fill_pat)?;
                let block = self.deref(h);
                self.free(block);
            }
            0x90 | 0x98 => *at = self.picture_bits(pic, at0, op == 0x98, false, play.map)?,
            0x91 | 0x99 => *at = self.picture_bits(pic, at0, op == 0x99, true, play.map)?,
            0x9A => *at = Self::skip_direct_bits(pic, at0, false)?,
            0x9B => *at = Self::skip_direct_bits(pic, at0, true)?,
            _ => {
                return Err(Stop::Unsupported(format!("DrawPicture: opcode ${op:02X}")));
            }
        }
        Ok(true)
    }

    /// A bitmap opcode's data, at `at`: copied into the current port by
    /// `CopyBits`, mapped into the destination; where its data ends.
    fn picture_bits(
        &mut self,
        pic: &[u8],
        mut at: usize,
        packed: bool,
        with_rgn: bool,
        map: Map,
    ) -> Result<usize, Stop> {
        let raw_row = word(pic, at)?;
        let row_bytes = usize::from(raw_row & 0x3FFF);
        let bounds = rect_at(pic, at + 2)?;
        // A pixmap: its fields after the bounds, then its colour table --
        // each entry's colour made black where it is dark.
        let mut pixel_size = 1;
        let mut dark: Vec<bool> = vec![false, true];
        if raw_row & 0x8000 != 0 {
            pixel_size = usize::from(word(pic, at + 28)?).clamp(1, 8);
            at += 46;
            let size = usize::from(word(pic, at + 6)?) + 1;
            at += 8;
            dark = (0..size)
                .map(|k| {
                    let c = at + 8 * k;
                    let l = u32::from(word(pic, c + 2).unwrap_or(0))
                        + u32::from(word(pic, c + 4).unwrap_or(0))
                        + u32::from(word(pic, c + 6).unwrap_or(0));
                    l < 3 * 0x8000
                })
                .collect();
            at += 8 * size;
            // The rectangles and mode follow as a bitmap's do.
            at -= 10;
        }
        let src_rect = rect_at(pic, at + 10)?;
        let dst_rect = rect_at(pic, at + 18)?;
        let mode = word(pic, at + 26)?;
        at += 28;
        // `BitsRgn` and `PackBitsRgn`: a mask region after the mode, mapped
        // as the destination is [documented: Inside Macintosh V-96].
        let mut mask = 0;
        if with_rgn {
            let size = usize::from(word(pic, at)?);
            let bytes = bytes_at(pic, at, size)?.to_vec();
            at += size;
            let rgn = Region::from_bytes(&bytes).map(|x| map.h(x), |y| map.v(y));
            mask = self.new_region()?;
            self.write_region(mask, &rgn);
        }
        let rows = (bounds.bottom - bounds.top).max(0) as usize;
        let mut bits = Vec::with_capacity(rows * row_bytes);
        for _ in 0..rows {
            if packed && row_bytes >= 8 {
                let count = if row_bytes > 250 {
                    let c = usize::from(word(pic, at)?);
                    at += 2;
                    c
                } else {
                    let c = usize::from(pic[at]);
                    at += 1;
                    c
                };
                bits.extend(unpack_row(bytes_at(pic, at, count)?, row_bytes));
                at += count;
            } else {
                bits.extend_from_slice(bytes_at(pic, at, row_bytes)?);
                at += row_bytes;
            }
        }
        // A pixmap's pixels made one bit each.
        let (bits, row_bytes) = if raw_row & 0x8000 != 0 {
            let w = (bounds.right - bounds.left).max(0) as usize;
            let out_row = w.div_ceil(16) * 2;
            let mut out = vec![0u8; out_row * rows];
            for y in 0..rows {
                for x in 0..w {
                    let bit = x * pixel_size;
                    let byte = bits.get(y * row_bytes + bit / 8).copied().unwrap_or(0);
                    let shift = 8 - pixel_size - bit % 8;
                    let index = usize::from(byte >> shift) & ((1 << pixel_size) - 1);
                    if dark.get(index).copied().unwrap_or(true) {
                        out[y * out_row + x / 8] |= 0x80 >> (x % 8);
                    }
                }
            }
            (out, out_row)
        } else {
            (bits, row_bytes)
        };
        self.copy_picture_bits(
            &bits,
            row_bytes,
            bounds,
            src_rect,
            map.rect(dst_rect),
            boolean_mode(mode),
            mask,
        );
        if mask != 0 {
            let block = self.deref(mask);
            self.free(block);
        }
        Ok(at)
    }

    /// A `DirectBitsRect` opcode's data (`$9A`), at `at`, passed over: a
    /// Plus's QuickDraw draws nothing of a pixmap of 16- or 32-bit pixels
    /// [measured: 500 Supreme's dialog, its picture's direct pixmap absent
    /// on the Mac]; where its data ends. Its rows are packed as its
    /// `packType` says [documented: Inside Macintosh V-93]: 1 not at all; 2
    /// three bytes a pixel, unpacked; otherwise each row a count of packed
    /// bytes and them.
    fn skip_direct_bits(pic: &[u8], mut at: usize, with_rgn: bool) -> Result<usize, Stop> {
        at += 4;
        let row_bytes = usize::from(word(pic, at)? & 0x3FFF);
        let bounds = rect_at(pic, at + 2)?;
        let pack_type = word(pic, at + 12)?;
        at += 46 + 18;
        // `DirectBitsRgn`: its mask region, after the mode.
        if with_rgn {
            at += usize::from(word(pic, at)?);
        }
        let rows = (bounds.bottom - bounds.top).max(0) as usize;
        let w = (bounds.right - bounds.left).max(0) as usize;
        for _ in 0..rows {
            at += if row_bytes < 8 || pack_type == 1 {
                row_bytes
            } else if pack_type == 2 {
                3 * w
            } else if row_bytes > 250 {
                2 + usize::from(word(pic, at)?)
            } else {
                1 + usize::from(
                    *pic.get(at)
                        .ok_or_else(|| Stop::Unsupported("DrawPicture: short".into()))?,
                )
            };
        }
        Ok(at)
    }

    /// Bits copied into the current port by `CopyBits`.
    #[allow(clippy::too_many_arguments)]
    fn copy_picture_bits(
        &mut self,
        bits: &[u8],
        row_bytes: usize,
        bounds: Rect,
        src_rect: Rect,
        dst: Rect,
        mode: u16,
        mask: u32,
    ) {
        // In MacLoom's own room, not the program's heap: a program that
        // has taken the whole heap still has its pictures drawn. Not on
        // the stack whole either: QuickDraw unpacks a row at a time, and a
        // large picture's bits would reach below the stack into the heap's
        // top, where `MoveHHi` puts blocks [observed: Anubis Utility's
        // code, moved high, overwritten]. Where that room is short, the
        // stack after all.
        let size = bits.len() as u32 + 14;
        let scratch = self.scratch_allocate(size);
        let block = scratch.unwrap_or_else(|| (self.cpu.registers.sp() - 256 - size) & !1);
        let base = block + 14;
        self.set_bytes(base, bits);
        self.set_long(block, base);
        self.set_word(block + 4, row_bytes as u16);
        self.set_rect(block + 6, bounds);
        let port = self.the_port();
        self.copy_bits_at(block, port + PORT_BITS, src_rect, dst, mode, mask);
        if let Some(p) = scratch {
            self.dispose_block(p);
        }
    }
}

/// `DrawPicture(myPicture, dstRect)` (`$A8F6`).
pub fn draw_picture(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let dst = mac.rect(args.long(mac));
    if h == 0 || mac.deref(h) == 0 {
        return Ok(Answer::Nothing);
    }
    let size = mac.handle_size(h).unwrap_or(0) as usize;
    let pic = mac.bytes(mac.deref(h), size);
    mac.draw_picture(&pic, dst)?;
    Ok(Answer::Nothing)
}

/// A picture's colour modes as a Plus draws its bits: each a boolean mode
/// -- where `CopyBits` itself takes the mode's low bits (`copymodes`).
/// `blend` and `ditherCopy` copy; `addPin` and `adMax` clear; `addOver`,
/// `subOver` and `hilite` invert; `subPin`, `transparent` and `adMin` or
/// [measured: `pixpict` `bits`, `pix`]. `ZipIt`'s picture is a pixmap in
/// `transparent`.
fn boolean_mode(mode: u16) -> u16 {
    match mode {
        32 | 64 => 0,
        35 | 36 | 39 => 1,
        34 | 38 | 50 => 2,
        33 | 37 => 3,
        m => m,
    }
}

#[cfg(test)]
mod tests {
    use super::unpack_row;

    #[test]
    fn packbits() {
        // Apple's own example (Technical Note 171).
        let packed = [
            0xFE, 0xAA, 0x02, 0x80, 0x00, 0x2A, 0xFD, 0xAA, 0x03, 0x80, 0x00, 0x2A, 0x22, 0xF7,
            0xAA,
        ];
        let want = [
            0xAA, 0xAA, 0xAA, 0x80, 0x00, 0x2A, 0xAA, 0xAA, 0xAA, 0xAA, 0x80, 0x00, 0x2A, 0x22,
            0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA,
        ];
        assert_eq!(unpack_row(&packed, want.len()), want);
    }
}
