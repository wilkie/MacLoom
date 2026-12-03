/*
 * FixDiv ($A84D) and FracDiv ($A84B), as the System makes them on a Plus:
 * quotients in range, by nought, of nought, past the range, at the edge
 * where the ROM's own gives up (32 places), and rounding -- each in hex.
 *
 * * `fix` args x y (hex): FixDiv(x, y).
 * * `frac` args x y (hex): FracDiv(x, y).
 */

#include "probe.h"

static const long pairs[][2] = {
    {0x00010000, 0x00010000},
    {0x00030000, 0x00020000},
    {0x00010000, 0x00030000},
    {-0x00010000, 0x00030000},
    {0x00010000, -0x00030000},
    {0x00010000, 0},
    {-0x00010000, 0},
    {0, 0x00050000},
    {0x7FFFFFFF, 0x00000001},
    {0x7FFFFFFF, 0x00010000},
    {0x40000000, 0x00008000},
    {0x3FFFFFFF, 0x00008000},
    {0x00007FFF, 0x00010000},
    {0x00000001, 0x7FFFFFFF},
    {0x00000001, 0x00020000},
    {0x00000001, 0x00030000},
    {0x40000000, 0x40000000},
    {0x3FFFFFFF, 0x40000000},
    {0x40000000, 0x3FFFFFFF},
    {0x80000000, 0x00010000},
    {0x80000000, 0x80000000},
    {0x12345678, 0x00ABCDEF},
    {0x00000003, 0x00000002},
    {0x7FFFFFFF, 0x7FFFFFFE},
    {0x00000002, 0x00000003},
};

static void one(const char *fn, long x, long y, long r)
{
    char *p = probeHex(probeArgs, x, 8);

    *p++ = ' ';
    p = probeHex(p, y, 8);
    *p = '\0';
    p = probeHex(probeResult, r, 8);
    *p = '\0';
    probe(fn, probeArgs, probeResult);
}

int main(void)
{
    short i;

    probeInitToolbox();
    probeOpen("\pfixdiv.out");
    for (i = 0; i < (short)(sizeof pairs / sizeof pairs[0]); i++)
        one("fix", pairs[i][0], pairs[i][1], FixDiv(pairs[i][0], pairs[i][1]));
    for (i = 0; i < (short)(sizeof pairs / sizeof pairs[0]); i++)
        one("frac", pairs[i][0], pairs[i][1], FracDiv(pairs[i][0], pairs[i][1]));
    probeEnd();
    return 0;
}
