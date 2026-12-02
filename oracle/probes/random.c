/*
 * QuickDraw's Random: its numbers from a few seeds, and the seed after.
 *
 * * `random`: args the seed set (`randSeed`) before: twenty numbers, then
 *   the seed after, hex.
 */

#include "probe.h"

int main(void)
{
    static const long seeds[] = {1, 2, 12345, 0x7FFFFFFE, 0, -1, 0x41C64E6D};
    short s, i;

    probeInitToolbox();
    probeOpen("\prandom.out");
    for (s = 0; s < (short)(sizeof seeds / sizeof seeds[0]); s++) {
        char args[16];
        char *p = probeResult;

        qd.randSeed = seeds[s];
        for (i = 0; i < 20; i++) {
            p = probeHex(p, (unsigned short)Random(), 4);
            *p++ = ' ';
        }
        probeHex(p, qd.randSeed, 8);
        probeHex(args, seeds[s], 8);
        probe("random", args, probeResult);
    }
    probeEnd();
    return 0;
}
