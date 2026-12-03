/*
 * The Toolbox's angle arithmetic: SlopeFromAngle ($A8BC) and
 * AngleFromSlope ($A8C4), which Vanlandingham calls.
 *
 * * `slope` args the angle (-360 to 360 by 7, and 0, 44, 45, 63, 64, 89,
 *   90, 91, 135, 179, 180): SlopeFromAngle, a Fixed (hex).
 * * `angle` args the slope (hex): AngleFromSlope -- of nought, small and
 *   large slopes of both signs, around 500 (the ROM's bias), and each
 *   angle's own slope from SlopeFromAngle.
 */

#include "probe.h"

pascal Fixed SlopeFromAngle(short angle);
pascal short AngleFromSlope(Fixed slope);

static void slopeCase(short a)
{
    probeNumber(probeArgs, a);
    probeHex(probeResult, (unsigned long)SlopeFromAngle(a), 8);
    probe("slope", probeArgs, probeResult);
}

static void angleCase(Fixed s)
{
    probeHex(probeArgs, (unsigned long)s, 8);
    probeNumber(probeResult, AngleFromSlope(s));
    probe("angle", probeArgs, probeResult);
}

int main(void)
{
    static const short special[] = { 0, 44, 45, 63, 64, 89, 90, 91, 135, 179, 180 };
    static const long slopes[] = {
        0, 1, 499, 500, 501, 1000, -1, -500, -501, 0x10000, -0x10000, 0x8000,
        -0x8000, 0x20000, 0x100000, 0x7FFFFFFF, (long)0x80000000, -0x7FFFFFFF,
        0x390000, 0x400000, 0x1C0000, -0x390000,
    };
    short a;
    unsigned i;

    probeInitToolbox();
    probeOpen("\panglemath.out");
    for (a = -360; a <= 360; a += 7)
        slopeCase(a);
    for (i = 0; i < sizeof special / sizeof special[0]; i++)
        slopeCase(special[i]);
    for (i = 0; i < sizeof slopes / sizeof slopes[0]; i++)
        angleCase(slopes[i]);
    for (a = 0; a <= 180; a += 3) {
        Fixed s = SlopeFromAngle(a);

        angleCase(s);
        angleCase(s + 1);
        angleCase(s - 600);
    }
    probeEnd();
    return 0;
}
