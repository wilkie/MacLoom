//! The shapes QuickDraw draws, as regions: lines swept by the pen, ovals,
//! and frames. Each rule is measured by the `drawing` probe, pixel for pixel,
//! on the Plus.

use super::rect::Rect;
use super::region::Region;

/// The pixels of a one-pixel line from `(h1, v1)` to `(h2, v2)`, both ends
/// in [measured: `shapes`' 366 lines and `drawing`'s 13, every row].
///
/// QuickDraw draws a line from its upper end down, whichever end it was
/// given first, and works in 16.16 fixed point, its slopes truncated:
///
/// - a shallow line (wider than it is tall) steps down a row at the k-th
///   time where `h1 ± (k - 1/2) * S` falls, S = |dx| / dy, that position
///   rounded a half up in absolute coordinates -- so an exact half rounds
///   one way rightward and the other leftward, and a slope S cannot hold
///   exactly rounds a near-half down;
/// - a steep line, and a diagonal, takes at row r the pixel
///   `h1 ± (r + 1/2) * m`, m = |dx| / dy, its offset rounded a half down.
///
/// Rounding the exact ideal line instead parts from it on 34 of the 366,
/// and Bresenham's column-by-column rounding on `drawing`'s `shallow`.
pub fn line_points(h1: i16, v1: i16, h2: i16, v2: i16) -> Vec<(i16, i16)> {
    let ((h1, v1), (h2, v2)) = if v1 <= v2 {
        ((h1, v1), (h2, v2))
    } else {
        ((h2, v2), (h1, v1))
    };
    let (h1, v1) = (i64::from(h1), i64::from(v1));
    let dx = i64::from(h2) - h1;
    let dy = i64::from(v2) - v1;
    let (adx, sign) = (dx.abs(), dx.signum());
    let mut points = Vec::new();
    let point = |h: i64, v: i64| (h as i16, v as i16);
    if adx > dy {
        // Shallow: S in 16.16, truncated; the k-th step's pixel, absolute.
        let s = if dy > 0 { (adx << 16) / dy } else { 0 };
        let step = |k: i64| ((h1 << 17) + sign * (2 * k - 1) * s + 0x1_0000).div_euclid(0x2_0000);
        let mut k = 1;
        let mut minor = 0;
        for i in 0..=adx {
            while dy > 0 && k <= dy && (step(k) - h1).abs() <= i {
                minor += 1;
                k += 1;
            }
            points.push(point(h1 + sign * i, v1 + minor));
        }
    } else {
        // Steep: m in 16.16, truncated; each row's pixel, a half down.
        let m = if dy > 0 { (adx << 16) / dy } else { 0 };
        for r in 0..=dy {
            let offset = ((2 * r + 1) * m + 0xFFFF).div_euclid(0x2_0000);
            points.push(point(h1 + sign * offset, v1 + r));
        }
    }
    points
}

/// The region lines drawn into an open region make (`OpenRgn`), each
/// `(h1, v1, h2, v2)` [measured: `rgnlines`, all 15 paths]:
///
/// - each line not level marks each row from its upper end down to (not
///   including) its lower, at a pixel of the trail `LineTo` would draw
///   (`line_points`): a line falling to the right at the leftmost pixel of
///   the row below; one falling to the left, or straight down, at the
///   leftmost of the row itself;
/// - each row covers what lies between its marks taken in pairs -- from the
///   left edge of all the lines' ends to the first, where there are an odd
///   number (a path not closed covers what lies left of it, a lone vertical
///   line nothing).
///
/// A path crossing itself is so filled even-odd; the pen's size plays no
/// part.
pub fn lines_region(lines: &[(i16, i16, i16, i16)]) -> Region {
    let Some(left_edge) = lines.iter().flat_map(|&(h1, _, h2, _)| [h1, h2]).min() else {
        return Region::empty();
    };
    let mut marks: std::collections::BTreeMap<i16, Vec<i16>> = std::collections::BTreeMap::new();
    for &(ha, va, hb, vb) in lines {
        if va == vb {
            continue;
        }
        let ((h1, v1), (h2, v2)) = if va < vb {
            ((ha, va), (hb, vb))
        } else {
            ((hb, vb), (ha, va))
        };
        let mut leftmost: std::collections::BTreeMap<i16, i16> = std::collections::BTreeMap::new();
        for (h, v) in line_points(h1, v1, h2, v2) {
            let e = leftmost.entry(v).or_insert(h);
            *e = (*e).min(h);
        }
        for v in v1..v2 {
            let row = if h2 > h1 { v + 1 } else { v };
            if let Some(&x) = leftmost.get(&row) {
                marks.entry(v).or_default().push(x);
            }
        }
    }
    Region::from_row_spans(marks.into_iter().map(|(v, mut xs)| {
        xs.sort_unstable();
        // Marks that meet cancel, as XOR would have them.
        let mut kept: Vec<i16> = Vec::new();
        for x in xs {
            if kept.last() == Some(&x) {
                kept.pop();
            } else {
                kept.push(x);
            }
        }
        if kept.len() % 2 == 1 {
            kept.insert(0, left_edge);
        }
        let spans: Vec<i16> = kept
            .chunks(2)
            .filter(|p| p[0] < p[1])
            .flatten()
            .copied()
            .collect();
        (v, spans)
    }))
}

/// A line swept by a pen of `width` by `height`: the pen's rectangle, its
/// top left at each pixel of the one-pixel line, all of them together
/// [measured: `line h-2x3`, `diag-2x3`, `shallow-4x1`, `steep-4x1`].
pub fn line(h1: i16, v1: i16, h2: i16, v2: i16, width: i16, height: i16) -> Region {
    if width <= 0 || height <= 0 {
        return Region::empty();
    }
    // Row by row: the pen's rows below each point, merged as spans.
    let mut region = Region::empty();
    let points = line_points(h1, v1, h2, v2);
    let mut run_start = 0;
    for i in 1..=points.len() {
        // A run of points on one row becomes one rectangle.
        if i == points.len() || points[i].1 != points[run_start].1 {
            let row = points[run_start].1;
            let lo = points[run_start..i].iter().map(|p| p.0).min().unwrap();
            let hi = points[run_start..i].iter().map(|p| p.0).max().unwrap();
            region = region.union(&Region::rect(Rect {
                top: row,
                left: lo,
                bottom: row.saturating_add(height),
                right: hi.saturating_add(width),
            }));
            run_start = i;
        }
    }
    region
}

/// An oval inscribed in a rectangle: in each row, the pixels whose centres
/// fall inside the ellipse, the row's vertical distance from the oval's
/// centre taken as the geometric mean of its top and bottom edges' -- in
/// doubled pixel coordinates, pixel (x, y) is in when
/// `X²h² + Ytop·Ybottom·w² ≤ w²h²`, X = 2x + 1 - w, Ytop = 2y - h,
/// Ybottom = 2y + 2 - h.
///
/// [inferred] From `shapes`' 590 ovals: each row's measured insets bound the
/// distance at which the ellipse is read, and in every row of every height
/// that distance squared is the row centre's less a quarter -- the product
/// of the edges' distances. 575 of 590 ovals agree, and the round ones of
/// `drawing`; the ellipse at pixel centres, 476. The rest -- ovals two
/// pixels high and wider than 14, inset 1 where this gives none, and some
/// odd sizes whose top and bottom rows differ (16x3: 2, 0, 1) -- are the
/// rounding of an incremental integer computation of the same, stepping
/// down from the top, not yet followed (a known gap in
/// `tests/conformance.rs`).
pub fn oval(r: Rect) -> Region {
    if r.is_empty() {
        return Region::empty();
    }
    let (w, h) = (
        i64::from(r.right) - i64::from(r.left),
        i64::from(r.bottom) - i64::from(r.top),
    );
    let limit = w * w * h * h;
    Region::from_rows((0..h).map(|y| {
        let yy = (2 * y - h) * (2 * y + 2 - h);
        // The first pixel in from the left; the oval is symmetric across.
        let inset = (0..w)
            .find(|&x| {
                let xx = 2 * x + 1 - w;
                xx * xx * h * h + yy * w * w <= limit
            })
            .unwrap_or(w);
        let top = r.top + y as i16;
        (top, r.left + inset as i16, r.right - inset as i16)
    }))
}

/// A shape's frame: the shape less the shape inset by the pen -- all of it,
/// where the pen is as wide as it [measured: `rect frame-3x2`,
/// `frame-wide-pen`, `oval frame-20`, `rgn frame-l-2x2`].
/// A rectangle with its corners rounded by an oval `ow` wide and `oh` high:
/// each corner a quarter of that oval, the rows between full.
pub fn round_rect(r: Rect, ow: i16, oh: i16) -> Region {
    let (ow, oh) = (ow.min(r.right - r.left), oh.min(r.bottom - r.top));
    let corner = oval(Rect::new(0, 0, ow, oh));
    let spans: std::collections::HashMap<i16, (i16, i16)> = corner
        .rows()
        .flat_map(|(top, bottom, s)| (top..bottom).map(move |y| (y, (s[0], s[s.len() - 1]))))
        .collect();
    let half = oh / 2;
    Region::from_rows((r.top..r.bottom).map(|y| {
        let oy = if y - r.top < half {
            Some(y - r.top)
        } else if r.bottom - y <= oh - half {
            Some(oh - (r.bottom - y))
        } else {
            None
        };
        match oy.and_then(|oy| spans.get(&oy)) {
            Some(&(l, rt)) => (y, r.left + l, r.right - (ow - rt)),
            None => (y, r.left, r.right),
        }
    }))
}

pub fn frame(shape: &Region, inner: &Region) -> Region {
    shape.diff(inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_a_pixel() {
        assert_eq!(line_points(20, 20, 20, 20), [(20, 20)]);
    }

    #[test]
    fn the_shallow_line_steps_where_the_mac_steps() {
        // Rows begin at these columns on the Plus (`drawing`, `line shallow`).
        let starts: Vec<i16> = {
            let points = line_points(2, 5, 60, 20);
            (5..=20)
                .map(|row| points.iter().find(|p| p.1 == row).unwrap().0)
                .collect()
        };
        assert_eq!(
            starts,
            [2, 4, 8, 12, 16, 19, 23, 27, 31, 35, 39, 43, 46, 50, 54, 58]
        );
    }

    #[test]
    fn lines_are_drawn_from_the_top() {
        assert_eq!(line(50, 20, 5, 10, 1, 1), line(5, 10, 50, 20, 1, 1));
    }
}
