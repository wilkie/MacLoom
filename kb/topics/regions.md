---
kind: topic
name: Regions
probes: [regions, qdglobals, rgnlines]
source: crates/macloom-toolbox/src/quickdraw/region.rs
---

QuickDraw's sets of pixels, which every window, clip and update is made of.
Programs read them directly -- `rgnBBox` above all -- so MacLoom keeps them
in guest memory as QuickDraw keeps them, byte for byte.

## Observed behaviour

On a Mac Plus (ROM v3) under System 6.0.8, [[probe:regions]], 64 of 64
records agreeing:

- [[measured]] A region is a word of size, its bounding box, and -- unless
  it is a rectangle or empty, which are ten bytes alone -- scan lines: a y,
  the x coordinates where coverage changes from the line above, `$7FFF`; and
  a last `$7FFF`. Every result is in that form, the least scan lines that
  say it.
- [[measured]] An empty region's box is (0,0,0,0), however it came to be
  empty: `SetRectRgn` of a flat or an inverted rectangle, `SectRgn` of
  rectangles that only touch, `XorRgn` of a region with itself, `InsetRgn`
  to nothing or past it.
- [[measured]] `UnionRgn`, `SectRgn`, `DiffRgn` and `XorRgn` are the set
  operations on pixels; `OffsetRgn` moves every coordinate.
- [[measured]] `InsetRgn` of a rectangle or an L, inward and outward, is
  the region every shift up to the inset keeps (inward), or reaches
  (outward) -- erosion and dilation by the inset's rectangle. Whether an
  irregular shape's inset parts from that is not yet asked.
- [[measured]] Between `OpenRgn` and `CloseRgn`, `FrameRect` adds its
  rectangle's outline: two overlapping outlines give their exclusive-or.
- [[measured]] `RectInRgn` answers whether the rectangle and region share a
  pixel, here exactly; `PtInRgn` excludes the bottom and right edges.
- [[measured]] [[probe:qdglobals]]: a fresh port's `visRgn` is the screen,
  and its `clipRgn` (-32767,-32767,32767,32767), "wide open".

## Nuances

- Inside Macintosh says `RectInRgn` may answer true where the rectangle
  meets only the region's bounding box; nothing recorded has asked a case
  that would show it.

## Lines into an open region, and polygons

Probed by [[probe:rgnlines]], 15 paths:

- [[measured]] Lines drawn while a region is open (`LineTo`, `Line`) are
  recorded, not drawn, and fill even-odd: each line not level marks each
  row from its upper end down to, not including, its lower -- at a pixel of
  the trail `LineTo` would draw: a line falling to the right at the
  leftmost pixel of the row below, one falling to the left or straight
  down at the leftmost of the row itself. A rectangle drawn as four lines
  is the rectangle; a bowtie's crossing is hollow; the pen's size plays no
  part; lines and `FrameRect` together XOR. All 14 closed paths agree.
- [[measured]] Each line also marks its own two ends, which a closed path
  cancels at every corner. A path not closed leaves them, and the Mac's
  region never closes: its last row the line's end, its box the ends'
  (`open`). Known gap (`rgnlines:path`): MacLoom covers the same pixels
  within the box -- what lies left of the line -- but its bands cannot
  hold a region that does not close. A lone vertical line is empty.
- [[inferred]] A polygon (`OpenPoly` .. `ClosePoly`) records its points
  the same way, its first the pen's place; `PaintPoly`, `ErasePoly`,
  `InvertPoly`, `FillPoly` fill the region its edges make, closed if they
  are not; `FramePoly` draws its lines with the pen. Humpback's arrows
  draw as the Mac's do; not yet probed on their own.

## Implementation

`crates/macloom-toolbox/src/quickdraw/region.rs`: bands, from each y where
coverage changes, the intervals covered; operations sweep both regions' rows
and keep the bands canonical, so the bytes written are QuickDraw's.
