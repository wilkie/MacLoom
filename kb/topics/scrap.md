---
kind: topic
name: The Scrap Manager
probes: [scrapinit]
source: crates/macloom-toolbox/src/managers/scrap.rs
---

The scrap, the desk scrap programs cut and paste through: its state in low
memory (`ScrapSize` $960, `ScrapHandle` $964, `ScrapCount` $968,
`ScrapState` $96A, `ScrapName` $96C).

## Observed behaviour

- [[measured]] Before any program has had a scrap -- a program started at
  boot -- all four are -1, the name "Clipboard File" [[probe:lowmem]]
  [[probe:scrapinit]].
- [[measured]] `InfoScrap` zeroes a scrap whose state is negative before it
  answers $960 (the ROM's $416DAC): the size 0, an empty handle, the count
  and the state 7 [[probe:scrapinit]].
- [[read out]] `ZeroScrap` ($416E8E) adds 8 to the count -- -1 becomes 7
  -- keeping it positive, and sets the size to 0. A state below nought gets a
  new empty handle; one above has its handle emptied; either way the state
  becomes the count. A state of nought, the scrap on the disk, has its
  file emptied, the state left.
- [[measured]] `LoadScrap` and `GetScrap` of an empty scrap in memory change
  nothing, `GetScrap` `noTypeErr` (-102). `UnloadScrap` disposes of the
  handle and sets the handle, count and state to nought; `ZeroScrap` then
  adds 8 to the count and leaves the state at nought [[probe:scrapinit]].
- [[observed]] ZMacs' Back2TheFolder Manager calls `InfoScrap` first thing
  and goes through `scrapHandle`'s master pointer; with the scrap left at
  -1 it met an address error.

## Implementation

The states as the ROM has them, without a scrap file: `UnloadScrap` drops
the contents, and `LoadScrap` from the disk gives a new handle of
`ScrapSize`'s bytes, its state 1. `PutScrap` and the file are to come.
