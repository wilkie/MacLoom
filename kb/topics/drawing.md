---
kind: topic
name: Drawing
probes: [drawing]
source: crates/macloom-toolbox/src/managers/quickdraw.rs
---

What QuickDraw puts in a bitmap, as [[probe:drawing]] recorded it on a Mac
Plus under System 6.0.8, all 44 of its records agreeing (ovals:
`kb/topics/ovals.md`).

## Observed behaviour

- [[read out]] Drawing honours the port's colours, even on a 1-bit screen,
  where a colour is black but for `whiteColor` (30): copy sets a pattern's
  set bits to the foreground and the rest to the background; or paints its
  set bits in the foreground; bic, in the background; xor inverts. Black on
  white -- every probe here -- these are the boolean modes. The System's
  `MBDF` highlights a title by drawing white on black (`kb/topics/menus.md`).
- [[read out]] QuickDraw keeps a private pattern alignment, 168 bytes below
  `thePort`; patterns start there (`kb/topics/windows.md`).
- [[measured]] A shape is drawn where it, the port's `visRgn`, its
  `clipRgn` and its bitmap's bounds all meet.
- [[measured]] A pattern's row and column are the local coordinates' low
  three bits: after `SetOrigin`, patterns move with the origin.
- [[measured]] The eight pattern modes are what their names say, each pixel
  by the pattern's bit under it: `patCopy`, `patOr`, `patXor`, `patBic` and
  their `notPat` forms.
- [[measured]] `PaintRect` uses the pen's pattern and mode, `EraseRect` the
  background pattern copied, `InvertRect` black exclusive-or'd, `FillRect` its
  own pattern copied; a rectangle flat or inverted draws nothing.
- [[measured]] A frame -- `FrameRect`, `FrameOval`, `FrameRgn` -- is the
  shape less the shape inset by the pen's width and height: all of it where
  the pen is as large as it.
- [[measured]] `SetOrigin` moves `portRect`, the bitmap's bounds and
  `visRgn` together, so the same pixels have new coordinates.

## Implementation

`Mac::draw` and the shape traps in
`crates/macloom-toolbox/src/managers/quickdraw.rs`; the shapes in
`crates/macloom-toolbox/src/quickdraw/shapes.rs`.
