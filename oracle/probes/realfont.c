/*
 * `RealFont(fontNum, size)` on the Plus's System: whether each family has a
 * size, unscaled -- and what a size of 0 is taken for.
 *
 * * `realfont` args the family and the size: 1 for true, 0 for false.
 *   Families 0 (Chicago), 1 (the application font), 2 (New York), 3
 *   (Geneva), 4 (Monaco), 20 (Times), 21 (Helvetica), 22 (Courier), 9999
 *   (none); sizes 0, 9, 10, 12, 14, 18, 24, 7.
 */

#include "probe.h"

int main(void)
{
    static const short families[] = { 0, 1, 2, 3, 4, 20, 21, 22, 9999 };
    static const short sizes[] = { 0, 9, 10, 12, 14, 18, 24, 7 };
    unsigned i, j;
    char *p;

    probeInitToolbox();
    probeOpen("\prealfont.out");
    for (i = 0; i < sizeof families / sizeof families[0]; i++)
        for (j = 0; j < sizeof sizes / sizeof sizes[0]; j++) {
            p = probeNumber(probeArgs, families[i]);
            *p++ = ',';
            probeNumber(p, sizes[j]);
            probeNumber(probeResult, RealFont(families[i], sizes[j]) ? 1 : 0);
            probe("realfont", probeArgs, probeResult);
        }
    probeEnd();
    return 0;
}
