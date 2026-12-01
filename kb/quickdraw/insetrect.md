---
kind: trap
manager: QuickDraw
name: InsetRect
trap: 0xA8A9
versions:
  '6.0.8': exact
probes: [rectops]
records: [inset]
source: crates/macloom-toolbox/src/quickdraw/rect.rs
---

## Observed behaviour

- [[measured]] The rectangle is moved in by `dh` on its left and right and
  by `dv` on its top and bottom, out where they are negative, and that is
  all. [[probe:rectops]] `inset`, 5 of 5 records, Mac Plus ROM v3, System
  6.0.8.
- [[measured]] A rectangle inset to nothing or past it is left as the
  arithmetic leaves it: 0..10 inset 5 across is 5..5, flat; inset 6, 6..4,
  inverted.
- [[refused]] "Set to the empty rectangle (0,0,0,0) where its width or
  height goes under one": MacLoom's first rule, written from memory of Inside
  Macintosh before anything was recorded. 3 of 5 records; `to-nothing` and
  `past-nothing` refuse it. Whether Inside Macintosh says so, and whether a
  later ROM does it, is not yet checked.

## Nuances

- A program that insets a rectangle and tests it with `EmptyRect` finds it
  empty either way; one that reads its edges finds them flat or crossed.

## Inside the ROM

Not yet read.

## Implementation

`Rect::inset`, `crates/macloom-toolbox/src/quickdraw/rect.rs`.
