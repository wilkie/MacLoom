/*
 * ShieldCursor ($A855), as Avid Cataloger's HyperCard calls it: the
 * cursor hidden where it meets the rect, the level taken down always.
 *
 * Each case: InitCursor, then the calls, then CrsrVis ($08CC, 1 drawn)
 * and CrsrState ($08D0) read. The mouse is where the Mac leaves it; the
 * rects are around it or away from it, from Mouse ($0830).
 *
 * * `shield` args the case: `vis,state` after each step, `/` between.
 *   - `away`: a rect 100 to the left of the mouse; then ShowCursor;
 *   - `over`: a rect around the mouse; then ShowCursor;
 *   - `offset`: a rect around the mouse less (30, 40), offsetPt (-30, -40)
 *     -- local, the point the port's origin; then ShowCursor;
 *   - `awayhide`: `away`, then HideCursor, ShowCursor, ShowCursor;
 *   - `twice`: `away` twice, then ShowCursor twice.
 */

#include "probe.h"
#include <string.h>

static char *p;

static void step(void)
{
    if (p != probeResult)
        *p++ = '/';
    p = probeNumber(p, *(unsigned char *)0x08CC);
    *p++ = ',';
    p = probeNumber(p, *(short *)0x08D0);
}

static void shield(short dv, short dh, short ov, short oh)
{
    Point m = *(Point *)0x0830, o;
    Rect r;

    SetRect(&r, m.h + dh - 5, m.v + dv - 5, m.h + dh + 5, m.v + dv + 5);
    OffsetRect(&r, -oh, -ov);
    o.v = -ov;
    o.h = -oh;
    ShieldCursor(&r, o);
}

static void run(const char *name, int which)
{
    InitCursor();
    p = probeResult;
    step();
    switch (which) {
    case 0:
        shield(0, -100, 0, 0);
        step();
        ShowCursor();
        step();
        break;
    case 1:
        shield(0, 0, 0, 0);
        step();
        ShowCursor();
        step();
        break;
    case 2:
        shield(0, 0, 30, 40);
        step();
        ShowCursor();
        step();
        break;
    case 3:
        shield(0, -100, 0, 0);
        step();
        HideCursor();
        step();
        ShowCursor();
        step();
        ShowCursor();
        step();
        break;
    case 4:
        shield(0, -100, 0, 0);
        step();
        shield(0, -100, 0, 0);
        step();
        ShowCursor();
        step();
        ShowCursor();
        step();
        break;
    }
    *p = '\0';
    probe("shield", name, probeResult);
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\pshield.out");
    run("away", 0);
    run("over", 1);
    run("offset", 2);
    run("awayhide", 3);
    run("twice", 4);
    probeEnd();
    return 0;
}
