/*
 * PaintOne ($A90C) and PaintBehind ($A90D), as Apple Personal
 * Diagnostics' demo calls them: windows and the desktop painted where a
 * region was clobbered.
 *
 * Each case: window A (documentProc) at (40, 40, 300, 460), window B in
 * front of it at (80, 100, 160, 260); the updates got and ended; the whole
 * screen painted black through the Window Manager port; then the call,
 * with the global region (60, 20, 200, 200).
 *
 * * `paint` args the case: A's and B's update regions' boxes (top left
 *   bottom right), then the screen's checksum (each long added, rotated
 *   left by one first), in hex.
 *   - `onea`: PaintOne(A); `oneb`: PaintOne(B); `onenil`: PaintOne(nil);
 *   - `behinda`: PaintBehind(A); `behindb`: PaintBehind(B);
 *   - `nosave`: PaintBehind(B), SaveUpdate ($09DA) false first.
 */

#include "probe.h"
#include <string.h>

static char *box(char *p, RgnHandle r)
{
    Rect b = (*r)->rgnBBox;

    p = probeNumber(p, b.top);
    *p++ = ',';
    p = probeNumber(p, b.left);
    *p++ = ',';
    p = probeNumber(p, b.bottom);
    *p++ = ',';
    p = probeNumber(p, b.right);
    return p;
}

static unsigned long checksum(void)
{
    unsigned long *s = (unsigned long *)qd.screenBits.baseAddr;
    unsigned long sum = 0;
    long i;

    for (i = 0; i < 21888 / 4; i++)
        sum = ((sum << 1) | (sum >> 31)) + s[i];
    return sum;
}

static void drain(void)
{
    EventRecord e;

    while (GetNextEvent(updateMask | activMask, &e))
        if (e.what == updateEvt) {
            BeginUpdate((WindowPtr)e.message);
            EndUpdate((WindowPtr)e.message);
        }
}

static void run(const char *name, int which)
{
    WindowPtr a, b;
    GrafPtr wm, saved;
    RgnHandle rgn = NewRgn();
    Rect r;
    char *p = probeResult;

    SetRect(&r, 40, 40, 460, 300);
    a = NewWindow(0, &r, (ConstStringPtr)"\pA", true, documentProc, (WindowPtr)-1L, false, 0);
    SetRect(&r, 100, 80, 260, 160);
    b = NewWindow(0, &r, (ConstStringPtr)"\pB", true, documentProc, (WindowPtr)-1L, false, 0);
    drain();
    GetPort(&saved);
    GetWMgrPort(&wm);
    SetPort(wm);
    SetRect(&r, -32767, -32767, 32767, 32767);
    ClipRect(&r);
    PaintRect(&wm->portRect);
    SetPort(saved);
    SetRect(&r, 20, 60, 200, 200);
    RectRgn(rgn, &r);
    switch (which) {
    case 0: PaintOne((WindowPeek)a, rgn); break;
    case 1: PaintOne((WindowPeek)b, rgn); break;
    case 2: PaintOne(0, rgn); break;
    case 3: PaintBehind((WindowPeek)a, rgn); break;
    case 4: PaintBehind((WindowPeek)b, rgn); break;
    case 5:
        *(char *)0x09DA = 0;
        PaintBehind((WindowPeek)b, rgn);
        *(char *)0x09DA = 0xFF;
        break;
    }
    DisposeRgn(rgn);
    p = box(p, ((WindowPeek)a)->updateRgn);
    *p++ = ' ';
    p = box(p, ((WindowPeek)b)->updateRgn);
    *p++ = ' ';
    p = probeHex(p, checksum(), 8);
    *p = '\0';
    probe("paint", name, probeResult);
    DisposeWindow(b);
    DisposeWindow(a);
    drain();
}

int main(void)
{
    probeInitToolbox();
    HideCursor();
    probeOpen("\ppaintbehind.out");
    run("onea", 0);
    run("oneb", 1);
    run("onenil", 2);
    run("behinda", 3);
    run("behindb", 4);
    run("nosave", 5);
    probeEnd();
    return 0;
}
