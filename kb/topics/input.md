---
kind: topic
name: Input
probes: [input, events, shield]
source: crates/macloom-toolbox/src/devices.rs
---

The mouse, its button and the keyboard, and the events the System makes of
them.

## Observed behaviour

On a Mac Plus under System 6.0.8, [[probe:input]]: a timeline played on the
hardware -- two clicks, a drag, and keys: a, Return, Shift-a, Command-q, 1,
Space -- and every event `GetNextEvent` gave. 13 records, every one
agreeing.

- [[measured]] A button down posts `mouseDown`, up `mouseUp`, each where the
  mouse is as it changes: a drag's down where it began, its up where it
  ended. Their message is 0.
- [[measured]] A key down posts `keyDown`: its message the key's code times
  256 and its character -- a $0061, Return $240D, 1 $1231, Space $3120.
  Shift gives the shifted character ('A', $0041); Command leaves it as it is
  ('q', $0C71). No `keyUp`: `SysEvtMask` is $FFEF.
- [[measured]] A modifier key alone posts nothing; while it is down, its bit
  is in every event's modifiers (Shift $0200, Command $0100). `btnState`
  ($0080) is set while the button is up.
- [[measured]] `GetMouse` gives the mouse local to the port; `Button` the
  button's state.
- [[inferred]] Bits 4 to 6 of the modifiers ($0070) read set before any
  input (`events`: $00F0 throughout) and not from the first event once a
  timeline plays: a state of MAME's keyboard microcontroller, it seems,
  that the recorder's first input clears. MacLoom keeps them set until its
  first input.
- [[measured]] `ShieldCursor(rect, offsetPt)` takes the cursor level
  ($8D0) down one always, and the cursor off the screen (`CrsrVis`, $8CC,
  0) only where its 16-by-16 rect meets the rect less the point -- or its
  left is at 496 or past; else it stays drawn at -1, until a `HideCursor`
  takes it off; `ShowCursor` puts the level back [[probe:shield]]; the
  ROM's read out at $4082FE and $401DC8. The mouse moving while it is so
  is not measured.

## Implementation

`crates/macloom-toolbox/src/devices.rs`: a tick of `Ticks` every 130,240
of the 68000's cycles (`kb/topics/clock.md`), each tick playing the probe's
timeline as the recorder does. The key codes of a, q, Return, Space and 1 are
measured; Shift, Command, Option, Backspace and Tab are Inside
Macintosh's. Not yet: auto-key, Caps Lock, Option's characters (`KCHR`),
double-click timing, the cursor drawn.
