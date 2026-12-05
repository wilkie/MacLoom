---
kind: topic
name: Drawing
probes: [drawing, fontname, pixpict, pictcolor, deltapoint, pixbig, rgnbox, nilcopy]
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

- [[measured]] With the pen in a source mode (0 to 7), a rectangle, a
  region or a rectangle's frame is drawn as if the source were each
  pixel's own value: `srcCopy`, `srcOr` and `notSrcBic` leave it,
  `srcXor` and `srcBic` clear it, `notSrcCopy` inverts it, `notSrcOr` and
  `notSrcXor` set it, whatever the pen's pattern. An oval, a rounded
  rectangle or a line draws nothing at all [[probe:penmodes]]. Black
  Night's documents dim a button by `PaintRect` in `srcBic` with a gray
  pen: on the Mac it goes white.

- [[measured]] `DeltaPoint(a, b)` is a less b, v in the high word and h
  in the low, each wrapping alone; `PinRect(r, pt)` holds v to top ..
  bottom - 1 and h to left .. right - 1, the first end then the second,
  so an empty rect gives (top - 1, left - 1) [[probe:deltapoint]].

## Pictures

- [[read out]] `DrawPicture` (the System's, $AEDC) saves the port's first
  108 bytes and starts it fresh ($AFA4-$AFD6):
  - `bkPat` white and `fillPat` black;
  - the pen at (0, 0), 1 by 1, `patCopy` and black, with `pnVis` kept;
  - `txFont`, `txFace` and `txSize` nought, `txMode` `srcOr`, no
    `spExtra`;
  - black on white.

  It puts the port back after. Text in a picture with no mode opcode is
  drawn in `srcOr` [observed: the Absynth manual's page, played in a port
  left in `srcCopy`, keeps the heading's descender over the line under
  it, as MacLoom now does].
- [[measured]] `DrawPicture` draws nothing until the picture's clip
  region opcode ($01): the clip starts empty. The region, mapped as the
  frame to the destination, is then the clip, within the port's own; the
  port's clip is put back after [[probe:fontname]] (`v1` blank, `v1clip`
  drawn).
- [[measured]] `fontName` ($2C) is passed over, by its length word, in a
  version 1 picture too, as is `glyphState` ($2E); the font is the picture's
  `txFont` ID as it is, whatever name the opcode gives it: Monaco's ID
  named "Geneva" draws Monaco [[probe:fontname]]. ZTerm's pictures, version
  1, carry both.
- [[measured]] A picture's bits are drawn in boolean modes, where
  `CopyBits` itself would take the colour modes' low bits: `blend` (32) and
  `ditherCopy` (64) copy; `addPin` (33) and `adMax` (37) clear; `addOver`
  (34), `subOver` (38) and `hilite` (50) invert; `subPin` (35),
  `transparent` (36) and `adMin` (39) or [[probe:pixpict]]. An 8-bit
  pixmap's pixels are black where their colour is dark: white and a mid
  grey ($8000) white, black black, by the table whichever index. ZipIt's
  picture, a pixmap in `transparent`, is then the same as the Mac's.
- [[measured]] A version 2 picture's 8-bit pixmap by `PackBitsRgn` ($99)
  draws as by `PackBitsRect` ($98), its region the clip; a 256-entry table
  and rows over 250 bytes (their counts words) too [[probe:pixbig]] --
  Virtus VR's, 360 by 188.
- [[measured]] QuickDraw clips by a region's bounding box as well as its
  scanlines: a box empty or inverted draws nothing whatever the scanlines;
  one smaller than they are holds them to it; one larger reaches up to its
  top, the first scanline's span drawn from there [[probe:rgnbox]].
- [[measured]] `CopyBits` with `thePort` nil clips to nothing but the
  destination: screen to screen, it copies over the menu bar
  [[probe:nilcopy]].
- [[measured]] A version 2 picture's `RGBFgCol` ($1A) and `RGBBkCol` ($1B)
  are the old colours: red as the foreground draws black, white as it
  draws nothing, red or black as the background fills the erased part
  black; the port's own `fgColor` and `bkColor` are back after.
  `HiliteMode` ($1C), `HiliteColor` ($1D), `DefHilite` ($1E) and `OpColor`
  ($1F) change nothing drawn [[probe:pictcolor]]. Which of the eight old
  colours each RGB is taken as (each component's top bit) is inferred.
  `PnLocHFrac` ($15) and `ChExtra` ($16), a word each, and $17 to $19,
  none, are passed over [inferred: Apple Personal Diagnostics' guide has
  $15, and its screen is then the Mac's].

## Implementation

`Mac::draw` and the shape traps in
`crates/macloom-toolbox/src/managers/quickdraw.rs`; the shapes in
`crates/macloom-toolbox/src/quickdraw/shapes.rs`.
