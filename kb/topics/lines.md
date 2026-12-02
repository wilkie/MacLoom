---
kind: topic
name: Lines
probes: [drawing, shapes]
source: crates/macloom-toolbox/src/quickdraw/shapes.rs
---

How QuickDraw decides which pixels a line covers -- not Bresenham's.

## Observed behaviour

On a Mac Plus under System 6.0.8, [[probe:shapes]]'s 366 lines (from one
point to every point of a square around it, both ways) and
[[probe:drawing]]'s 13, every row agreeing:

- [[measured]] A line is drawn from its upper end down, whichever end it was
  given first.
- [[measured]] It is worked in 16.16 fixed point, its slope truncated. A
  shallow line (wider than tall) steps down a row for the k-th time where
  `h1 ± (k - ½)·S` falls, S = |dx|/dy, rounded a half up in absolute
  coordinates. A steep line, and a diagonal, takes at row r the pixel
  `h1 ± (r + ½)·m`, m = |dx|/dy, its offset rounded a half down.
- [[measured]] A pen of w by h is its rectangle, top left at each pixel of
  the one-pixel line, all together.
- [[refused]] Rounding the exact ideal line: 330 of 366. A half rounded down
  in shallow lines and up in steep ones: 293. The fixed-point slope with the
  positions rounded along the line, not in absolute coordinates: 354.
  Bresenham's column-by-column rounding: parts from `drawing`'s `shallow`.

## Implementation

`line_points` and `line` in `crates/macloom-toolbox/src/quickdraw/shapes.rs`.
