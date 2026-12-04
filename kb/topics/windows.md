---
kind: topic
name: Windows
probes: [windows, growactive, saveold, clipabove, paintbehind, calcvis, moveorigin, selecthidden, wmgrpen]
source: crates/macloom-toolbox/src/managers/window.rs
---

The desktop, the window list, and windows drawn by the System's own window
definition procedures run as guest code.

## Observed behaviour

On a Mac Plus under System 6.0.8, [[probe:windows]]: the whole screen after
the `Init` calls; a window of each kind -- document (0), dialog box (1),
plain box (2), alternate box (3), document without grow box (4), with zoom
box (8), rounded (16) -- with a title and a close box, and the screen after
each is disposed of; two document windows overlapping, before and after
`SelectWindow` of the one behind. 21 screens and 22 records of regions and
ports, every one agreeing.

- [[measured]] The desktop: the screen a rectangle rounded 16 by 16, black
  outside it; the menu bar its top 20 rows, white, the last row black; the
  rest filled with the System's `PAT` 16, aligned to the screen.
- [[read out]] `WDEF` 0 sizes its frame from `GetFontInfo` of the Window
  Manager's port: the title bar is ascent + descent + 4, made odd, and no
  less than 19. It insets the frame by the ROM's low-memory constants
  `OneOne` ($A02) and `MinusOne` ($A06), so they must hold $00010001 and
  -1 [measured: `lowmem`] -- with nought there every structure region came
  out a pixel short.
- [[read out]] QuickDraw keeps a private pattern alignment, a Point 168
  bytes below `thePort`: patterns start there, not at (0, 0). `WDEF` 0 sets
  it to its title bar's corner, mod 8, to fill the stripes, and clears it
  after. Every title bar agrees with it.
- [[measured]] Regions are global. A window's structure is its content
  grown by a pixel, and its drop shadow a pixel more right and down; its
  update region, its content, as nothing has drawn it yet; its visible
  region, in its own coordinates, its content less the windows in front.
- [[measured]] `hilited`: 1 for a window `NewWindow` makes the front one;
  $FF after `SelectWindow`. `visible` and `goAwayFlag` are $FF.
- [[measured]] `titleWidth` is the title's width in the system font.
- [[measured]] A window disposed of leaves the desktop as it was, every
  pixel.
- [[measured]] Activation and update events as windows come and go:
  `kb/topics/events.md`.
- [[measured]] [[probe:wincalls]], two windows taken through the calls a
  program makes beyond `NewWindow`, 64 records, every one agreeing:
  - a window made invisible has empty structure and content regions until
    `ShowWindow`, which makes them and sets `visible` to 1 (`NewWindow` makes
    it $FF); `HideWindow` empties them again, keeping the update region;
  - `SizeWindow` and `MoveWindow` draw only what is new: the update region
    moves with the window, the bits of the content that showed are copied
    to the new place, only what was not in view is erased and added to the
    update region, and what the window left is repainted -- so a line drawn
    in the content stays where it is;
  - `MoveWindow`'s `front` brings the window forward and activates it, as
    `SelectWindow` does, but leaves `hilited` 1, not $FF;
  - `SetWTitle` measures the title anew; `DrawGrowIcon` draws through the
    `WDEF` (message 6).
- [[measured]] Every Boolean argument is its word's high byte: the low byte
  is whatever the caller's `MOVE.B` left, and a `false` read as the whole
  word kept an invisible window visible.
- [[measured]] `FindWindow` [[probe:menuselect]]: the menu bar above
  `MBarHeight`; a window's part by its `WDEF`'s `wHit`, given back two
  more (content 3, drag 4 -- the frame's corner too -- grow 5, go-away 6);
  the drop shadow's corner is the desk (0), no window.

- [[read out]] `ZoomWindow` ($A83A, the ROM's $411B18) takes the
  rectangle from the `WStateData` in `dataHandle`: the user state for
  `inZoomIn` (7), else the standard state, 8 bytes on. It moves the window
  there, makes it that size, selects it if `front`, and then `InvalRect`s
  its port rectangle -- in the current port, whichever that is. A
  program zooming one window with another's port current puts the first's
  rectangle in the second's update region [[probe:zoomwin]]. A plain
  document window's `dataHandle` is nil.

- [[read out]] `InitWindows` (the ROM's, which the System's patch goes on
  to) ends with `ShowCursor`, after drawing the desktop: a cursor hidden
  as the boot or the last program left it is up again ($411616): -1 at a
  launch to 0 [[probe:crsrlaunch]]. A program that quits at once, before
  `InitWindows`, leaves it hidden.

- [[read out]] `SizeWindow` with a width and height other than nought
  adds the window's port rectangle in by words, so an odd window pointer
  is the 68000's address error ($411ADA). Color QuickDraw's `CTab2Palette`
  ($AB1D) wraps to it on a Plus: Adventure Island and Country House call
  it with a palette's handle and stop there, as on the Mac.

- [[measured]] `InitWindows` leaves `CurActivate` ($A64) and
  `CurDeactive` ($A68) as they were: nought for a program launched first
  [[probe:fscale]], read out at $41157C.

- [[read out]] `NewWindow` with a procID whose `WDEF` there is none of
  takes `WDEF` 0, the variation kept ($4116C4): Action Files' order form
  asks for `WDEF` 128.

## A new window's port

- [[measured]] Its text is in the application font, family 1 -- Geneva,
  by `ApFontID` ($984, 3) -- not `OpenPort`'s system font [probe:
  `testyle`: `TEStylNew` in a new window keeps font 1, and its text
  measures as Geneva 12's].

- [[measured]] `NewWindow`'s storage loses its high byte: given a pointer
  with its top bit set (a locked handle's block, the flags left on), the
  window, `WindowList` and `CurActivate` are the plain address, so the
  window's activate event comes when the one in front goes -- a negative
  `CurActivate` is one already reported [[probe:growactive]] `flagged`;
  Apple Personal Diagnostics' guide draws its grow icon on that event.
- [[measured]] An activate or deactivate taken by `GetNextEvent` is spent
  by its high bit: `CurActivate` and `CurDeactive` keep the window's
  address, $80 above it [[probe:growactive]]; a window disposed of that
  is in either is spent so too (the ROM's, $41175C). HyperCard reads the
  window back from them, the bit cleared -- all ones there made it
  $7FFFFFFF, an address error (Beyond Cyberpunk).

## Dragging and closing

Grounded by the corpus (the Calculator, from TeachText) and
[[probe:wmglobals]]:

- [[measured]] `DragWindow` follows the mouse with the window's outline --
  its structure region less itself inset by one, as `FrameRgn` draws it --
  XOR'd in gray over the whole desktop, windows and all; let go, the window
  is moved there [corpus: `teachtext-calculator-dragging`, the outline
  held; `teachtext-calculator-drag`, let go: the same every pixel].
- [[measured]] That gray is `DragGrayRgn`'s own: its dots where x + y is
  odd on the screen, the other phase from `qd.gray`. `DragPattern` ($A34)
  is black after `InitWindows` -- `DragTheRgn`'s pattern, not this one's
  [probe: `wmglobals`]; `DeskPattern` is gray, `AA 55`.
- [[measured]] The close box pressed and let go in it: `TrackGoAway` true,
  the desk accessory closed, the window behind active again [corpus:
  `teachtext-calculator-close`].
- [[documented]] `DragGrayRgn`'s limit and slop rectangles and axis, and
  the Command key keeping a dragged window where it is in the list: Inside
  Macintosh I-289, I-294; not yet probed.

- [[measured]] `CloseWindow` ($A92D) is `DisposeWindow` with the record
  left in the caller's memory: the window behind comes to the front, its
  port's fields as they were (`closescroll` `close`).

## The low-level calls

- [[measured]] `InitWindows` leaves the Window Manager port clipped to
  the desktop (`GrayRgn`'s shape, rows 20 down) and its pen at the menu
  bar's line's end, (19, 512); `InitMenus` keeps both. `DrawMenuBar` of a
  bar with menus opens the clip wide, the pen at its last title's end;
  a window drawn leaves the clip the screen [[probe:wmgrpen]].
  Application Monitor calls Color QuickDraw's `NewPalette` ($AA91), which
  on a Plus is `LineTo` (the number masked to nine bits): from that pen,
  in that clip, it draws nothing.
- [[measured]] `SelectWindow` takes as the active window the first
  visible one (`FrontWindow`), not the list's first: it brings the window
  to the front of the list, before any invisible one -- even an invisible
  window it is given, which it highlights all the same; unhighlights the
  one active before and makes it `CurDeactive`, unless a deactivate not
  yet taken waits there; and makes the window `CurActivate`, but not when
  it was the active one already. `ShowWindow` of a window no visible one
  is in front of selects it first, so it goes before the invisible ones
  [[probe:selecthidden]] (the Plus ROM's $411BF4 and $411812 read so).
  Animation Toolkit keeps an invisible window in front of the rest; its
  first shown window was left highlighted beside the one it selected.
- [[measured]] `MoveWindow(w, h, v)` puts the port rectangle's top left
  at (h, v), global, wherever `SetOrigin` left the origin: `portBits.bounds`
  is the rectangle's top left less the place. A hidden window's regions,
  empty, are offset all the same -- their boxes move [[probe:moveorigin]].
  `SizeWindow` keeps the place. MacLoom once put the origin there, and
  Apple Personal Diagnostics' window, its origin scrolled, went off the
  screen.
- [[measured]] `SaveOld` keeps copies of a window's structure and
  content regions at `OldStructure` ($9E6) and `OldContent` ($9EA);
  `DrawNew(window, update)` paints where they differ from the window's
  now (where they were, the window hidden): the window, its content added
  to its update region only if `update`, then the windows behind and the
  desktop, then the visible regions; the copies disposed of, the globals
  left [[probe:saveold]], every pixel; the ROM's read out, $41140E.
- [[measured]] `ClipAbove(window)` holds the Window Manager port's clip,
  as it is, to the desktop, less the shown windows in front of the window
  (nil: all of them) [[probe:clipabove]]. HyperCard (Avid Cataloger's)
  calls these three.
- [[measured]] `PaintOne(window, clobbered)` draws the window's frame and
  erases its content where the global region meets what of it shows, the
  content added to its update region if `SaveUpdate` ($9DA) is set; nil,
  the desktop. `PaintBehind(start, clobbered)` does so for that window
  and each behind it, then the desktop [[probe:paintbehind]].
  `InitWindows` sets `SaveUpdate` and `PaintWhite` ($9DC), one long of
  ones copied from `MinusOne` (the ROM's, $41158E).
- [[measured]] `CalcVis(window)` works out the one window's visible region;
  `CalcVisBehind(start, clobbered)` that window's always, and each behind
  it whose structure meets the region [[probe:calcvis]]. A Director
  projector (Apple Personal Diagnostics' demo) calls these four.

## Implementation

`crates/macloom-toolbox/src/managers/window.rs`. A definition procedure is
called by `Mac::call_guest`: its arguments pushed as Pascal pushes them, its
return address an F-line word in MacLoom's ROM where the run loop stops.
The `WDEF` draws in the Window Manager's port, clipped to what of the window
shows. `DragGrayRgn`, `DragWindow` and `TrackGoAway` follow the mouse
tick by tick, as `TrackControl` does. `ShowHide` shows or hides a window
as they do, no highlighting changed and none activated [documented:
Inside Macintosh I-285]. Not yet: update events, `BeginUpdate`, growing,
`ShowWindow` and `HideWindow`, the window's controls and picture, the
`WDEF`s' hit testing (`wHit`), and Color QuickDraw's auxiliary windows --
the `WDEF` skips them when `ROM85` says there is no Color QuickDraw.
