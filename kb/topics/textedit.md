---
kind: topic
name: TextEdit
probes: [textbox, tebreaks, tehook, tecontin, tesetstyle, tesize]
source: crates/macloom-toolbox/src/managers/textedit.rs
---

How TextEdit breaks text into lines, justifies them, and draws them -- in
TE records and in `TextBox`, the static text of every dialog. TextEdit is
ROM code, with no definition procedure to run as guest code, so its rules
are MacLoom's own, fitted to the oracle's numbers.

## Observed behaviour

On a Mac Plus under System 6.0.8. [[probe:tebreaks]]: a TE record's line
starts for nine texts at every width from 16 to 216, two apart, in
Chicago 12 and Geneva 9 -- 1818 break lists, every one agreeing.
[[probe:textbox]]: `TextBox` of eight texts at three widths and three
justifications, in both fonts, every pixel -- 144 records, every one
agreeing.

Line breaking [measured: `tebreaks`]:

- A letter stays on the line while its middle is left of `width - 1`:
  the edge is found as a click is (pixel to character), not by where the
  letter ends. "brown" (42) stays whole in 40, its n's middle at 38; "He"
  breaks before the l in 18, its middle at 18.
- A space, a return or the end of the text stays while its left edge is
  inside the width. A run of spaces hangs, however far, once its first
  space stays; the end of the text past hanging spaces is not measured. A
  return that stays ends its line.
- What does not stay begins the next line: a letter from the start of its
  word; a space, return or the end from the start of the word before it.
  If that word began the line, the line breaks where it stopped instead --
  so a line can begin with spaces (" fox ", " over "), or be a lone space,
  or a lone return.

The record [measured: `tebreaks` `record`]: `lineHeight` is ascent,
descent and leading; `fontAscent` the ascent; `txFont`, `txFace`,
`txMode` and `txSize` the port's; `just`, `active` and `crOnly` 0;
`TESetText` puts the selection at the text's end. `lineStarts` holds each
line's start and then the text's length.

Drawing [measured: `textbox`]:

- The whole box is erased; nothing is drawn outside it.
- The first baseline is the box's top plus the font's ascent; each line
  after is a line height lower.
- Left justified, the pen starts a pixel inside the box. Centred, at
  `left + floor((width - w + 1) / 2)` -- left of the box for a line wider
  than it -- counting trailing spaces. Right justified, at `right - w`,
  leaving trailing spaces out but for a text of one line that does not pass
  the edge (that a multi-line text's last line leaves them out rests on one
  case, "s     " in 40).
- A return is not drawn.
- [[refused]] A slack of 2 pixels past the width, fitted to pictures
  before the numbers came: right for "brown" in 40 and "...doci" in 200,
  wrong for "He" in 18; break by a letter's end, its left edge, or its
  middle against the width itself: each worse.

TE records drawn [measured: [[probe:tedisplay]], 22 records, every one
agreeing]:

- `TEUpdate` draws the lines in the rect, as `TextBox` does, erasing
  nothing.
- `TEActivate` highlights a selection; an empty one's caret waits for
  `TEIdle` to blink it on. `TESetSelect` and `TEKey` show the caret at
  once; `TEDeactivate` takes the highlight or caret away.
- The caret is a line a pixel wide and a line high, one left of the pen at
  its offset; a selection's edges are at the pen, but a selection that
  begins a line starts at the destRect's left, and one that runs past a
  line's end reaches its right. Centred or right-justified lines move the
  pen, and the caret and highlight with it.
- `TEKey` replaces the selection (Backspace takes it, or the character
  before the caret); `TEDelete` takes the selection; `TEInsert` puts text
  before it. The lines are worked out again and drawn again from the line
  changed down.

- [[measured]] `TECalText` takes the text's length from its handle: a
  program may fill `hText` itself and call it -- TeachText reads a document
  so, and never writes `teLength` [corpus: `teachtext-notes`].
- [[measured]] `TENew` makes the record 104 bytes, room for four line
  starts. Each recalculation splices the new line starts in with `Munger`,
  so the record grows or shrinks by a word a line (`nLines` 0 to 60 and
  back: 104 + 2 x nLines). An empty text splices nothing, and the record
  keeps its size: 106 after one line goes to none, then 112 for three
  lines. With eight or more starts to spare, the record shrinks to fit,
  104 + 2 x nLines (the System's TextEdit, $FD82-$FDC0)
  [[probe:tesize]].

- [[measured]] TextEdit's hooks `TEDoText` ($A70) and `TERecal` ($A74)
  are -1 from the boot until `TEInit` sets them -- the ROM's code in the
  System heap -- and a launch leaves them [measured: `lowmem`,
  `altscreen`]. Without `TEInit`, `TextBox` returns through `TERecal` to
  $FFFFFFFF, and the Mac shows the address error's alert [observed:
  Vanlandingham; the ROM's saved frame at $3FFCCC, an `RTS`'s]. MacLoom's
  `TEInit` points them at an F-line word of its own, which stops MacLoom
  should a program call one; `TextBox` with an odd hook gives system
  error 2. The other routines' use of the hooks is not yet measured.

## Styled TextEdit

[[probe:testyle]] -- 70 records, 66 agreed:

- [[measured]] `TEStylNew` makes the record `TENew` would, then styled:
  `lineHeight`, `fontAscent` and `txSize` -1, the style handle in
  `txFont`'s long. Its `TEStyleRec`: one run (0, style 0) and the end run
  at the length plus one (index -1); one style, the port's font, face and
  size, with its height and ascent, count 1.
- [[measured]] `TESetText` makes the text one run, to its length plus one.
  `TEStylInsert` with a style scrap adds the scrap's first style as given
  -- height and ascent 0 and all -- or finds an equal one, and splits the
  run it falls in (0:0, 2:1, 5:0, end 58); without one, it is `TEInsert`.
- [[measured]] `TEGetHeight`: the line height times the lines from start
  to end, either way about, held to 1 .. `nLines` ((0, 0) one line).
  `TEGetPoint`: the character's left edge, the bottom of its line; past
  the end, the end of the last line. On a plain record and a styled one
  alike.
- [[measured]] A styled record is laid out run by run: each run's text
  measured and drawn in its own style, each line as tall as the tallest
  style on it (all 36 `testyle` `point` records; Big Race USA's patcher,
  three styles from its `styl` scrap, the same as the Mac every pixel).
  `TEStylInsert` applies every style of its scrap, each from its start.
- [[measured]] `TECalText` takes the length from the text's handle, then
  the lines [[probe:dlgte]]. The highlight and the text are clipped to the
  view (the Labyrinth readme's last line, cut at its view on the Mac).
  `TEAutoView` is answered; MacLoom's records do not yet scroll by
  themselves.
- [[measured]] `TEContinuousStyle(VAR mode, VAR aStyle, hTE)` fills the
  whole style from the selection's first character, whatever the mode,
  its face the bits every character shares; each of the mode's bits (1
  font, 2 face, 4 size, 8 colour) is cleared where the characters differ,
  the face's kept while they share a bit (bold and bold italic); at an
  insertion point, the character before it, the first at 0; true if no
  bit asked was cleared. `TEGetStyle(offset, ...)` gives the style of the
  run the offset is in, held to the first and last characters, and that
  style's line height and ascent [[probe:tecontin]]. Apple Personal
  Diagnostics calls both.
- [[measured]] `TESetStyle(mode, newStyle, redraw, hTE)`: `doFace` adds
  the face to each character's (bold on bold italic leaves bold italic),
  plain makes them plain; with `doToggle` it takes the face away only
  where every character in the selection has it, else adds it; `addSize`
  adds the size. The runs are split at the selection's ends; each run in
  it takes its new style -- an equal one in the table, else the first
  slot no run uses, else a new one at the end -- its old style's count
  taken down first, so a style left unused stays in the table, count 0,
  until reused. Each new style's height and ascent are its font's (Geneva
  21, scaled, 25 and 21). With no selection the null style's scrap -- of
  no styles from `TEStylNew` -- is made the one style, from the character
  before. A plain record is left as it is [[probe:tesetstyle]]. Zip-It's
  documents call it.

## Hooks

- [[measured]] Each record, plain or styled, has a 28-byte handle in the
  application heap at recalBack (66): its EOL, draw, width and hit test
  hooks, two longs of nought, and one more hook. `TECustomHook` (selector
  12) puts a hook in and gives back the one it replaces
  [[probe:tehook]] `hooks`.
- [[measured]] The draw hook draws each line's text in TextEdit's place:
  A0 the text's address there, D0 nought, D1 its length with the line's
  return, A3 the record, A4 its handle, the pen on the baseline at its
  start, the port in the record's font. A hook that does nothing leaves
  the lines erased and blank -- HyperCard's (Avid Cataloger's, Beyond
  Cyberpunk's), which draws its fields' text itself [[probe:tehook]]
  `draw`.
- [[measured]] `TEInsert` redraws from the character before the
  insertion to that line's end, then the lines below whose breaks
  changed, up to the first that starts where one did before (shifted by
  the insertion); the rest are neither erased nor drawn
  [[probe:tehook]] `insert`. The same for typing and deleting is
  inferred.
- A program's EOL, width or hit test hook stops MacLoom by name where
  TextEdit would use it: MacLoom does that work itself.

## Implementation

`Mac::lines`, `text_box`, `te_new`, `te_set_text`, `te_cal_text` and
`te_dispose` in `crates/macloom-toolbox/src/managers/textedit.rs`. Not
yet: drawing a TE record (`TEUpdate`), the selection and caret, `TEKey`,
`TEClick`, scrolling, the word-break hook.
