---
kind: topic
name: Ovals
probes: [drawing, shapes]
source: crates/macloom-toolbox/src/quickdraw/shapes.rs
---

QuickDraw's ovals: nearly MacLoom's.

## Observed behaviour

On a Mac Plus under System 6.0.8, [[probe:shapes]]: 590 ovals, every size
from 1x1 to 24x24 and some long and large; and [[probe:drawing]]'s six.

- [[inferred]] In each row, the pixels whose centres fall inside the
  ellipse, the row read at the geometric mean of its top and bottom edges'
  distances from the centre -- in doubled pixel coordinates, pixel (x, y)
  is in when `X²h² + Ytop·Ybottom·w² ≤ w²h²`. Found by bounding, for every
  height and row, the distance at which each width's recorded inset can be
  read: that distance squared is the row centre's less a quarter, in every
  row of every height but one. 575 of 590 ovals, and all six of `drawing`'s
  (`FrameOval` with them).
- [[measured]] Not wholly so: ovals two pixels high and wider than 14 are
  inset by 1 where that rule gives none, and some odd sizes are not
  symmetric top to bottom (16x3: rows inset 2, 0, 1; 24x3: 3, 0, 2; also
  3x12, 100x7, 2x8) -- 15 ovals.
- [[inferred]] The 15 are the rounding of an incremental integer
  computation of the same quantity, stepping down from the top; what would
  settle it is a reading of the ROM's oval routine.
- [[refused]] The ellipse at pixel centres: 476 of 590. That ellipse with an
  allowance `X²h² + Y²w² ≤ w²h² + δ`, δ a multiple of w·h, max², min²,
  w²+h², w²h²/min, w²h²/max or w²h²/(w+h): no multiple fits every oval.
- [[measured]] `FrameOval` is the oval less the oval of its rectangle inset
  by the pen, as every frame is (`kb/topics/drawing.md`).
- [[measured]] `SlopeFromAngle` ($A8BC) and `AngleFromSlope` ($A8C4), the
  arcs' angle arithmetic, agree with the ROM's own tables of tan, read out
  of it: a whole part (0 below 45 degrees, 1 to 63, a byte from 64 on,
  $FF the largest) and a fraction in 65536ths, 14 of them a unit or more
  from tan computed. `SlopeFromAngle` takes the angle modulo 180 and is
  negative to 90 (an angle from 12 o'clock, clockwise; y down).
  `AngleFromSlope` takes the slope's magnitude less 500, the first angle
  from 0 whose slope is at least that, and 180 less it for a slope not
  negative [measured: `anglemath`, 319 of 319].

## Implementation

`oval` in `crates/macloom-toolbox/src/quickdraw/shapes.rs`: the geometric-
mean rule; the 15 others a known gap (`shapes:oval`).
