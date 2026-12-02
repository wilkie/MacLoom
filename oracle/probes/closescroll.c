/*
 * CloseWindow and ScrollRect, which the Apps collection's programs call
 * (BBEdit 2.1.3, Blackout).
 *
 * * `close` args the step: after CloseWindow of the front window, its
 *   record in the probe's own storage -- the front window is the other
 *   (`front` 1), the record's storage still the probe's (its first long,
 *   the port's `device` and `portBits.baseAddr`, read back), and the screen
 *   where the closed window was: rows 50 to 130, bytes 4 to 20, in hex,
 *   `/` between.
 * * `scroll` args the case: ScrollRect of (10, 10, 50, 90) in a window by
 *   (dh, dv), the window filled with stripes first; the window's pixels
 *   rows 5 to 55 (local), from 4 pixels left of it, 13 bytes, in hex, `/` between; then ` | `
 *   and the update region ScrollRect gave (rgnprobe's form).
 *   - `right`: (8, 0); `left`: (-5, 0); `down`: (0, 6); `up-left`:
 *     (-3, -4); `far`: (200, 0), the whole rect moved out of it;
 *   - `gray`: (8, 0) with backPat gray;
 *   - `clipped`: (8, 0), the clip (20, 20, 40, 60);
 *   - `none`: (0, 0).
 */

#include "rgnprobe.h"
#include <string.h>

static void screenRows(char *p, short top, short bottom, short from, short to, short dv, short dh)
{
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    short y, x;

    for (y = top; y < bottom; y++) {
        if (y > top)
            *p++ = '/';
        for (x = from; x < to; x++)
            p = probeHex(p, base[(y + dv) * 64 + x + dh / 8], 2);
    }
    *p = '\0';
}

static void stripes(WindowPtr w)
{
    short y;

    EraseRect(&w->portRect);
    for (y = 0; y < 70; y += 3) {
        MoveTo(0, y);
        LineTo(120 - y, y + 30);
    }
}

static void scroll(WindowPtr w, const char *name, short dh, short dv, int how)
{
    Rect r, clip;
    RgnHandle upd = NewRgn();
    char *p;

    stripes(w);
    if (how == 1)
        BackPat(&qd.gray);
    if (how == 2) {
        SetRect(&clip, 20, 20, 60, 40);
        ClipRect(&clip);
    }
    SetRect(&r, 10, 10, 90, 50);
    ScrollRect(&r, dh, dv, upd);
    BackPat(&qd.white);
    ClipRect(&w->portRect);
    screenRows(probeResult, 5, 55, 0, 13, 40, 96);
    p = probeResult + strlen(probeResult);
    *p++ = ' ';
    *p++ = '|';
    *p++ = ' ';
    rgnFormat(p, upd);
    probe("scroll", name, probeResult);
    DisposeRgn(upd);
}

int main(void)
{
    static WindowRecord storage;
    WindowPtr w1, w2;
    Rect bounds;
    char *p;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pclosescroll.out");
    SetRect(&bounds, 100, 40, 400, 200);
    w2 = NewWindow(0, &bounds, (ConstStringPtr)"\pBehind", true, 0, (WindowPtr)-1L, false, 0);
    SetRect(&bounds, 40, 60, 160, 120);
    w1 = NewWindow(&storage, &bounds, (ConstStringPtr)"\pFront", true, 0, (WindowPtr)-1L, false, 0);
    SetPort(w1);
    PaintRect(&w1->portRect);
    CloseWindow(w1);
    p = probeResult;
    *p++ = FrontWindow() == w2 ? '1' : '0';
    *p++ = ',';
    p = probeHex(p, (unsigned long)storage.port.portBits.rowBytes, 4);
    *p++ = ',';
    p = probeNumber(p, storage.port.portRect.right);
    *p++ = ',';
    screenRows(p, 50, 130, 4, 20, 0, 0);
    probe("close", "front", probeResult);

    /* w2 is at (40, 100) on the screen: rows are read from there. */
    SetPort(w2);
    scroll(w2, "right", 8, 0, 0);
    scroll(w2, "left", -5, 0, 0);
    scroll(w2, "down", 0, 6, 0);
    scroll(w2, "up-left", -3, -4, 0);
    scroll(w2, "far", 200, 0, 0);
    scroll(w2, "gray", 8, 0, 1);
    scroll(w2, "clipped", 8, 0, 2);
    scroll(w2, "none", 0, 0, 0);
    probeEnd();
    return 0;
}
