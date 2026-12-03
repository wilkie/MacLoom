//! Bitmap fonts: the `FONT` resource read, and the Font Manager's choice of
//! which one draws a family at a size.
//!
//! A `FONT` resource's ID is its family's number times 128 plus its size; a
//! size of 0 holds the family's name and no font. The resource is a
//! `FontRec` (Inside Macintosh I, "The Font Manager") [documented]: its
//! metrics, then the strike -- every glyph's image side by side in one
//! bitmap -- then the location table (each glyph's first column in the
//! strike) and the offset/width table (each glyph's offset from the pen,
//! less `kernMax`, in its high byte, and the pen's advance in its low; -1
//! for a glyph the font lacks, which draws as the font's missing glyph, the
//! one after `lastChar`).

use macloom_rsrc::{Fork, OsType};

/// A `FONT` resource, read.
#[derive(Clone, Debug)]
pub struct Font {
    pub first: u16,
    pub last: u16,
    pub wid_max: i16,
    pub kern_max: i16,
    pub height: u16,
    pub ascent: i16,
    pub descent: i16,
    pub leading: i16,
    row_words: u16,
    strike: Vec<u8>,
    locations: Vec<u16>,
    widths: Vec<u16>,
}

/// One glyph: where its image is in the strike, how far it sits from the
/// pen, and how far it moves the pen.
#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    pub column: u16,
    pub image_width: u16,
    pub offset: i16,
    pub advance: i16,
}

impl Font {
    pub fn parse(data: &[u8]) -> Option<Self> {
        let word = |i: usize| data.get(i..i + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
        let (first, last) = (word(2)?, word(4)?);
        let height = word(14)?;
        let row_words = word(24)?;
        let strike_len = usize::from(row_words) * 2 * usize::from(height);
        let strike = data.get(26..26 + strike_len)?.to_vec();
        let count = usize::from(last.checked_sub(first)?) + 3;
        let locations = (0..count)
            .map(|i| word(26 + strike_len + 2 * i))
            .collect::<Option<Vec<_>>>()?;
        let ow_at = 16 + 2 * usize::from(word(16)?);
        // Geneva 9 in System 6.0.8 stops two bytes short, its table's last
        // entry -- the end's -1 -- not there: read as the -1 it stands for.
        let widths = (0..count)
            .map(|i| word(ow_at + 2 * i).unwrap_or(0xFFFF))
            .collect();
        Some(Self {
            first,
            last,
            wid_max: word(6)? as i16,
            kern_max: word(8)? as i16,
            height,
            ascent: word(18)? as i16,
            descent: word(20)? as i16,
            leading: word(22)? as i16,
            row_words,
            strike,
            locations,
            widths,
        })
    }

    /// A character's glyph, or the missing glyph's where the font has none.
    pub fn glyph(&self, c: u8) -> Glyph {
        let c = u16::from(c);
        let missing = usize::from(self.last - self.first) + 1;
        let mut index = if c >= self.first && c <= self.last {
            usize::from(c - self.first)
        } else {
            missing
        };
        if self.widths[index] == 0xFFFF {
            index = missing;
        }
        let ow = self.widths[index];
        Glyph {
            column: self.locations[index],
            image_width: self.locations[index + 1].saturating_sub(self.locations[index]),
            offset: (ow >> 8) as i16,
            advance: (ow & 0xFF) as i16,
        }
    }

    /// A pixel of the strike.
    pub fn strike_pixel(&self, column: u16, row: u16) -> bool {
        let at = usize::from(row) * usize::from(self.row_words) * 2 + usize::from(column / 8);
        self.strike
            .get(at)
            .is_some_and(|b| b & (0x80 >> (column & 7)) != 0)
    }
}

/// The font that draws a family at a size, and how it is scaled: the
/// resource ID, the size it was made at, and the size asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: i16,
    pub family: i16,
    pub made: i16,
    pub asked: i16,
}

impl Choice {
    /// The ratio from the size made to the size asked, in 16.16, rounded to
    /// the nearest, as `FixRatio` rounds it: 10/12 falls a hair under 2.5's
    /// half, 14/12 a hair over 3.5's.
    fn ratio(self) -> i64 {
        let (asked, made) = (i64::from(self.asked), i64::from(self.made));
        ((asked << 17) + made) / (2 * made)
    }

    /// A metric scaled to the size asked: by the ratio, a half rounded up --
    /// so Chicago 10's descent, 3 x 10/12, is 2, Chicago 14's, 3 x 14/12, 4,
    /// and Chicago 18's, 3 x 18/12, 5 [measured: `fonts` `info`].
    pub fn scale(self, v: i16) -> i16 {
        if self.made == self.asked {
            return v;
        }
        ((i64::from(v) * self.ratio() + 0x8000) >> 16) as i16
    }

    /// A character's width scaled to the size asked: by the ratio, the
    /// fraction dropped -- Chicago 9's `!`, 6 x 3/4, is 4 [measured: `fonts`
    /// `widths`, every width of every scaled size but four]. The four are
    /// Geneva 16's 18-wide glyphs, made from 18: 16 on the Mac, where the
    /// ratio 16/18, a hair short, makes 15 -- and no ratio that rounds
    /// otherwise fits the rest [refused: `w x asked / made` in whole numbers,
    /// wrong in 10 sizes; a truncated ratio, 18] (a known gap,
    /// `fonts:widths`).
    pub fn scale_width(self, v: i16) -> i16 {
        if self.made == self.asked {
            return v;
        }
        ((i64::from(v) * self.ratio()) >> 16) as i16
    }
}

/// A strike of the forks by ID: an `NFNT`, the forks searched in order
/// (the program's, then the System's, as `GetResource` searches the
/// chain), else a `FONT` the same way -- an `NFNT` and a `FONT` of one ID,
/// the `NFNT` [measured: `nfnt`; a terminal program's font, all `NFNT`s]. One with no
/// strike (a family's name, 0 bytes) is none.
pub(crate) fn font_resource<'a>(forks: &[&'a Fork], id: i16) -> Option<&'a [u8]> {
    [OsType::new(b"NFNT"), OsType::new(b"FONT")]
        .into_iter()
        .find_map(|kind| {
            forks
                .iter()
                .find_map(|f| f.get(kind, id))
                .map(|r| r.data.as_slice())
                .filter(|d| !d.is_empty())
        })
}

/// The sizes a family has, each with its `FONT`'s ID, smallest first: those
/// its `FOND`'s font association table names (the plain ones, the table
/// at offset 52: its count less one, then size, style and ID each), then
/// any other the old numbering gives, family * 128 + size [documented:
/// Inside Macintosh IV-36; 3Wiz's MUFLO, family 253, has its 24 in `FONT`
/// 3224]. Only a strike there is counts.
pub(crate) fn strikes(forks: &[&Fork], family: i16) -> Vec<(i16, i16)> {
    let mut out: Vec<(i16, i16)> = Vec::new();
    if let Some(fond) = forks
        .iter()
        .find_map(|f| f.get(OsType::new(b"FOND"), family))
    {
        let word = |i: usize| {
            fond.data
                .get(i..i + 2)
                .map(|b| i16::from_be_bytes([b[0], b[1]]))
        };
        let count = word(52).map_or(0, |n| i32::from(n) + 1);
        for k in 0..count.max(0) as usize {
            let at = 54 + 6 * k;
            if let (Some(size), Some(0), Some(id)) = (word(at), word(at + 2), word(at + 4))
                && size > 0
                && font_resource(forks, id).is_some()
                && !out.iter().any(|&(s, _)| s == size)
            {
                out.push((size, id));
            }
        }
    }
    for fork in forks {
        for r in &fork.resources {
            let size = r.id % 128;
            if r.kind == OsType::new(b"FONT")
                && r.id / 128 == family
                && size != 0
                && !r.data.is_empty()
                && !out.iter().any(|&(s, _)| s == size)
            {
                out.push((size, r.id));
            }
        }
    }
    out.sort_unstable();
    out
}

/// The sizes a family has (`strikes`).
pub(crate) fn sizes(forks: &[&Fork], family: i16) -> Vec<i16> {
    strikes(forks, family).into_iter().map(|(s, _)| s).collect()
}

/// The Font Manager's choice for a family at a size [measured: `fonts`
/// `info`, 81 families and sizes]:
///
/// - font 0 is the system font, Chicago; font 1 the application font,
///   Geneva; a family the System lacks (New York, 2, in 6.0.8) is drawn in
///   the application font; a size of 0 is 12;
/// - the size itself, where the family has it;
/// - else half the size, doubled, where the family has that (Times 20 from
///   10, though 12 is nearer; Monaco 18 from 9);
/// - else the nearest size, a tie to the larger (Monaco 10 from 9, Monaco 11
///   from 12, Times 11 from 12, Geneva 16 from 18).
pub fn choose(forks: &[&Fork], family: i16, size: i16) -> Option<Choice> {
    let size = if size <= 0 { 12 } else { size };
    let mut family = match family {
        1 => 3,
        f => f,
    };
    let mut found = strikes(forks, family);
    if found.is_empty() {
        family = 3;
        found = strikes(forks, family);
    }
    let have: Vec<i16> = found.iter().map(|&(s, _)| s).collect();
    let made = if have.contains(&size) {
        size
    } else if size % 2 == 0 && have.contains(&(size / 2)) {
        size / 2
    } else {
        *have.iter().min_by_key(|&&s| ((s - size).abs(), -s))?
    };
    let id = found.iter().find(|&&(s, _)| s == made)?.1;
    Some(Choice {
        id,
        family,
        made,
        asked: size,
    })
}

/// A family's fractional widths in a style, from its `FOND`'s width
/// table: each character's advance in ems, 4.12 fixed -- the table at the
/// long at offset 16, its count less one, then for each style it has a
/// style word and a width for each of `ffFirstChar` (offset 4) to
/// `ffLastChar` (6) and two more, the missing character's among them; a
/// character outside the range takes the missing one's [documented: Inside
/// Macintosh IV-37]. Times has plain, bold, italic and both. None where
/// the family has no `FOND`, no table, or none for the style.
pub fn fond_widths(forks: &[&Fork], family: i16, style: u16) -> Option<[u16; 256]> {
    let fond = forks
        .iter()
        .find_map(|f| f.get(OsType::new(b"FOND"), family))?;
    let d = &fond.data;
    let word = |i: usize| d.get(i..i + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let long = |i: usize| {
        d.get(i..i + 4)
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    };
    let at = long(16)? as usize;
    if at == 0 {
        return None;
    }
    let (first, last) = (word(4)? as i16, word(6)? as i16);
    if first < 0 || last < first || last > 255 {
        return None;
    }
    let count = usize::from(word(at)?) + 1;
    let each = (last - first) as usize + 3;
    let table = (0..count)
        .map(|k| at + 2 + k * (2 + 2 * each))
        .find(|&t| word(t) == Some(style))?;
    let missing = word(table + 2 + 2 * (each - 2))?;
    let mut out = [missing; 256];
    for c in first..=last {
        out[c as usize] = word(table + 2 + 2 * (c - first) as usize)?;
    }
    Some(out)
}

/// A family's style properties, from its `FOND` (offset 28, 4.12 ems):
/// what bold, italic, underline, outline, shadow, condense and extend each
/// add to an advance. None without a `FOND`.
pub fn fond_properties(forks: &[&Fork], family: i16) -> Option<[i16; 7]> {
    let fond = forks
        .iter()
        .find_map(|f| f.get(OsType::new(b"FOND"), family))?;
    let mut out = [0; 7];
    for (k, v) in out.iter_mut().enumerate() {
        let at = 28 + 2 * (k + 1);
        *v = i16::from_be_bytes(fond.data.get(at..at + 2)?.try_into().ok()?);
    }
    Some(out)
}

/// What each style adds to a character's advance, for a family at a size:
/// bold, italic, underline, outline, shadow, condense, extend, in order.
///
/// The Font Manager's own, where the family's `FOND` asks for them (its
/// flags' bit 13, as Chicago's, Geneva's and Monaco's in 6.0.8 do) or there
/// is no `FOND`: bold 1, outline 1, shadow 2, condense -1, extend 1
/// [measured: `styles` `widths`, Chicago, Geneva and Monaco]. Otherwise the
/// `FOND`'s `ffProperty` table (offset 28, nine words in 4.12: plain, bold,
/// italic, underline, outline, shadow, condense, extend), each times the
/// size, rounded: Times 12's shadow, 1/12, is 1 [measured: `styles`
/// `widths`, Times 12].
pub fn style_extras(forks: &[&Fork], family: i16, size: i16) -> [i16; 7] {
    const DEFAULT: [i16; 7] = [1, 0, 0, 1, 2, -1, 1];
    let Some(fond) = forks
        .iter()
        .find_map(|f| f.get(OsType::new(b"FOND"), family))
    else {
        return DEFAULT;
    };
    let word = |i: usize| {
        fond.data
            .get(i..i + 2)
            .map_or(0, |b| i16::from_be_bytes([b[0], b[1]]))
    };
    if word(0) as u16 & 0x2000 != 0 {
        return DEFAULT;
    }
    let mut extras = [0; 7];
    for (k, extra) in extras.iter_mut().enumerate() {
        let property = i32::from(word(28 + 2 * (k + 1)));
        *extra = ((property * i32::from(size) * 2 + 4096).div_euclid(8192)) as i16;
    }
    extras
}
