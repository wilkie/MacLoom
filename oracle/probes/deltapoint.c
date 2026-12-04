/*
 * DeltaPoint ($A94F) and PinRect ($A94E): Avid Cataloger's HyperCard
 * calls DeltaPoint.
 *
 * * `delta` args ptA's v and h, ptB's: the long DeltaPoint answers, in
 *   hex.
 * * `pin` args the point's v and h: PinRect's answer for the rect (10,
 *   20, 50, 80) (top, left, bottom, right), in hex; `empty`: for (10, 20,
 *   10, 20).
 */

#include "probe.h"

static void delta(short av, short ah, short bv, short bh)
{
    Point a, b;
    char *p = probeArgs;

    a.v = av;
    a.h = ah;
    b.v = bv;
    b.h = bh;
    p = probeNumber(p, av);
    *p++ = ' ';
    p = probeNumber(p, ah);
    *p++ = ' ';
    p = probeNumber(p, bv);
    *p++ = ' ';
    probeNumber(p, bh);
    probeHex(probeResult, DeltaPoint(a, b), 8);
    probe("delta", probeArgs, probeResult);
}

static void pin(const char *name, short top, short left, short bottom, short right, short v, short h)
{
    Rect r;
    Point pt;
    char *p = probeArgs;

    SetRect(&r, left, top, right, bottom);
    pt.v = v;
    pt.h = h;
    if (name) {
        while (*name)
            *p++ = *name++;
        *p++ = ' ';
    }
    p = probeNumber(p, v);
    *p++ = ' ';
    probeNumber(p, h);
    probeHex(probeResult, PinRect(&r, pt), 8);
    probe("pin", probeArgs, probeResult);
}

int main(void)
{
    static const short pts[][2] = {
        {30, 40}, {0, 0}, {10, 20}, {50, 80}, {49, 79}, {60, 90},
        {5, 100}, {100, 5}, {-5, -5}, {30, 80}, {50, 40},
    };
    short i;

    probeInitToolbox();
    probeOpen("\pdeltapoint.out");
    delta(10, 20, 3, 5);
    delta(3, 5, 10, 20);
    delta(0, 0, 0, 0);
    delta(-1, -1, 0, 0);
    delta(0, 1, 0, 2);
    delta(1, 0, 0, 1);
    delta(32767, 32767, -1, -1);
    delta(-32768, -32768, 1, 1);
    delta(100, -100, -200, 300);
    for (i = 0; i < (short)(sizeof pts / sizeof pts[0]); i++)
        pin(0, 10, 20, 50, 80, pts[i][0], pts[i][1]);
    pin("empty", 10, 20, 10, 20, 30, 40);
    pin("empty", 10, 20, 10, 20, 0, 0);
    probeEnd();
    return 0;
}
