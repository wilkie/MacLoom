---
kind: topic
name: SANE
probes: [sane, decstr, elems]
source: crates/macloom-sane/src/lib.rs
---

The Standard Apple Numerics Environment: IEEE 754 arithmetic in the 80-bit
extended format, called by `_FP68K` (`_Pack4`). A Mac Plus keeps it in ROM,
not in the System file, so MacLoom has its own (`macloom-sane`, and
`managers/sane.rs` for the trap). Its interface is Apple's `SANEMacs.a`:
operands' addresses pushed source first, destination on top, then the
opcode -- operation in bits 0-4, operand format in bits 11-13.

## Observed behaviour

[[probe:sane]]: every operation on a grid of 20 values (zeros, ±1, 0.1,
pi, the largest and least numbers, infinities, NaNs, a denormal, an
unnormal), in each rounding direction and precision, conversions from and
to every format, binary to decimal in both styles and back -- 6118
records; 6092 agree, the rest a known gap (below).

- [[measured]] The environment word: rounding direction in bits 13-14,
  exception flags 8-12 (invalid, underflow, overflow, divide-by-zero,
  inexact), bit 7 set where the last rounding went away from zero (an
  overflow leaves it as the significand's rounding set it), precision in
  bits 5-6, halts 0-4.
- [[measured]] SANE's extended format reads an exponent field of 0 as
  2^-16383 -- one less than a field of 1, unlike the 68881's -- so the
  least normal number is 2^-16383, the least denormal 2^-16446, and 1 / the
  largest number is `0000 4000...` without underflow.
- [[measured]] Precision control is a whole format: in double precision a
  result has double's significand *and* exponent range and denormals (the
  largest added to itself, rounding down: the largest double; a tiny
  product rounding up: 2^-1074), kept in the extended format.
- [[measured]] Invalid operations give a quiet NaN with SANE's code in the
  significand's second byte (sqrt 1, add 2, div 4, mul 8, rem 9, a decimal
  `N` with none 21), signed as the result would have been (the source's
  sign for add and sub, the destination's for rem). Of two NaNs, the larger
  code wins. A signaling NaN is quieted and raises invalid.
- [[measured]] The condition codes: a compare's answer (less X N C, equal
  Z, greater none, unordered V); every other operation a constant of its
  own (most 00, `neg` Z, `abs` N V, `cpysgn` X N Z V, `getenv` X Z).
  Registers are kept, but `rem` puts the quotient's low seven bits, signed,
  in D0 (untouched where an operand was a NaN).
- [[measured]] `next` and `cpysgn` change the *source*: `next` steps it
  toward the destination; `cpysgn` gives it the destination's sign.
  Stepping down, where the integer bit clears with an exponent to spare,
  the exponent drops and the bit is set again -- for an unnormal
  (`4000 4000...`), `3FFF BFFF...`.
- [[measured]] To comp, a quiet NaN is comp's NaN (`8000...`) quietly; a
  signaling one, invalid. Out of an integer format's range: invalid, the
  least value.
- [[measured]] Binary to decimal (`b2d`) is exactly rounded: floating
  style 1 to 19 digits, fixed style `?` past 19. Its flags are as though it
  scaled by 10^m in extended -- 10^m inexact from m = 28, dividing for a
  negative m (-1e10 to -2 places is exact) -- and a value too small to
  scale (10^m overflowing) comes out as a 1 and noughts at 10^-4932.
  Zeros, infinities and NaNs leave the record's `exp` alone.
- [[measured]] Decimal to binary (`d2b`) reads 19 digits at most; a
  significand beginning `0` is zero; `I` infinite; `N` and hex digits a
  NaN. To double, it rounds to extended first, then to double.
- [[read out]] Decimal to binary's scaling, from `PACK 4` ($41ECCC): the
  digits' integer times or over 10^|exp|, rounded toward zero; 10^|exp|
  (held to 5000) built from nine stored powers (14, 27, 55, 108, 206, 412,
  824, 1648, 3296: each the nearest extended, with a word saying whether
  it lies above or below the true power), the largest that fit first, then
  an exact 10^0..10^14 -- multiplied in a direction chosen so the final
  result errs the way the caller's rounding wants (to nearest, to
  nearest), a stored power stepped a unit the right way under directed
  rounding. Then, where anything was inexact: to nearest, the last bit set
  (the conversion to a narrower format is then right); upward or
  downward, half a unit added in the caller's direction. All 88 `d2b:dbl`
  records agree, 83 of 88 `d2b:ext`.
- Known gap (`sane:d2b:ext`): for 10^4932 and 1.7976931348623157e300 the
  Mac's power of ten is a unit or two from this one's -- below for 4932,
  above for 300; something in the multiplication is not yet read.

- [[measured]] `FixDiv` ($A84D) and `FracDiv` ($A84B) are the System's
  on a Plus, not the ROM's: the same long division, but at 32 places a
  dividend smaller than the divisor is taken, its first step skipped,
  where the ROM's overflows [[probe:fixdiv]]. Azimuth calls `FracDiv`
  as $AC4B.

## Decimal strings (`PACK 7`)

The Binary-Decimal Conversion Package's selectors 2 to 4, in a Plus's ROM,
probed by [[probe:decstr]] (all 624 records agreeing):

- [[measured]] `PStr2Dec` (2) and `CStr2Dec` (4) scan from an index (1-
  and 0-based): spaces and tabs (no other blanks), a sign, then `INF`,
  `NAN` with an optional `(code)` (its low byte: significand `N40` and it
  in hex), or digits with one point and an optional exponent (`e` or `E`,
  a sign, digits, its value held to 8192). Leading and trailing zeros
  leave the significand (zero is `0`, exponent 0); past 19 digits each
  further digit, point or not, adds one to the exponent and is `OR`ed
  into a 20th character (`?`, `=`); zeros wait until a later digit is not
  one, so 21 digits ending `01` say 10^2 for 10^1. The index moves past
  the number (not past blanks where there is none); `validPrefix` says
  the scan reached the string's end.
- [[measured]] The record's significand starts as `N0011` (length 5) and
  the digits are written over it, trailing zeros too: a short result
  leaves the rest (`123` leaves `03 31 32 33 31 31`). A string with no
  number is that NaN; its sign is kept.
- [[measured]] `Dec2Str` (3): floating -- a space or a minus, the first
  digit, a point and the rest padded with zeros to `digits`, `e`, the
  exponent's sign and it; fixed -- a minus or nothing, the integer part
  (`0` for none), a point and the fraction padded to `digits`. `INF`,
  `NAN(ddd)`; a first digit `0` is zero; digits are not checked; no
  significand, or more than 80 characters, is `?`.

## Elementary functions (`PACK 5`)

Probed by [[probe:elems]], all 1188 records agreeing: twelve functions of
one argument on 50 values (zeros, infinities, NaNs, denormals, the largest,
pi's multiples, values near the exponent's limits, 1e20 for the trig
functions), x^i, x^y, compound, annuity and random on grids of theirs.

- [[measured]] The results are not correctly rounded: a unit or two in the
  last place off in about a third of the records, and the trig functions
  of large arguments far from the true values, as their reduction is
  `rem` by an extended pi/2.
- [[read out]] So the package was read from the Plus's ROM (its `PACK 5`,
  a ROM resource at $41CF2C) and translated, operation by operation: it
  does all its arithmetic through `FP68K`, which MacLoom reproduces bit for
  bit, so the same operations on the same constants give the same results.
  Each call brackets itself with `FOPROCENTRY` and `FOPROCEXIT`; some call
  the package again (compound through log2(1+x) and 2^x, x^y through log2
  and 2^x). In outline:
  - logarithms: log2(1+x) as s P(s^2)/Q(s^2), s = x/(x+2), the exponent
    taken out with `logb` and `scalb` first; ln by ln 2 after;
  - exponentials: reduced by `rem` with ln 2 (or rounding, for 2^x), then
    2^r - 1 = 2A/(Q(r^2) - A), A = r P(r^2), and `scalb`;
  - x^i by squaring up to |i| = 255 (1/x first where the product
    overflowed or underflowed), beyond as 2^(i log2 x); x^y the same where
    y is a small integer, a negative x only to an integer power;
  - sin, cos, tan by `rem` with pi/2, the quadrant from its quotient, then
    rational kernels; atan by 1/x past 1 and the identity at pi/6 past
    tan(pi/12);
  - random: x times 16807, `rem` 2^31 - 1, made positive.
  NaN codes: 33 trig, 36 log, 37 power, 38 financial.

## Implementation

`macloom-sane`: one rounding function (`round`) for every operation and
format, `Big` integers for the exact remainder, square root and decimal
conversions. `managers/sane.rs` answers the trap where no `PACK 4` is
loaded, the environment kept in `FPState` ($A4A). Not yet: halts, the
96-bit extended format, `PACK 7` is `managers/numbers.rs`; `PACK 5` is
`macloom_sane::elems`, entered by `managers::sane::elems68k`.
