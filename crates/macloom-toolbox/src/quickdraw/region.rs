//! Regions: QuickDraw's sets of pixels, kept as QuickDraw keeps them in
//! guest memory and worked on here as bands.
//!
//! QuickDraw's form, which programs read (`rgnBBox` above all) [measured:
//! `regions`, every record agreeing]: a word of size, the bounding box, and
//! -- unless the region is a rectangle or empty, which are ten bytes alone --
//! scan lines, each a y, then the x coordinates where the region's coverage
//! changes from the line above it, then `$7FFF`; and a last `$7FFF`. An empty
//! region's box is (0,0,0,0), however it came to be empty.
//!
//! Here a region is its bands: from each y where coverage changes, the
//! boundaries of the intervals it covers, `[l, r)` pixels a pair, up to the
//! next band; the last band covers nothing. Every operation leaves the
//! bands canonical -- no band repeating the one before, no empty band first
//! -- so the bytes written are QuickDraw's, and two equal regions are equal
//! bands.

use super::rect::{Point, Rect};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Region {
    bands: Vec<(i16, Vec<i16>)>,
}

/// The end of a scan line, and of the data.
const END: i16 = 0x7FFF;

impl Region {
    pub fn empty() -> Self {
        Self::default()
    }

    /// A rectangle's region: empty where the rectangle is.
    pub fn rect(r: Rect) -> Self {
        if r.is_empty() {
            return Self::empty();
        }
        Self {
            bands: vec![(r.top, vec![r.left, r.right]), (r.bottom, Vec::new())],
        }
    }

    /// A region from rows going down, one pixel high each: each row's top,
    /// and the left and right of its one span. Built as bands directly,
    /// not row by row by union.
    pub fn from_rows(rows: impl IntoIterator<Item = (i16, i16, i16)>) -> Self {
        let mut bands = Vec::new();
        let mut last = None;
        for (y, left, right) in rows {
            if right <= left {
                continue;
            }
            if let Some(end) = last
                && end != y
            {
                bands.push((end, Vec::new()));
            }
            bands.push((y, vec![left, right]));
            last = Some(y + 1);
        }
        if let Some(end) = last {
            bands.push((end, Vec::new()));
        }
        let mut r = Self { bands };
        r.canonical();
        r
    }

    /// A region from rows going down, one pixel high each: each row's top
    /// and the boundaries of its spans, `[l, r)` a pair, in order.
    pub fn from_row_spans(rows: impl IntoIterator<Item = (i16, Vec<i16>)>) -> Self {
        let mut bands = Vec::new();
        let mut last = None;
        for (y, spans) in rows {
            if spans.is_empty() {
                continue;
            }
            if let Some(end) = last
                && end != y
            {
                bands.push((end, Vec::new()));
            }
            bands.push((y, spans));
            last = Some(y + 1);
        }
        if let Some(end) = last {
            bands.push((end, Vec::new()));
        }
        let mut r = Self { bands };
        r.canonical();
        r
    }

    pub fn is_empty(&self) -> bool {
        self.bands.is_empty()
    }

    /// The bounding box; (0,0,0,0) when empty.
    pub fn bbox(&self) -> Rect {
        let (Some(first), Some(last)) = (self.bands.first(), self.bands.last()) else {
            return Rect::EMPTY;
        };
        let left = self
            .bands
            .iter()
            .filter_map(|(_, c)| c.first())
            .min()
            .copied()
            .unwrap_or(0);
        let right = self
            .bands
            .iter()
            .filter_map(|(_, c)| c.last())
            .max()
            .copied()
            .unwrap_or(0);
        Rect {
            top: first.0,
            left,
            bottom: last.0,
            right,
        }
    }

    /// Whether the region is its bounding box: stored as ten bytes.
    pub fn is_rect(&self) -> bool {
        self.bands.len() == 2 && self.bands[0].1.len() == 2 && self.bands[1].1.is_empty()
    }

    /// The region from QuickDraw's bytes: its size word, box and data.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let word = |i: usize| {
            bytes
                .get(i..i + 2)
                .map_or(END, |b| i16::from_be_bytes([b[0], b[1]]))
        };
        let size = word(0) as u16 as usize;
        if size <= 10 {
            return Self::rect(Rect {
                top: word(2),
                left: word(4),
                bottom: word(6),
                right: word(8),
            });
        }
        // The box as QuickDraw draws by it [measured: `rgnbox`]: one empty
        // or inverted, nothing; otherwise the scanlines held to it, and the
        // first scanline's span taken from the box's top, however far
        // below that it begins.
        let bbox = Rect {
            top: word(2),
            left: word(4),
            bottom: word(6),
            right: word(8),
        };
        if bbox.bottom <= bbox.top || bbox.right <= bbox.left {
            return Self::empty();
        }
        let mut bands = Vec::new();
        let mut coverage: Vec<i16> = Vec::new();
        let mut at = 10;
        while at + 2 <= size {
            let y = word(at);
            at += 2;
            if y == END {
                break;
            }
            let mut points = Vec::new();
            while at + 2 <= size && word(at) != END {
                points.push(word(at));
                at += 2;
            }
            at += 2;
            coverage = symmetric(&coverage, &points);
            bands.push((y, coverage.clone()));
        }
        if let Some(first) = bands.first_mut() {
            first.0 = first.0.min(bbox.top);
        }
        let mut r = Self { bands };
        r.canonical();
        r.sect(&Self::rect(bbox))
    }

    /// QuickDraw's bytes for the region.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut words: Vec<i16> = Vec::new();
        if !self.is_rect() && !self.is_empty() {
            let mut previous: Vec<i16> = Vec::new();
            for (y, coverage) in &self.bands {
                words.push(*y);
                words.extend(symmetric(&previous, coverage));
                words.push(END);
                previous.clone_from(coverage);
            }
            words.push(END);
        }
        let b = self.bbox();
        let size = 10 + 2 * words.len();
        let mut out = Vec::with_capacity(size);
        out.extend_from_slice(&(size as u16).to_be_bytes());
        for v in [b.top, b.left, b.bottom, b.right] {
            out.extend_from_slice(&v.to_be_bytes());
        }
        for w in words {
            out.extend_from_slice(&w.to_be_bytes());
        }
        out
    }

    /// Drops repeated and leading empty bands.
    fn canonical(&mut self) {
        let mut out: Vec<(i16, Vec<i16>)> = Vec::new();
        for (y, c) in self.bands.drain(..) {
            let same = out.last().map_or(c.is_empty(), |(_, last)| *last == c);
            if !same {
                out.push((y, c));
            }
        }
        self.bands = out;
    }

    /// The coverage at row y.
    fn at(&self, y: i16) -> &[i16] {
        match self.bands.iter().rposition(|(by, _)| *by <= y) {
            Some(i) => &self.bands[i].1,
            None => &[],
        }
    }

    /// Two regions combined row by row, by what each covers.
    fn combine(&self, other: &Region, keep: impl Fn(bool, bool) -> bool) -> Region {
        let mut ys: Vec<i16> = self
            .bands
            .iter()
            .chain(&other.bands)
            .map(|(y, _)| *y)
            .collect();
        ys.sort_unstable();
        ys.dedup();
        let bands = ys
            .into_iter()
            .map(|y| (y, merge(self.at(y), other.at(y), &keep)))
            .collect();
        let mut r = Region { bands };
        r.canonical();
        r
    }

    #[must_use]
    pub fn union(&self, other: &Region) -> Region {
        self.combine(other, |a, b| a || b)
    }

    #[must_use]
    pub fn sect(&self, other: &Region) -> Region {
        self.combine(other, |a, b| a && b)
    }

    #[must_use]
    pub fn diff(&self, other: &Region) -> Region {
        self.combine(other, |a, b| a && !b)
    }

    #[must_use]
    pub fn xor(&self, other: &Region) -> Region {
        self.combine(other, |a, b| a != b)
    }

    #[must_use]
    pub fn offset(&self, dh: i16, dv: i16) -> Region {
        Region {
            bands: self
                .bands
                .iter()
                .map(|(y, c)| {
                    (
                        y.wrapping_add(dv),
                        c.iter().map(|x| x.wrapping_add(dh)).collect(),
                    )
                })
                .collect(),
        }
    }

    /// `InsetRgn`: shrunk by `dh` and `dv` on every side, as every shift up
    /// to them intersected -- or grown, by their union, where negative.
    #[must_use]
    pub fn inset(&self, dh: i16, dv: i16) -> Region {
        let mut r = self.clone();
        for (d, horizontal) in [(dh, true), (dv, false)] {
            let base = r.clone();
            for s in 1..=d.unsigned_abs() as i16 {
                let shifts = if horizontal {
                    [base.offset(s, 0), base.offset(-s, 0)]
                } else {
                    [base.offset(0, s), base.offset(0, -s)]
                };
                for shifted in shifts {
                    r = if d > 0 {
                        r.sect(&shifted)
                    } else {
                        r.union(&shifted)
                    };
                }
            }
        }
        r
    }

    /// Every coordinate taken through a function, the y's by `v` and the
    /// x's by `h` (each not decreasing): `MapRgn`'s work. Bands that come
    /// to the same y keep the lower; spans that close up go.
    #[must_use]
    pub fn map(&self, across: impl Fn(i16) -> i16, down: impl Fn(i16) -> i16) -> Region {
        let mut bands: Vec<(i16, Vec<i16>)> = Vec::new();
        for (top, xs) in &self.bands {
            let top = down(*top);
            let mut spans = Vec::new();
            for pair in xs.chunks(2) {
                let (left, right) = (across(pair[0]), across(pair[1]));
                if right > left {
                    spans.push(left);
                    spans.push(right);
                }
            }
            match bands.last_mut() {
                Some(last) if last.0 == top => last.1 = spans,
                _ => bands.push((top, spans)),
            }
        }
        let mut r = Region { bands };
        r.canonical();
        r
    }

    /// The bands as rows: each band's top, bottom and spans.
    pub fn rows(&self) -> impl Iterator<Item = (i16, i16, &[i16])> {
        self.bands
            .windows(2)
            .map(|w| (w[0].0, w[1].0, w[0].1.as_slice()))
    }

    pub fn contains(&self, p: Point) -> bool {
        self.at(p.v)
            .chunks(2)
            .any(|i| i.len() == 2 && p.h >= i[0] && p.h < i[1])
    }

    /// `RectInRgn`: whether the rectangle and the region share a pixel.
    pub fn touches(&self, r: Rect) -> bool {
        !self.sect(&Region::rect(r)).is_empty()
    }
}

/// The symmetric difference of two sorted sets of x coordinates, sorted:
/// the points in one and not the other.
fn symmetric(first: &[i16], second: &[i16]) -> Vec<i16> {
    let mut out: Vec<i16> = first
        .iter()
        .filter(|x| second.binary_search(x).is_err())
        .copied()
        .collect();
    out.extend(second.iter().filter(|x| first.binary_search(x).is_err()));
    out.sort_unstable();
    out
}

/// Two rows' intervals merged by `keep`, as boundaries.
fn merge(a: &[i16], b: &[i16], keep: &impl Fn(bool, bool) -> bool) -> Vec<i16> {
    let mut xs: Vec<i16> = a.iter().chain(b).copied().collect();
    xs.sort_unstable();
    xs.dedup();
    let inside = |row: &[i16], x: i16| row.iter().filter(|&&b| b <= x).count() % 2 == 1;
    let mut out = Vec::new();
    let mut was = false;
    for x in xs {
        let now = keep(inside(a, x), inside(b, x));
        if now != was {
            out.push(x);
            was = now;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rectangle_is_ten_bytes() {
        let r = Region::rect(Rect::new(20, 10, 40, 30));
        assert_eq!(r.to_bytes(), [0, 10, 0, 10, 0, 20, 0, 30, 0, 40]);
    }

    #[test]
    fn bytes_go_and_come_back() {
        let l =
            Region::rect(Rect::new(0, 0, 20, 100)).union(&Region::rect(Rect::new(0, 80, 60, 100)));
        assert_eq!(Region::from_bytes(&l.to_bytes()), l);
        assert_eq!(l.bbox(), Rect::new(0, 0, 60, 100));
    }

    #[test]
    fn empty_results_are_the_empty_region() {
        let a = Region::rect(Rect::new(0, 0, 10, 10));
        let b = Region::rect(Rect::new(10, 0, 20, 10));
        assert!(a.sect(&b).is_empty());
        assert_eq!(a.sect(&b).to_bytes(), [0, 10, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
}
