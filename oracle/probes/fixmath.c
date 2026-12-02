/*
 * The Toolbox's conversions between fixed point and SANE's extended:
 * Fix2X ($A843), X2Fix ($A844), Frac2X ($A845), X2Frac ($A846) -- which
 * Color QuickDraw's NewCWindow and GetNewCWindow wrap to on a Plus.
 *
 * * `Fix2X` and `Frac2X` args the long (hex): the extended written, ten
 *   bytes in hex.
 * * `X2Fix` and `X2Frac` args the extended (hex): the long, in hex.
 */

#include "probe.h"

typedef struct { unsigned short w[5]; } Ext;

#define TO_X(trap, x, out)                                                    \
    __asm__ volatile("move.l %1,-(%%sp)\n\tmove.l %0,-(%%sp)\n\t.short " trap \
                     "\n\taddq.l #4,%%sp"                                     \
                     :                                                        \
                     : "g"(x), "g"(out)                                       \
                     : "d0", "d1", "d2", "a0", "a1", "memory", "cc")

static void toX(const char *name, long x, int frac)
{
    Ext e;
    Ext *out = &e;
    char *p;
    int i;

    for (i = 0; i < 5; i++)
        e.w[i] = 0x5555;
    if (frac)
        TO_X("0xA845", x, out);
    else
        TO_X("0xA843", x, out);
    p = probeHex(probeArgs, x, 8);
    *p = '\0';
    p = probeResult;
    for (i = 0; i < 5; i++)
        p = probeHex(p, e.w[i], 4);
    *p = '\0';
    probe(name, probeArgs, probeResult);
}

static void fromX(unsigned short exp, unsigned long hi, unsigned long lo)
{
    Ext e;
    char *p;
    long r;

    e.w[0] = exp;
    e.w[1] = hi >> 16;
    e.w[2] = hi;
    e.w[3] = lo >> 16;
    e.w[4] = lo;
    p = probeHex(probeArgs, exp, 4);
    p = probeHex(p, hi, 8);
    p = probeHex(p, lo, 8);
    *p = '\0';
    r = R_X2Fix((extended80 *)&e);
    p = probeHex(probeResult, r, 8);
    *p = '\0';
    probe("X2Fix", probeArgs, probeResult);
    r = R_X2Frac((extended80 *)&e);
    p = probeHex(probeResult, r, 8);
    *p = '\0';
    probe("X2Frac", probeArgs, probeResult);
}

int main(void)
{
    static const long longs[] = {
        0, 1, -1, 3, 0x10000, -0x10000, 0x12345678, -0x12345678, 0x40000000,
        0x7FFFFFFF, (long)0x80000000, (long)0x80000001,
    };
    static const struct { unsigned short exp; unsigned long hi, lo; } xs[] = {
        { 0x0000, 0, 0 },
        { 0x3FFF, 0x80000000, 0 },          /* 1 */
        { 0xBFFF, 0x80000000, 0 },          /* -1 */
        { 0x3FFE, 0xC0000000, 0 },          /* 0.75 */
        { 0x3FFF, 0x80008000, 0 },          /* a half to round, 16.16 */
        { 0x3FFF, 0x80000001, 0 },          /* a half to round, 2.30 */
        { 0x3FFF, 0x80000000, 0x80000000 },
        { 0x3FFF, 0xFFFFFFFF, 0xFFFFFFFF },
        { 0x4000, 0x80000000, 0 },          /* 2 */
        { 0xC000, 0x80000000, 0 },          /* -2 */
        { 0x400D, 0xFFFFFFFF, 0 },
        { 0x400E, 0x80000000, 0 },          /* 32768 */
        { 0xC00E, 0x80000000, 0 },          /* -32768 */
        { 0x400E, 0xFFFFFFFF, 0 },
        { 0x401D, 0x80000000, 0 },
        { 0x3FEE, 0x80000000, 0 },          /* 2^-17 */
        { 0x3FEE, 0x7FFFFFFF, 0 },
        { 0x3FED, 0xFFFFFFFF, 0 },
        { 0x3FDE, 0x80000000, 0 },          /* 2^-33 */
        { 0x0001, 0x80000000, 0 },
        { 0x7FFF, 0, 0 },                   /* infinity */
        { 0xFFFF, 0, 0 },
        { 0x7FFF, 0x40000000, 0 },          /* a NaN */
    };
    int i;

    probeInitToolbox();
    probeOpen("\pfixmath.out");
    for (i = 0; i < (int)(sizeof longs / sizeof longs[0]); i++) {
        toX("Fix2X", longs[i], 0);
        toX("Frac2X", longs[i], 1);
    }
    for (i = 0; i < (int)(sizeof xs / sizeof xs[0]); i++)
        fromX(xs[i].exp, xs[i].hi, xs[i].lo);
    probeEnd();
    return 0;
}
