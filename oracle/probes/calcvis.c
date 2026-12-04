/*
 * CalcVis ($A909) and CalcVisBehind ($A90A), as Apple Personal
 * Diagnostics' demo calls them: windows' visible regions worked out again.
 *
 * Windows C (40, 300, 120, 500) apart, A (40, 40, 300, 460) and B in front
 * of it (80, 100, 160, 260), all documentProc, B frontmost then A then C
 * made first. Each case empties the three visible regions, then calls.
 *
 * * `vis` args the case: A's, B's and C's visible regions' boxes (local,
 *   top left bottom right), `/` between.
 *   - `visa`: CalcVis(A); `visb`: CalcVis(B);
 *   - `behinda`: CalcVisBehind(A, the global rect (60, 60, 100, 100));
 *   - `behindb`: CalcVisBehind(B, that rect);
 *   - `behindfar`: CalcVisBehind(B, (320, 10, 330, 20)), meeting none;
 *   - `behindc`: CalcVisBehind(B, (50, 400, 60, 420)), C's and A's.
 */

#include "probe.h"

static WindowPtr a, b, c;

static char *box(char *p, RgnHandle r)
{
    Rect bb = (*r)->rgnBBox;

    p = probeNumber(p, bb.top);
    *p++ = ',';
    p = probeNumber(p, bb.left);
    *p++ = ',';
    p = probeNumber(p, bb.bottom);
    *p++ = ',';
    p = probeNumber(p, bb.right);
    return p;
}

static void run(const char *name, int which, short t, short l, short bo, short ri)
{
    RgnHandle rgn = NewRgn();
    Rect r;
    char *p = probeResult;

    SetEmptyRgn(a->visRgn);
    SetEmptyRgn(b->visRgn);
    SetEmptyRgn(c->visRgn);
    SetRect(&r, l, t, ri, bo);
    RectRgn(rgn, &r);
    switch (which) {
    case 0: CalcVis((WindowPeek)a); break;
    case 1: CalcVis((WindowPeek)b); break;
    case 2: CalcVisBehind((WindowPeek)a, rgn); break;
    case 3: CalcVisBehind((WindowPeek)b, rgn); break;
    }
    DisposeRgn(rgn);
    p = box(p, a->visRgn);
    *p++ = '/';
    p = box(p, b->visRgn);
    *p++ = '/';
    p = box(p, c->visRgn);
    *p = '\0';
    probe("vis", name, probeResult);
}

int main(void)
{
    Rect r;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pcalcvis.out");
    SetRect(&r, 300, 40, 500, 120);
    c = NewWindow(0, &r, (ConstStringPtr)"\pC", true, documentProc, (WindowPtr)-1L, false, 0);
    SetRect(&r, 40, 40, 460, 300);
    a = NewWindow(0, &r, (ConstStringPtr)"\pA", true, documentProc, (WindowPtr)-1L, false, 0);
    SetRect(&r, 100, 80, 260, 160);
    b = NewWindow(0, &r, (ConstStringPtr)"\pB", true, documentProc, (WindowPtr)-1L, false, 0);
    run("visa", 0, 0, 0, 0, 0);
    run("visb", 1, 0, 0, 0, 0);
    run("behinda", 2, 60, 60, 100, 100);
    run("behindb", 3, 60, 60, 100, 100);
    run("behindfar", 3, 320, 10, 330, 20);
    run("behindc", 3, 50, 400, 60, 420);
    probeEnd();
    return 0;
}
