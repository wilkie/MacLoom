---
kind: topic
name: CopyBits
probes: [copybits, stretch, copymodes]
source: crates/macloom-toolbox/src/managers/quickdraw.rs
---

QuickDraw's bit transfer: how windows are updated, scrolled and drawn off
screen.

## Observed behaviour

On a Mac Plus under System 6.0.8, [[probe:copybits]] (29 records, all
agreeing) and [[probe:stretch]] (104 records, all agreeing):

- [[measured]] The eight source modes are what their names say, at any bit
  alignment of source and destination.
- [[measured]] Any mode is taken by its low four bits: 36 is `notSrcCopy`,
  64 `srcCopy`. The pattern modes (8 to 15) act as though the pattern were
  black, the source unread: `patCopy` and `patOr` set, `patXor` inverts,
  `patBic` and `notPatCopy` clear, the rest leave the destination
  [[probe:copymodes]], every mode 0 to 127.
- [[measured]] The destination is clipped to its bitmap and to `maskRgn`,
  and to the port's `visRgn` and `clipRgn` only where it is the current
  port's own bitmap: copied into another bitmap, the port's clip does not
  apply.
- [[measured]] A copy within one bitmap that overlaps itself comes out
  whole, moved down, up, left or right.
- [[measured]] The source is read by address: a source rectangle past its
  bitmap's bottom or right reads the memory after it (white, in the probe);
  one above or left of it reads white throughout -- the part over the real
  source too -- its start reckoned unsigned, far past memory.
- [[measured]] Stretching, in 16.16 with each ratio truncated: a stretched
  pixel takes the source pixel its centre falls in, `floor((d + ½)·src/dst)`;
  shrinking, every source pixel lands on one destination pixel and those
  that land together are OR'd (black wins) -- a column where its centre
  falls, `floor((s + ½)·dst/src)`, a row at `round(s·dst/src)`, a half down.
  Every height from 1 to 40, every width from 1 to 64 but one.
- [[read out]] Rows are stepped by an error term, not by centres
  (`StretchBits`, $40D2D2 to $40D3A8): it starts at minus half the source's
  height; each source row read adds the destination's height, further rows
  OR'd in while it is not above nought; the row made is written, and
  written again while taking away the source's height leaves it not below
  nought. It agrees with every `stretch` `rows` record, and with the
  stretched text of Chicago 18 and Monaco 10, where centres put a doubled
  row one off.
- [[read out]] The one: columns stretched to exactly half again (32 to
  48), a ratio of $AAAA, take a table of their own ($40D584, the table at
  $40D69E): each four source pixels make six, as 0, 1, 1, 2, 3, 3 -- the
  ties rounded up, where every other width whose ties fall exactly rounds
  them down. Its siblings, for ratios of 1/2, 1/4, 1/8, 1/16, 1/3 and 1/6,
  repeat each pixel evenly, as the general rule does. Rows have no such
  case [[probe:stretch]]. Bird Songs' stop icon, 32 drawn 48 wide, is the
  Mac's so.
- [[refused]] The same rules with exact ratios: 34 of 64 widths. Sampling
  every axis at the top-left: 2 of 7 `copybits` stretches. Drawing the map
  as one of QuickDraw's own lines: 3 of 64 widths.

## The bottleneck and masks

- [[documented]] `StdBits` is `CopyBits` into the current port's bits
  [Inside Macintosh I-198]. `CalcMask` makes the mask of what paint poured
  in from every edge cannot reach, `SeedFill` of where paint poured at a
  point spreads [IV-24]; paint spreads to the four neighbours -- not yet
  probed.

- [[measured]] `ScrollRect` ($A8EF) moves the pixels of its rectangle
  inside the port's `visRgn` and `clipRgn` by (dh, dv); what is moved
  past them is lost, nothing comes in from outside them, and what they
  leave is erased with the background pattern and given back as the
  update region -- empty for a move of nothing (`closescroll`, 8 of 8).

## Implementation

`copy_bits` and `stretch_map` in
`crates/macloom-toolbox/src/managers/quickdraw.rs`.
