/*
 * ClipAbove ($A90B), as Avid Cataloger's HyperCard calls it: the Window
 * Manager port's clip region.
 *
 * Windows A (40, 40, 300, 460) and B in front (80, 100, 160, 260), both
 * documentProc. Each case sets the Window Manager port's clip, calls
 * ClipAbove, and reads the clip back -- the current port another.
 *
 * * `clip` args the case: the clip's box (top left bottom right) and its
 *   rgnSize; then whether B's title bar's middle (70, 180) and A's
 *   (50, 250) and the desktop's (310, 20) are in it (1/0).
 *   - `a`: ClipAbove(A), the clip wide open first; `b`: ClipAbove(B);
 *   - `nil`: ClipAbove(nil);
 *   - `arect`: ClipAbove(A), the clip (0, 0, 200, 200) first;
 *   - `bhidden`: ClipAbove(A), B hidden.
 */

#include "probe.h"

static WindowPtr a, b;

static void run(const char *name, WindowPtr which, int narrow)
{
    GrafPtr wm, saved;
    Rect r;
    RgnHandle clip;
    char *p = probeResult;
    Point pts[3];
    short i;

    GetPort(&saved);
    GetWMgrPort(&wm);
    SetPort(wm);
    if (narrow)
        SetRect(&r, 0, 0, 200, 200);
    else
        SetRect(&r, -32767, -32767, 32767, 32767);
    ClipRect(&r);
    SetPort(saved);
    ClipAbove((WindowPeek)which);
    clip = wm->clipRgn;
    r = (*clip)->rgnBBox;
    p = probeNumber(p, r.top);
    *p++ = ',';
    p = probeNumber(p, r.left);
    *p++ = ',';
    p = probeNumber(p, r.bottom);
    *p++ = ',';
    p = probeNumber(p, r.right);
    *p++ = ' ';
    p = probeNumber(p, (*clip)->rgnSize);
    pts[0].v = 70; pts[0].h = 180;
    pts[1].v = 50; pts[1].h = 250;
    pts[2].v = 310; pts[2].h = 20;
    *p++ = ' ';
    for (i = 0; i < 3; i++)
        *p++ = PtInRgn(pts[i], clip) ? '1' : '0';
    *p = '\0';
    probe("clip", name, probeResult);
}

int main(void)
{
    Rect r;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pclipabove.out");
    SetRect(&r, 40, 40, 460, 300);
    a = NewWindow(0, &r, (ConstStringPtr)"\pA", true, documentProc, (WindowPtr)-1L, false, 0);
    SetRect(&r, 100, 80, 260, 160);
    b = NewWindow(0, &r, (ConstStringPtr)"\pB", true, documentProc, (WindowPtr)-1L, false, 0);
    SetPort(a);
    run("a", a, 0);
    run("b", b, 0);
    run("nil", 0, 0);
    run("arect", a, 1);
    HideWindow(b);
    run("bhidden", a, 0);
    probeEnd();
    return 0;
}
