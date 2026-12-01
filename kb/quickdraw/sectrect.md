---
kind: trap
manager: QuickDraw
name: SectRect
trap: 0xA8AA
versions:
  '6.0.8': exact
probes: [rectops]
records: [sect]
source: crates/macloom-toolbox/src/quickdraw/rect.rs
---

## Observed behaviour

- [[measured]] The intersection of the two rectangles is put in the third,
  and the answer is whether they intersect. Rectangles that only touch at an
  edge do not. [[probe:rectops]] `sect`, 5 of 5 records, Mac Plus ROM v3,
  System 6.0.8.
- [[measured]] Where they do not intersect, the destination is written with
  the empty rectangle (0,0,0,0), not left as it was: the probe fills it with
  7s first.

## Nuances

- Whether the destination may be one of the sources is not yet asked.
- Rectangles are `top, left, bottom, right`: the reverse pairs of Windows'.

## Inside the ROM

Not yet read.

## Implementation

`Rect::intersect`, `crates/macloom-toolbox/src/quickdraw/rect.rs`.
