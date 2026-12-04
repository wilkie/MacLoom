/*
 * MoveWindow and SizeWindow on a window whose origin SetOrigin moved, as
 * Apple Personal Diagnostics moves its main window.
 *
 * A documentProc window at (60, 50, 160, 250), SetOrigin(100, 50) in it,
 * then the case's call.
 *
 * * `win` args the case: portRect, portBits.bounds, the content region's
 *   box, the visible region's box (each top,left,bottom,right), `/`
 *   between.
 *   - `origin`: no call; `move`: MoveWindow(w, 30, 70, false);
 *   - `size`: SizeWindow(w, 150, 80, true);
 *   - `hidden`: hidden first (HideWindow), then MoveWindow(w, 30, 70).
 */

#include "probe.h"

static char *rect(char *p, Rect r)
{
    p = probeNumber(p, r.top);
    *p++ = ',';
    p = probeNumber(p, r.left);
    *p++ = ',';
    p = probeNumber(p, r.bottom);
    *p++ = ',';
    p = probeNumber(p, r.right);
    return p;
}

static void run(const char *name, int which)
{
    WindowPtr w;
    Rect r;
    char *p = probeResult;

    SetRect(&r, 50, 60, 250, 160);
    w = NewWindow(0, &r, (ConstStringPtr)"\pW", true, documentProc, (WindowPtr)-1L, false, 0);
    SetPort(w);
    SetOrigin(100, 50);
    switch (which) {
    case 1: MoveWindow(w, 30, 70, false); break;
    case 2: SizeWindow(w, 150, 80, true); break;
    case 3: HideWindow(w); MoveWindow(w, 30, 70, false); break;
    }
    p = rect(p, w->portRect);
    *p++ = '/';
    p = rect(p, w->portBits.bounds);
    *p++ = '/';
    p = rect(p, (*((WindowPeek)w)->contRgn)->rgnBBox);
    *p++ = '/';
    p = rect(p, (*w->visRgn)->rgnBBox);
    *p = '\0';
    probe("win", name, probeResult);
    DisposeWindow(w);
}

int main(void)
{
    probeInitToolbox();
    HideCursor();
    probeOpen("\pmoveorigin.out");
    run("origin", 0);
    run("move", 1);
    run("size", 2);
    run("hidden", 3);
    probeEnd();
    return 0;
}
