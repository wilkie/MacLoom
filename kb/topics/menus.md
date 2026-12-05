---
kind: topic
name: Menus
probes: [menus]
source: crates/macloom-toolbox/src/managers/menu.rs
---

Menus made from item strings, the menu bar, keyboard equivalents, and menus
as the System's definition procedures size and draw them.

## Observed behaviour

On a Mac Plus under System 6.0.8, [[probe:menus]]: an Apple menu with the
desk accessories, File, Edit and Style menus with every metacharacter; the
bar drawn, highlighted and after `MenuKey`; each menu's record; the menu
list; `MenuKey` of six characters; each menu drawn by its `MDEF` as
`MenuSelect` would. 21 records, every one agreeing.

- [[measured]] `AppendMenu`: items split at `;` or return; `^` and a digit
  the icon (less '0'), `!` and a character the mark, `<` and B, I, U, O or
  S the style, `/` and a character the key, `(` disabled.
- [[measured]] `NewMenu` and `AppendMenu` leave the size unknown, -1;
  `AppendResMenu` sizes the menu by its `MDEF`.
- [[measured]] `AppendResMenu('DRVR')`: every desk accessory -- names not
  beginning `.` or `%` -- sorted by name, each name as it is, the leading
  null byte kept.
- [[measured]] `MenuKey` takes either case, skips disabled items and
  menus, highlights the menu it finds; a style (`<B`) is not a key.
- [[read out]] System 6.0.8's `InitWindows` calls `InitMenus` ($ABC0 in
  the Mac's RAM): the menu list, 12 bytes cleared but `lastRight` 10, is
  made then. A later `InitMenus` -- the program's -- finds it there and
  only finds the `MBDF` again and puts the bar's resource ID back to
  nought ($11AFE) [[probe:compact]].
- [[read out]] The bar is drawn by the System's `MBDF` 0, run as guest
  code: its messages are 0 draw, 1 hit, 2 calc, 3 init, 4 dispose, 5
  hilite (state in the high word, the menu's offset in the list in the
  low), 6 height, 7 save, 8 restore, 9 rect, 10 save alternate, 11 reset
  alternate, 12 menu region, 13. It makes its own data at init only where
  `MBSaveLoc` ($B5C) is -1. It puts the clip back with QuickDraw's private
  `wideOpen` region, 130 bytes below `thePort`, which `InitGraf` must make.
- [[read out]] It highlights a title in colour: `BackColor(blackColor)`,
  `ForeColor(whiteColor)`, `EraseRect` and `DrawString`. On a 1-bit screen
  a colour is black but for `whiteColor`, and drawing honours the port's
  colours (`kb/topics/drawing.md`). It saves the bits under a menu in a
  handle, and branches on `NewHandle`'s result at once: the OS trap
  dispatcher returns by way of `TST.W D0`.
- [[measured]] The `MDEF` places items from `TopMenuItem` ($A0A), -1
  after the `Init` calls, as `AtMenuBottom` is; a menu drawn before any
  `MenuSelect` is drawn from there, its scroll arrow showing.

- [[measured]] `DelMenuItem` ($A952) takes the item out where there is
  one and sets the menu's width and height to -1. The enable flags move
  down a bit above the item's whatever the item is, the top bit kept:
  deleting item 0 takes the menu's own bit, and an item past the last
  leaves the flags as they were [[probe:delmenu]].

- [[measured]] `GetItemStyle` ($A941) writes a word, the style in its low
  byte and nought in its high; for an item the menu does not have, only
  the high byte is cleared, the low left as it was [[probe:itemstyle]].
  The Analytica installer calls it.

## MenuSelect

On the same System, [[probe:menuselect]]: seven gestures played on the
hardware (`kb/topics/input.md`) -- an item chosen, a disabled item, a press
and release on a title, a drag across to another menu, a press past the
titles, a style item, a release outside -- each `MenuSelect`'s answer and
the bar after it, and the whole screen after two. 32 records with
`FindWindow`'s, every one agreeing.

- [[measured]] Let go on an enabled item: the menu's ID times 65536 and the
  item (File's Open, $00810002); the title stays highlighted until
  `HiliteMenu(0)`. On a disabled item, on the title, outside the menu, or
  past the titles: 0, and the title not highlighted.
- [[measured]] Dragged from one title to another, the first menu is put
  away and the second pulled down; the bits under every menu come back
  exactly.
- [[read out]] The `MBDF`'s messages beyond drawing: 1 hit -- a title's
  offset in the menu list, an open menu's, 0 in the bar off the titles, -1
  elsewhere; 7 save the bits under a menu and draw its frame; 8 put the
  last saved back; 9 a menu's rect. The `MDEF`'s 1 (choose) highlights the
  enabled item under the mouse, or none.
- [[measured]] `MenuSelect` calls the `MDEF` clipped to the menu's rect:
  a separator's dotted line stops inside the frame [corpus:
  `teachtext-menu`, the line's last pixel black on the Mac].
- [[inferred]] `MenuSelect` sets `TopMenuItem` and `AtMenuBottom` to the
  menu's top and bottom before the `MDEF` draws it (the menus agree; the
  `menus` probe's, drawn without it, show its scroll arrow).
- [[read out]] `NewMenu` (the System's, $1282E) and `GetMenu` (the
  ROM's, $415FF2) ask for the `MDEF` with `ROMMapInsert` set, but the
  System's `ROv#` 117 -- the ROM resources it overrides on ROM version
  $75, the Plus's: `DRVR` 2, `MBDF` 0 and `MDEF` 0 -- makes `MDEF` 0 the
  System file's, read into the heap [observed: Disk Copy's heap on the
  Mac, the System's 3602-byte `MDEF` 0 in it].

## Implementation

`crates/macloom-toolbox/src/managers/menu.rs`. `MenuSelect` is MacLoom's
loop over the System's `MBDF` and `MDEF`, a tick passing each pass.
`InsMenuItem` puts items, read as `AppendMenu` reads them, after an item,
moving the enable flags of those after along [documented: Inside
Macintosh IV-55]. `GetItemCmd` and `SetItemCmd` read and write an item's
command character. Not
yet: hierarchical menus, scrolling long menus, `FlashMenuBar`, colour
tables.
