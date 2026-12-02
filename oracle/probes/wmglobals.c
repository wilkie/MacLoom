/*
 * The Window Manager's patterns in low memory, as InitWindows leaves them:
 * `DragPattern` ($A34), the outline a dragged window's, and `DeskPattern`
 * ($A3C), the desktop's.
 *
 * * `pattern`: args its name: its eight bytes, hex.
 */

#include "probe.h"

static void pattern(const char *name, const unsigned char *at)
{
    char *p = probeResult;
    short i;

    for (i = 0; i < 8; i++)
        p = probeHex(p, at[i], 2);
    probe("pattern", name, probeResult);
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\pwmglobals.out");
    pattern("drag", (const unsigned char *)0xA34);
    pattern("desk", (const unsigned char *)0xA3C);
    probeEnd();
    return 0;
}
