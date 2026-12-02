/*
 * CopyBits' stretching, one axis at a time, so the rule for each can be
 * read off: every source column (or row) carries its own index in binary,
 * so each destination column (or row) says which source ones made it --
 * one, or several OR'd.
 *
 * * `cols`: a source of 32 columns by 5 rows, row k's bit in column x being
 *   bit k of x, copied to a destination of every width from 1 to 64, the
 *   height kept at 5. The record is the destination's 5 rows, each as 0 and
 *   1 for its columns, joined by `/`.
 * * `rows`: the same turned: 16 rows by 4 columns, column k's bit in row y
 *   bit k of y, copied to every height from 1 to 40, the width kept at 4.
 *   The record is each destination row's 4 bits as a hex digit, top down.
 */

#include "probe.h"

static unsigned char colSource[4 * 5];
static unsigned char rowSource[2 * 16];
static unsigned char dest[16 * 64];
static BitMap colBits, rowBits, destBits;
static GrafPort port;

static int on(short x, short y)
{
    return (dest[y * 16 + (x >> 3)] & (0x80 >> (x & 7))) != 0;
}

int main(void)
{
    short x, y, k, n;
    Rect s, d;
    char *p;

    probeInitToolbox();
    probeOpen("\pstretch.out");

    for (k = 0; k < 5; k++)
        for (x = 0; x < 32; x++)
            if ((x >> k) & 1)
                colSource[k * 4 + (x >> 3)] |= 0x80 >> (x & 7);
    for (y = 0; y < 16; y++)
        for (k = 0; k < 4; k++)
            if ((y >> k) & 1)
                rowSource[y * 2] |= 0x80 >> k;

    colBits.baseAddr = (Ptr)colSource;
    colBits.rowBytes = 4;
    SetRect(&colBits.bounds, 0, 0, 32, 5);
    rowBits.baseAddr = (Ptr)rowSource;
    rowBits.rowBytes = 2;
    SetRect(&rowBits.bounds, 0, 0, 16, 16);
    destBits.baseAddr = (Ptr)dest;
    destBits.rowBytes = 16;
    SetRect(&destBits.bounds, 0, 0, 128, 64);

    /* A port whose bitmap is not the destination: CopyBits clips nothing
     * of the port's into it (copybits' `clip not-port-bits`). */
    OpenPort(&port);

    for (n = 1; n <= 64; n++) {
        for (k = 0; k < (short)sizeof dest; k++)
            dest[k] = 0;
        SetRect(&s, 0, 0, 32, 5);
        SetRect(&d, 0, 0, n, 5);
        CopyBits(&colBits, &destBits, &s, &d, srcCopy, 0);
        p = probeResult;
        for (y = 0; y < 5; y++) {
            if (y)
                *p++ = '/';
            for (x = 0; x < n; x++)
                *p++ = on(x, y) ? '1' : '0';
        }
        *p = '\0';
        probeNumber(probeArgs, n);
        probe("cols", probeArgs, probeResult);
    }

    for (n = 1; n <= 40; n++) {
        for (k = 0; k < (short)sizeof dest; k++)
            dest[k] = 0;
        SetRect(&s, 0, 0, 4, 16);
        SetRect(&d, 0, 0, 4, n);
        CopyBits(&rowBits, &destBits, &s, &d, srcCopy, 0);
        p = probeResult;
        for (y = 0; y < n; y++)
            p = probeHex(p, dest[y * 16] >> 4, 1);
        *p = '\0';
        probeNumber(probeArgs, n);
        probe("rows", probeArgs, probeResult);
    }

    ClosePort(&port);
    probeEnd();
    return 0;
}
