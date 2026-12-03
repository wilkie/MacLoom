/*
 * ZoomWindow ($A83A) on zoomable document windows (procID 8).
 *
 * * `state` args the window: its WStateData as NewWindow made it, the
 *   user state then the standard state (each top left bottom right), or
 *   `nil` where it has no dataHandle (a plain document window).
 * * `zoom` args the step: `out` (inZoomOut, 8, front false, the standard
 *   state set to 60,40,250,400 first), `in` (inZoomIn, 7), `front` (the
 *   window behind zoomed out with front true): the window's global top
 *   left (v,h), its port rectangle, the bounding box of its update region
 *   (global), whether it is the front window, and its `hilited`.
 * * `update` args `before-front` and `after-front`: the window behind's
 *   update region, its size and bounding box then its data (hex words).
 */

#include "probe.h"

static char *rect(char *p, const Rect *r)
{
    p = probeNumber(p, r->top);
    *p++ = ',';
    p = probeNumber(p, r->left);
    *p++ = ',';
    p = probeNumber(p, r->bottom);
    *p++ = ',';
    p = probeNumber(p, r->right);
    return p;
}

static void state(const char *name, WindowPtr w)
{
    Handle h = ((WindowPeek)w)->dataHandle;
    char *p = probeResult;

    if (h == 0) {
        probe("state", name, "nil");
        return;
    }
    p = rect(p, (Rect *)*h);
    *p++ = ' ';
    p = rect(p, (Rect *)*h + 1);
    *p = '\0';
    probe("state", name, probeResult);
}

static void update(const char *step, WindowPtr w)
{
    RgnHandle u = ((WindowPeek)w)->updateRgn;
    short size = (*u)->rgnSize, i;
    char *p = probeResult;

    p = probeNumber(p, size);
    *p++ = ' ';
    p = rect(p, &(*u)->rgnBBox);
    for (i = 10; i < size && i < 10 + 2 * 40; i += 2) {
        *p++ = ' ';
        p = probeNumber(p, *(short *)((char *)*u + i));
    }
    *p = '\0';
    probe("update", step, probeResult);
}

static void zoomed(const char *step, WindowPtr w)
{
    char *p = probeResult;
    Point pt = { 0, 0 };
    RgnHandle u = ((WindowPeek)w)->updateRgn;

    SetPort(w);
    LocalToGlobal(&pt);
    p = probeNumber(p, pt.v);
    *p++ = ',';
    p = probeNumber(p, pt.h);
    *p++ = ' ';
    p = rect(p, &w->portRect);
    *p++ = ' ';
    p = rect(p, &(*u)->rgnBBox);
    *p++ = ' ';
    *p++ = FrontWindow() == w ? 'F' : '-';
    *p++ = ' ';
    p = probeNumber(p, ((WindowPeek)w)->hilited);
    *p = '\0';
    probe("zoom", step, probeResult);
}

int main(void)
{
    Rect r1 = { 80, 60, 180, 260 }, r2 = { 120, 100, 220, 300 };
    WindowPtr a, b, plain;
    Rect *std;

    probeInitToolbox();
    probeOpen("\pzoomwin.out");
    plain = NewWindow(0, &r1, "\pplain", true, documentProc, (WindowPtr)-1, true, 0);
    state("plain", plain);
    DisposeWindow(plain);
    b = NewWindow(0, &r2, "\pb", true, 8, (WindowPtr)-1, true, 0);
    a = NewWindow(0, &r1, "\pa", true, 8, (WindowPtr)-1, true, 0);
    state("a", a);
    SetPort(a);
    ValidRect(&a->portRect);
    SetPort(b);
    ValidRect(&b->portRect);
    std = (Rect *)*((WindowPeek)a)->dataHandle + 1;
    SetRect(std, 40, 60, 400, 250);
    ZoomWindow(a, inZoomOut, false);
    zoomed("out", a);
    SetPort(a);
    ValidRect(&a->portRect);
    ZoomWindow(a, inZoomIn, false);
    zoomed("in", a);
    std = (Rect *)*((WindowPeek)b)->dataHandle + 1;
    SetRect(std, 30, 50, 300, 200);
    update("before-front", b);
    ZoomWindow(b, inZoomOut, true);
    zoomed("front", b);
    update("after-front", b);
    state("b", b);
    probeEnd();
    return 0;
}
