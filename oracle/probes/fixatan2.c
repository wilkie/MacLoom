/*
 * FixATan2 ($A818) -- what Color QuickDraw's GetCTable ($AA18) is on a
 * Plus -- and FracMul ($A84A), which it is made with.
 *
 * * `FixATan2` args x,y (hex): the angle, in hex.
 * * `FracMul` args x,y (hex): the product, in hex.
 */

#include "probe.h"

static void two(const char *name, long x, long y, long r)
{
    char *p = probeHex(probeArgs, x, 8);

    *p++ = ',';
    p = probeHex(p, y, 8);
    *p = '\0';
    p = probeHex(probeResult, r, 8);
    *p = '\0';
    probe(name, probeArgs, probeResult);
}

int main(void)
{
    static const long vs[] = {
        0, 1, -1, 2, 3, 7, 100, -100, 0x10000, -0x10000, 0x18000, 0x12345,
        0x7FFF, 0x10001, 0x40000000, (long)0xC0000000, 0x7FFFFFFF,
        (long)0x80000000, (long)0x80000001, 0x55555555, 12345678, -9876543,
    };
    static const long fs[] = {
        0, 1, -1, 0x10000, 0x20000000, 0x40000000, (long)0xC0000000,
        0x7FFFFFFF, (long)0x80000000, 0x60000000, 0x2AAAAAAB, 0x00002000,
        0x00001FFF, 0x12345678, -0x12345678, 0x00008000,
    };
    int i, j;
    long seed = 1;

    probeInitToolbox();
    probeOpen("\pfixatan2.out");
    for (i = 0; i < (int)(sizeof vs / sizeof vs[0]); i++)
        for (j = 0; j < (int)(sizeof vs / sizeof vs[0]); j++)
            two("FixATan2", vs[i], vs[j], FixATan2(vs[i], vs[j]));
    for (i = 0; i < 200; i++) {
        long x, y;

        seed = seed * 1103515245 + 12345;
        x = seed >> (seed & 15);
        seed = seed * 1103515245 + 12345;
        y = seed >> (seed & 15);
        two("FixATan2", x, y, FixATan2(x, y));
    }
    for (i = 0; i < (int)(sizeof fs / sizeof fs[0]); i++)
        for (j = 0; j < (int)(sizeof fs / sizeof fs[0]); j++)
            two("FracMul", fs[i], fs[j], FracMul(fs[i], fs[j]));
    probeEnd();
    return 0;
}
