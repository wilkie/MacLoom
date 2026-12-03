---
kind: topic
name: The clock
probes: [timing, timemgr]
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

- [[measured]] `DateToSeconds` (`Date2Secs`, $A9C7) works by words, as
  the ROM's does ($4170CA): a day of 0, a month of 0, 13 or less than 0,
  an hour of 25 or 1200, a minute of 75, a year before 1904 each wrap
  rather than being put in range, and the day of the week is not read
  [[probe:date2secs]]. Japanese WordMaster calls it.

## The Time Manager

- [[measured]] `InsTime` ($A058) sets a task's `qType` 0, `InsXTime`
  ($A458) $4000; `PrimeTime` ($A05A) sets bit 15, active, and the task
  runs D0 ms later (or -D0 µs), a millisecond 7,833.6 cycles -- 17 ms is
  the tick after, 16 the same one [[probe:timemgr]]. Before its routine
  runs the active bit is cleared; A0 is the routine, A1 the task; an
  extended task's `tmWakeUp` is set, and primed again from its routine it
  keeps its period (19 runs of 50 ms in 60 ticks, either kind).
- [[measured]] `PrimeTime` of a task still active leaves it as it was (1000
  ms then 100 ms: it runs at 60 ticks). Installed and never primed, it
  never runs. `RmvTime` ($A059) sets `qType` 0 and, for a task still to
  run, leaves its time left in `tmCount` as -µs (-833 ms of 1000, 10 ticks
  on). Each answers D0 nought.
- [[measured]] Primed for 0 or 1 µs, whether the task has run by the
  instruction after `PrimeTime` is a race on the Mac: two recordings
  disagree. MacLoom runs it after that instruction.
- MacLoom keeps the primed tasks with the cycle each is due, ends its run
  slices there, and runs them as an interrupt would -- not while the guest
  masks interrupts, nor inside another task. Kagi's register programs
  (AutoCat, Amnesia, BeHierarchic) animate their cursor so: the same as
  the Mac's.

## Implementation

`devices.rs`: `TICK` (130,240 cycles) and `INTERRUPT` (1,390, charged at
each tick); the run loop (`mac.rs`) runs the core to the next tick by
cycles (`Cpu::run_to`). Not yet: the time the ROM's own routines take --
a trap MacLoom answers natively costs only the part's exception (34
cycles), so a program that leans on the Toolbox runs faster than on the
Mac. The disk's time is [[disk-time]]'s.
