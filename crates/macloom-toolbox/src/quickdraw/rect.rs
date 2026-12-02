//! QuickDraw's rectangle arithmetic: `SetRect`, `OffsetRect`, `InsetRect`,
//! `SectRect`, `UnionRect`, `EqualRect`, `EmptyRect`, `PtInRect`.
//!
//! Each rule is measured: `rectops` asks each at its edges, recorded on the
//! Mac Plus's ROM (v3) under System 6.0.8, and all 26 records agree
//! (`tests/rectops.rs`) [measured]. One rule from memory of Inside Macintosh
//! was refused by the records: see `inset`.

/// A rectangle, as QuickDraw lays it out: top, left, bottom, right -- not
/// Windows' left, top, right, bottom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub top: i16,
    pub left: i16,
    pub bottom: i16,
    pub right: i16,
}

/// A point, vertical first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    pub v: i16,
    pub h: i16,
}

impl Rect {
    pub const EMPTY: Rect = Rect {
        top: 0,
        left: 0,
        bottom: 0,
        right: 0,
    };

    /// `SetRect`.
    pub fn new(left: i16, top: i16, right: i16, bottom: i16) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }

    /// `EmptyRect`: no pixels, where bottom is not below top or right not
    /// past left.
    pub fn is_empty(&self) -> bool {
        self.bottom <= self.top || self.right <= self.left
    }

    /// `OffsetRect`. Wraps, as 16-bit arithmetic does: 32760 moved 10 is
    /// -32766 (`rectops` `offset wrapped`).
    pub fn offset(&mut self, dh: i16, dv: i16) {
        self.left = self.left.wrapping_add(dh);
        self.right = self.right.wrapping_add(dh);
        self.top = self.top.wrapping_add(dv);
        self.bottom = self.bottom.wrapping_add(dv);
    }

    /// `InsetRect`: shrunk by `dh` and `dv` on each side (grown if
    /// negative), and nothing more. A rectangle inset to nothing or past it
    /// is left as the arithmetic leaves it, flat or inverted: 0..10 inset 5
    /// is 5..5, inset 6 is 6..4 (`rectops` `inset to-nothing`,
    /// `past-nothing`). [refused] "Set to the empty rectangle when its
    /// width or height goes under one", written here first from memory of
    /// Inside Macintosh: 24 of 26 records.
    pub fn inset(&mut self, dh: i16, dv: i16) {
        self.top = self.top.wrapping_add(dv);
        self.left = self.left.wrapping_add(dh);
        self.bottom = self.bottom.wrapping_sub(dv);
        self.right = self.right.wrapping_sub(dh);
    }

    /// `SectRect`: the intersection, and whether there is one. Rectangles
    /// that only touch do not intersect; with none, the destination is
    /// written with the empty rectangle (0,0,0,0), not left as it was.
    pub fn intersect(&self, other: &Rect) -> (Rect, bool) {
        let r = Rect {
            top: self.top.max(other.top),
            left: self.left.max(other.left),
            bottom: self.bottom.min(other.bottom),
            right: self.right.min(other.right),
        };
        if r.is_empty() {
            (Rect::EMPTY, false)
        } else {
            (r, true)
        }
    }

    /// `UnionRect`: the smallest and largest of each edge -- an empty or
    /// inverted rectangle is taken as it is, not left out as Windows'
    /// `UnionRect` leaves it out (`rectops` `union empty`, `both-empty`).
    #[must_use]
    pub fn union(&self, other: &Rect) -> Rect {
        Rect {
            top: self.top.min(other.top),
            left: self.left.min(other.left),
            bottom: self.bottom.max(other.bottom),
            right: self.right.max(other.right),
        }
    }

    /// `PtInRect`: the pixel below and right of the point is in the
    /// rectangle -- the top and left edges are in, the bottom and right out.
    pub fn contains(&self, p: Point) -> bool {
        p.h >= self.left && p.h < self.right && p.v >= self.top && p.v < self.bottom
    }

    /// `Pt2Rect`: the smallest rectangle with both points at its corners,
    /// whichever order they come in [documented: Inside Macintosh I-175;
    /// measured: `rectops`].
    pub fn from_points(a: Point, b: Point) -> Self {
        Rect::new(a.h.min(b.h), a.v.min(b.v), a.h.max(b.h), a.v.max(b.v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touching_rectangles_do_not_intersect() {
        let a = Rect::new(0, 0, 10, 10);
        assert_eq!(a.intersect(&Rect::new(10, 0, 20, 10)), (Rect::EMPTY, false));
        assert_eq!(
            a.intersect(&Rect::new(5, 5, 15, 15)),
            (Rect::new(5, 5, 10, 10), true)
        );
    }

    #[test]
    fn inset_past_nothing_is_inverted() {
        let mut r = Rect::new(0, 0, 10, 10);
        r.inset(6, 0);
        assert_eq!(
            r,
            Rect {
                top: 0,
                left: 6,
                bottom: 10,
                right: 4
            }
        );
    }

    #[test]
    fn the_bottom_right_edges_are_outside() {
        let r = Rect::new(0, 0, 10, 10);
        assert!(r.contains(Point { v: 0, h: 0 }));
        assert!(!r.contains(Point { v: 10, h: 5 }));
        assert!(!r.contains(Point { v: 5, h: 10 }));
    }
}
