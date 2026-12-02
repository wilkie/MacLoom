---
kind: topic
name: Text styles
probes: [styles]
source: crates/macloom-toolbox/src/managers/text.rs
---

What bold, italic, underline, outline, shadow, condense and extend do to a
font's metrics, its widths and its glyphs.

## Observed behaviour

On a Mac Plus under System 6.0.8, [[probe:styles]]: Chicago 12, Geneva 9
and 12, Times 12 and Monaco 9, each in every style alone, twelve together,
and all seven -- 400 records, every one agreeing.

- [[measured]] `TextFace` takes the style from the low byte of its word.
- [[measured]] Each style adds to every character's advance: the Font
  Manager's own extras -- bold 1, outline 1, shadow 2, condense -1, extend
  1, italic and underline nothing -- where a family's `FOND` has its flags'
  bit 13 set (Chicago, Geneva, Monaco) or there is none; otherwise the
  `FOND`'s `ffProperty` table (offset 28, 4.12, times the size, rounded):
  Times' shadow, 1/12 of 12, is 1. Styles together add their extras.
- [[measured]] `GetFontInfo`: `widMax` grows by the extra; outline or
  shadow raise the ascent by 1, and lower the descent by 1 for outline and
  2 for shadow.
- [[measured]] Bold is each glyph OR'd with itself a pixel to the right.
- [[measured]] Italic moves each row of a glyph right by half its height
  above the bottom of the font's cell, `floor((baseline + descent - 1 -
  y) / 2)`: Chicago 12's and the 9-point fonts' rows pair differently for
  it, and the rule fits both. The underline is not slanted.
- [[measured]] Underline is the row below the baseline, from the pen's
  start to its end, broken wherever a pixel of the text is at or beside it:
  each descender stands in a gap a pixel wide either side.
- [[measured]] Outline is the whole line -- underline and all -- grown a
  pixel every way, less the line; shadow, grown a pixel up and left and two
  down and right; outline and shadow, three down and right. The whole line
  at once: one glyph's ring does not fall inside its neighbour.
- [[measured]] Condense and extend change only the advance.
- [[refused]] Italic measured from the baseline (`ceil((1 - y) / 2)`):
  right for the fonts with a descent of 3, wrong for Geneva 9 and Monaco 9.
  Outline and shadow glyph by glyph: wrong where rings meet (Times shadow).
  The underline drawn after the hollowing: wrong for every underline with
  outline or shadow.

## Implementation

`slanted`, `hollowed`, `underline` and `style_extra` in
`crates/macloom-toolbox/src/managers/text.rs`; `style_extras` in
`crates/macloom-toolbox/src/quickdraw/font.rs`. Styles in a scaled size are
not yet drawn as the Mac draws them (`kb/topics/fonts.md`).
