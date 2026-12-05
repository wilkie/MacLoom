---
kind: topic
name: Fonts and text
probes: [fonts, scriptvars, charpix, textcopy, styles14, nfnt, glyphstate, scriptsel, swapfont, spaceextra]
source: crates/macloom-toolbox/src/quickdraw/font.rs
---

The Font Manager's choice of font, and QuickDraw's text drawn from it,
plain style.

## Observed behaviour

On a Mac Plus under System 6.0.8, whose System file has Chicago 12; Geneva
9, 10, 12, 14, 18, 20 and 24; Monaco 9 and 12; and Times, Helvetica, Courier
and Symbol 10 and 12. [[probe:fonts]]: 189 records -- `GetFontInfo` and
every `CharWidth` for nine families at nine sizes, and 27 drawings.

- [[measured]] Font 0 is Chicago; font 1, the application font, is Geneva;
  a family the System lacks (New York, 2) is drawn in Geneva.
- [[measured]] A family's `FOND` names each size's strike by ID: an
  `NFNT` of that ID, from anywhere in the resource chain, before a `FONT`
  of it; a `FONT` where there is no `NFNT` [[probe:nfnt]], a family of the
  probe's own. ZTerm's font is all `NFNT`s: found so, its 9 is 11 pixels a
  line, its window 24 rows as the Mac's.
- [[measured]] A size the family has is used as it is. Otherwise: half the
  size, doubled, where the family has it (Times 20 from 10, though 12 is
  nearer; Monaco 18 from 9); else the nearest size, a tie to the larger
  (Monaco 10 from 9, Monaco 11 from 12, Times 11 from 12).
- [[measured]] A scaled font's metrics are its made size's times the ratio
  in 16.16, rounded to the nearest as `FixRatio` rounds, then a half
  rounded up: Chicago 10's descent, 3 x 10/12, is 2; Chicago 14's, 3 x
  14/12, is 4. All 81 families and sizes.
- [[measured]] Its widths are the made size's times that ratio, the
  fraction dropped: Chicago 9's `!`, 6 x 3/4, is 4. Every width of every
  scaled size but four, Geneva 16's 18-wide glyphs (16 on the Mac, 15 by
  that ratio).
- [[refused]] Widths as whole numbers, `w x asked / made`: wrong in 10
  sizes. A truncated ratio: wrong in 18.
- [[measured]] Text in a size the System has is each glyph drawn from the
  strike, `kernMax` and its offset from the pen, the pen moved by its
  advance: every pixel of all 18 such drawings, and of New York's.
- [[measured]] Text in a scaled size is drawn as `StdText` draws it (the
  Plus ROM, $408F26 to $409652): the line at the size made, in a buffer
  whose rectangle runs from the pen's h for the line's width (32 more in
  `srcOr`, `srcXor` and `srcBic`), and from the ascent above the baseline
  for the font's rectangle height; that rectangle mapped about the pen
  from the size made to the size asked, as `MapPt` ($40E596) maps it,
  rounding; and the buffer stretched into it as `CopyBits` stretches. The
  ratio is the Font Manager's, in 8.8, rounded (Geneva 11 from 12:
  235/256; Monaco 10 from 9: 284/256; Times 9 from 10: 230/256); the pen
  moves by the line's width times it, the fraction dropped -- not by the
  scaled widths added up (Chicago 9: 263, where they add to 254). Every
  pixel and pen of all 27 drawings agree.

- [[measured]] Text in `srcCopy` is drawn as `StdText` draws it, the line
  made in a buffer and copied whole: its box, the pen's start to its end
  and the ascent to the descent, the glyphs' white over what was there --
  the Alarm Clock draws each second's digits so over the last [corpus:
  `teachtext-da-alarm`]. In `srcOr`, `srcXor` and `srcBic` the glyphs'
  black alone. The box is the font's ascent and descent whatever the
  glyphs reach, plain or bold: Geneva 9, 12 and 14, Chicago, Times,
  Monaco, and New York (absent, drawn in Geneva) [[probe:textcopy]]. A
  line's box covers what the line above it left there: Geneva 14's `y`
  reaches three rows below its baseline and loses the fourth to the line
  15 below (`pair`). [[observed]] The Absynth manual's heading keeps
  that row on the Mac because its page is a picture, and `DrawPicture`
  starts the port in `srcOr`. The line under the heading is drawn with
  no white box, though the program left the port in `srcCopy` (see
  pictures).
- [[measured]] A family the System lacks -- New York (2) on the oracle's
  disk -- is drawn in Geneva, its metrics, widths and glyphs, every style
  [[probe:styles14]].

- [[measured]] `SetFScaleDisable` ($A834) puts 1 or nought in
  `FScaleDisable` ($A63) and -1 in `LastSpExtra` ($B4C), each call, so
  the width tables are made again [[probe:fscale]]. Color QuickDraw's
  $AA34 wraps to it on a Plus (Virtus VR). MacLoom's fonts are not yet
  scaled either way.

- [[measured]] `SetFractEnable` ($A814) sets `FractEnable` ($BF4) as
  `SetFScaleDisable` sets its flag, and `LastSpExtra` -1
  [[probe:fscale]].
- [[measured]] With `FractEnable` set, text moves by the family's `FOND`
  widths (4.12 ems) times the size made: the table for the style's bold
  and italic where the `FOND` has one (Times has all four), and the
  `FOND`'s property for each other style (outline 1/16 em). Each glyph is
  drawn where the pen rounds to -- bold smeared as ever, no wider; the
  pen and `StringWidth` end at the total with its fraction dropped (Times
  12 "ACTION Files": 71.65, 71), the underline at it rounded (72). A
  scaled size is laid out so at the size made, then stretched (Times 72
  from 12: the pen 426 on). Every pixel of Times 12 plain, bold, italic,
  both, underline and outline, and 24, 48 and 72 [[probe:glyphstate]].
- [[measured]] A scaled size in a style is the line styled at the size
  made, its extra that size's, then stretched: Times bold 48 is bold 12
  four times over, the pen 8 + 82 x 4 [[probe:glyphstate]] (MacLoom had
  drawn it plain).
- [[measured]] A picture's glyphState opcode ($002E) changes nothing a
  Plus draws: fractional widths in it or not, the text is as without it,
  and `FractEnable` as it was [[probe:glyphstate]]. ACTION Files sets
  `FractEnable` itself, by its low memory, and its manual's title is
  drawn in fractions [corpus: `actionfiles-action-files-manual`].

- [[measured]] `SpaceExtra(extra)` adds its 16.16 amount to every
  space: `TextWidth`, `StringWidth` and `CharWidth` sum the advances and
  the extras in 16.16 and drop the fraction toward minus infinity (Geneva
  12, "a b c d" with 0.5 is 41; -0.5, 38); `DrawText` puts each glyph at
  the sum before it rounded half up, and leaves the pen at the whole sum,
  its fraction dropped -- the same with bold and in Chicago
  [[probe:spaceextra]]. The Visual MSB tutorial justifies its lines so.

## The Script Manager

- [[measured]] `_ScriptUtil` on the Plus, Roman alone [[probe:scriptvars]]:
  `GetEnvirons` gives `smVersion` $0230, `smMunged` 2, `smEnabled` 1,
  `smFontForce` and `smIntlForce` $FF, `smSysRef` $8023, `smCharPortion`
  $199; `GetScript(smRoman, ...)` its version $0101, enabled $FF, the
  application font 3, flags 7, creator 'ZSYS'. `SetEnvirons` and
  `SetScript` keep what they are given, `smBadVerb` (-1) past verb 34, and
  `SetScript` of another script `smScriptNotInstalled` (-2). The four
  variables that are routines and handles in the Mac's memory MacLoom
  answers 0, a known gap.
- [[measured]] `Char2Pixel` gives an offset's edge in the port's font,
  `slop` spread over the text's spaces, `direction` passed over.
  `Pixel2Char` gives the edge nearer the pixel within its character (the
  character's left edge excluded, its right included; the left on a tie),
  `leftSide` true where that is the left edge; at or before 0, offset 0
  and false; past the end, the end and true [[probe:charpix]], Geneva and
  Monaco 9.

- [[measured]] `TruncString` ($8208FFE0) is not in this System's Script
  Manager: the string is left whole, the answer 0, the parameters popped
  [[probe:truncstr]]. Its selectors run from -28 to 14: one below -28 is
  answered so; one between, the System's own [read out: the dispatcher's
  bounds in the Script Manager's record, `$BA0` +86 and +88].
- [[measured]] `FMSwapFont` answers at `FOutError` ($998): no error, the
  strike's handle (the strike text is drawn in: Times 72 from 12, Geneva
  13 from 14, family 999 Geneva), then for each style bit the low-memory
  style table's ($9B6) additions -- bold 1 to `boldPixels` and 1 to
  `extra`, italic 8 to `italicPixels`, outline 1 and shadow 2 to
  `shadowPixels` and `extra`, condense -1 and extend 1 to `extra`;
  underlining's 1, 1, 1 -- the strike's own ascent, descent, widMax and
  leading, unscaled, the face, and numer over denom in 256ths, the size
  asked over the strike's (238/256 for 13 from 14; 1536 for 72 from 12).
  The size asked is the input's times its numer over denom: (2, 2) at 12
  gives Geneva 24 at 256. `JSwapFont` ($8E0) is the trap's address
  [[probe:swapfont]]. With `SetFScaleDisable(true)`, Geneva 13 came from
  12 unscaled (ascent 13, widMax 16) and Times 72 at numer 4 (ascent 14,
  descent 5, widMax 18) with Times 12's handle -- not yet understood, and
  not done. What a family's `FOND` gives a style here is not measured.
- [[read out]] The Font Manager reads the strike it swaps in -- an `NFNT`,
  else a `FONT` -- with `ROMMapInsert` and `TmpResLoad` set (the
  System's patch, $7FB6-$7FFC), and gives it a height table where
  `fontType`'s bit 0 says it has none ($832A): the handle grown by a word
  for each character from `firstChar` to two past `lastChar` (after the
  width table, if bit 1 says there is one), bit 0 set, each word the
  character's first row with ink (high byte) and how many rows on (low
  byte), nought for one with no columns. Columns are looked at in 32-bit
  windows; a window with no ink makes the word nought and ends the
  character. The Plus ROM's one font is Chicago 12, which has its table
  already (`fontType` $9001, its record at $41F28C); the rest are the
  System file's, read into the heap [observed: Disk Copy's Geneva 9 --
  2152 bytes in the System, 2594 in the Mac's heap, which MacLoom's now
  matches byte for byte].
- [[measured]] `InitDateCache` ($8204FFF8) answers noErr and fills its
  512 bytes: the clock's date as a `LongDateRec` at 2 (hour 0 to 23, then
  day of the week, day of the year, week of the year, pm), 1 January 1904
  as one at 30, and from 58 the days' and months' names (`INTL` 1) in
  capitals, then "PM" and "AM" (`INTL` 0's, " PM" and a nought, trimmed),
  a string in each 16 bytes; past 394 it is the Script Manager's own --
  addresses in the caller's stack among it -- and MacLoom leaves it
  [[probe:scriptsel]], the record read out by hand. Each reserved word but
  the last, nought; the bytes after a name, left. A record short of 512
  bytes is overrun, and nil writes low memory: the Mac hangs.

## Implementation

`crates/macloom-toolbox/src/quickdraw/font.rs` (the `FONT` resource and the
choice), `crates/macloom-toolbox/src/managers/text.rs` (the traps). Geneva
9's resource stops two bytes short of its table's end, and is read as if the
missing -1 were there. Known gaps: `fonts:widths`, `fonts:draw`.
