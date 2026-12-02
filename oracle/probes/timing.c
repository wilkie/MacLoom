/*
 * How fast the Plus runs: tight loops of a few kinds of instruction, each
 * timed by `Ticks` -- the loop started at a tick's edge, run 20 times
 * 65536 iterations, the ticks it took counted. Interrupts stay on, as a
 * program runs; the screen's and sound's memory accesses take their share
 * of the bus, as they do.
 *
 * * `loop` args the loop's name: the ticks elapsed. Each loop is its body
 *   and `DBRA`:
 *   - `nop`: `NOP` (4 cycles; 14 with the `DBRA`);
 *   - `movereg`: `MOVE.L D1,D2` (4);
 *   - `moveabs`: `MOVE.L (A0),D2`, A0 the probe's own memory (12);
 *   - `movemem`: `MOVE.L (A0),(A1)` (20);
 *   - `addlsl`: `ADD.L D1,D2` then `LSL.L #8,D3` (8 and 24);
 *   - `mulu`: `MULU D4,D5`, D4 $5555 (38 + 2 a set bit: 54);
 *   - `divu`: `DIVU D6,D5`, D5 a large dividend (some 140);
 *   - `jsr`: `JSR` to an `RTS` (18 and 16).
 * * `empty` args `-`: the bare `DBRA` loop.
 */

#include "probe.h"

#define TICKS (*(volatile unsigned long *)0x16A)

static long buffer[4];

static unsigned long edge(void)
{
    unsigned long t = TICKS;
    while (TICKS == t)
        ;
    return TICKS;
}

/* The loop body, as one instruction or two, then DBRA, run 20 x 65536. */
#define TIMED(name, body)                                                     \
    static unsigned long name(void)                                           \
    {                                                                         \
        unsigned long start = edge();                                         \
        __asm__ volatile(                                                     \
            "lea %0,%%a0\n\tlea %0,%%a1\n\taddq.l #4,%%a1\n\t"                \
            "move.l #0x5555,%%d4\n\tmove.l #0x12345678,%%d5\n\t"              \
            "move.l #0x7FFF,%%d6\n\tmove.l #1,%%d1\n\tmove.l #3,%%d3\n\t"     \
            "moveq #19,%%d7\n"                                                \
            "1:\tmove.w #-1,%%d0\n"                                           \
            "2:\t" body "\n\tdbra %%d0,2b\n\tdbra %%d7,1b\n\tbra 4f\n"         \
            "3:\trts\n"                                                       \
            "4:\n"                                                            \
            :                                                                 \
            : "m"(buffer)                                                     \
            : "d0", "d1", "d2", "d3", "d4", "d5", "d6", "d7", "a0", "a1",     \
              "cc", "memory");                                                \
        return TICKS - start;                                                 \
    }

TIMED(t_empty, "")
TIMED(t_nop, "nop")
TIMED(t_movereg, "move.l %%d1,%%d2")
TIMED(t_moveabs, "move.l (%%a0),%%d2")
TIMED(t_movemem, "move.l (%%a0),(%%a1)")
TIMED(t_addlsl, "add.l %%d1,%%d2\n\tlsl.l #8,%%d3")
TIMED(t_mulu, "mulu %%d4,%%d5")
TIMED(t_divu, "move.l #0x12345678,%%d5\n\tdivu %%d6,%%d5")
TIMED(t_jsr, "jsr 3f")

static void record(const char *name, unsigned long ticks)
{
    probeNumber(probeResult, (long)ticks);
    probe("loop", name, probeResult);
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\ptiming.out");
    record("empty", t_empty());
    record("nop", t_nop());
    record("movereg", t_movereg());
    record("moveabs", t_moveabs());
    record("movemem", t_movemem());
    record("addlsl", t_addlsl());
    record("mulu", t_mulu());
    record("divu", t_divu());
    record("jsr", t_jsr());
    probeEnd();
    return 0;
}
