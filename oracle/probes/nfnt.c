/*
 * Which resource a family's FOND names: an NFNT, a FONT, or both by one ID
 * (nfnt.r, "ProbeFont", family 400, in the probe's own resource fork, as
 * ZTerm carries its font).
 *
 * * `fnum` args the name: the family number.
 * * `info` args the size: ascent, descent, widMax, leading from
 *   GetFontInfo -- size 9 names ID 1000, an NFNT (7, 2, 6, 1) and a FONT
 *   (8, 3, 6, 2); 10 a FONT only, 1001 (9, 1, 6, 3); 11 an NFNT only,
 *   1002 (6, 4, 6, 0).
 * * `real` args the size: RealFont.
 */

#include "probe.h"

static void info(short family, short size)
{
    FontInfo fi;
    char *p;

    TextFont(family);
    TextSize(size);
    GetFontInfo(&fi);
    probeNumber(probeArgs, size);
    p = probeNumber(probeResult, fi.ascent);
    *p++ = ',';
    p = probeNumber(p, fi.descent);
    *p++ = ',';
    p = probeNumber(p, fi.widMax);
    *p++ = ',';
    probeNumber(p, fi.leading);
    probe("info", probeArgs, probeResult);
}

int main(void)
{
    short family, size;

    probeInitToolbox();
    probeOpen("\pnfnt.out");
    GetFNum((ConstStr255Param)"\pProbeFont", &family);
    probeNumber(probeResult, family);
    probe("fnum", "ProbeFont", probeResult);
    for (size = 9; size <= 11; size++)
        info(family, size);
    for (size = 9; size <= 12; size++) {
        probeNumber(probeArgs, size);
        probeNumber(probeResult, RealFont(family, size));
        probe("real", probeArgs, probeResult);
    }
    probeEnd();
    return 0;
}
