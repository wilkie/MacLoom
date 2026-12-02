---
kind: topic
name: The clock
probes: [timing]
source: crates/macloom-toolbox/src/devices.rs
---

How fast the Plus runs, and so when everything a program does happens:
`Ticks`, `Time`, a timeline's input, and the screens the corpus compares
at a moment.

## Observed behaviour

- [[measured]] The oracle's Plus runs the 68000 at its own cycle counts,
  the MC68000 manual's, with no wait states to speak of: [[probe:timing]]
  times tight loops (NOP, register and memory moves, ADD and LSL, MULU,
  DIVU, JSR and RTS) by `Ticks`, and each comes to its cycle count at some
  130,000 cycles a tick -- 7.8336 MHz at the screen's 60.15 Hz.
- [[measured]] Each tick's interrupt takes some 1,390 cycles from the
  program: every loop runs about 1.07% slower than its cycles at 130,240 a
  tick, and that cost per tick fits all nine to the tick.
- [[measured]] The 68000's cycles are exact: MacLoom's core is held to
  SingleStepTests/m68000's per-test counts, all 317,500 tests in all 127
  files.

## Implementation

`devices.rs`: `TICK` (130,240 cycles) and `INTERRUPT` (1,390, charged at
each tick); the run loop (`mac.rs`) runs the core to the next tick by
cycles (`Cpu::run_to`). Not yet: the time the ROM's own routines take --
a trap MacLoom answers natively costs only the part's exception (34
cycles), so a program that leans on the Toolbox runs faster than on the
Mac; and the time disk access takes.
