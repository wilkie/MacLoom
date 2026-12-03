---
kind: topic
name: The serial drivers
probes: [serialdrv, serialwrite]
source: crates/macloom-toolbox/src/managers/device.rs
---

The ROM's four serial drivers, `.AIn`, `.AOut`, `.BIn` and `.BOut`, as a
terminal program finds them on the oracle's Plus: nothing on either port.

## Observed behaviour

- [[measured]] `Open` by name, case aside, gives `.AIn` -6, `.AOut` -7,
  `.BIn` -8, `.BOut` -9, `noErr`, as often as asked; a name no driver has
  (`.CIn`) `fnfErr` (-43). They are the units 5 to 8, in the unit table
  from the start, their DCEs in the ROM [[probe:serialdrv]].
- [[measured]] `Control`: `SerReset` (8), `SerSetBuf` (9), `SerHShake`
  (10), `SerClrBrk` (12), the extended handshake (14) and 22, which ends
  an XOFF, are `noErr`; a csCode the driver has not `controlErr` (-17) --
  99, and ZTerm's 19014 [[probe:serialdrv]] [[probe:serialwrite]]. After
  `SerSetBrk` (11) on `.AOut` the Mac goes no further.
- [[read out]] The driver's control routine ($41BA4C) takes `KillIO`'s 1
  and csCodes 8 to 27 by a table, the rest -17. `SerSetBaud` (13) divides
  by its rate: 0 is a division by zero.
- [[measured]] `Status`: `SerGetBuf` (2) no bytes waiting, `SerStatus` (8)
  no errors, holds or pending reads, both `noErr`, their answers nought; a
  csCode the driver has not (99) `statusErr` (-18).
- [[measured]] `Close` is `noErr`, and again on a closed driver; a `Status`
  of a closed one `notOpenErr` (-28).
- [[read out]] The input drivers' status routine ($41BA06) has only 2 and
  8, the rest -18; `Status` csCode 1 is the Device Manager's own, the
  driver's DCE handle (`noErr`, $14B0 on the probe's Mac) -- not probed
  here.
- [[measured]] `Write` to `.AOut`, set as ZTerm sets it (1200 baud, XON/
  XOFF), is `noErr`, every byte written. A byte waits for the one before it
  to be sent and the call's own path, then goes out as the call returns:
  1 to 200 bytes a call each take 0, 0, 1, 1, 4, 20 and 104 ticks, about
  0.52 of a tick a byte -- its ten bits at the SCC's 1195 baud (3.672 MHz /
  32 / 96) and some 2,500 cycles more [[probe:serialwrite]].
- [[measured]] At 9600 or 57600 baud the oracle's port takes two bytes and
  no more: a third written never comes back. Real hardware would send
  them; MAME's SCC is the likelier cause.
- [[observed]] ZTerm opens the modem port, sets it, writes "ATE1 V1" a byte
  at a time, and asks how many bytes wait over a hundred thousand times in
  its first minute; its window is the Mac's but for its clock and its size
  field.

## Implementation

- MacLoom keeps which of the four are open, each port's configuration and
  when its last byte is sent, and answers the calls above; writes pass the
  time they take. `SerSetBrk` stops it as a hang; `SerSetBaud`, the other
  csCodes in the driver's table, reads, and writes to an input driver or a
  closed one stop it by name.
