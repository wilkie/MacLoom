/*
 * Mechanical Anarchy's figures, made as it makes them: in an offscreen
 * GrafPort (OpenPort, its bitmap the program's own), a slash drawn by
 * LineTo, then a TextEdit record over it -- TENew, HidePen, TEInsert,
 * ShowPen, TEUpdate of its destination, TEDispose -- and the bitmap read
 * back. On the Mac the slash's pixels inside the record's view survive.
 *
 * * `bits` args the case: the bitmap's rows 5 to 30, bytes 8 to 16 of
 *   each, in hex, `/` between.
 *   - `game`: as the program does it;
 *   - `shown`: the pen never hidden, TEInsert drawing too;
 *   - `update`: TESetText, then TEUpdate, the pen never hidden;
 *   - `window`: `update`, in a window instead (the bitmap the screen's,
 *     read from the screen where the window's port is).
 */

#include "probe.h"
#include <string.h>

#define ROWBYTES 64
#define ROWS 342

static unsigned char bits[ROWBYTES * ROWS];

static void record(const char *name, const unsigned char *base, short rowBytes, Point origin)
{
    char *p = probeResult;
    short y, x;

    for (y = 5; y < 31; y++) {
        if (y > 5)
            *p++ = '/';
        for (x = 8; x < 17; x++)
            p = probeHex(p, base[(y + origin.v) * rowBytes + x + origin.h / 8], 2);
    }
    *p = '\0';
    probe("bits", name, probeResult);
}

static void draw(int how)
{
    Rect dest, view;
    TEHandle te;

    TextFont(4);
    TextSize(9);
    TextFace(bold);
    PenNormal();
    MoveTo(96, 7);
    LineTo(88, 28);
    SetRect(&dest, 94, 13, 121, 25);
    SetRect(&view, 92, 13, 124, 24);
    te = TENew(&dest, &view);
    if (how == 0) {
        HidePen();
        TEInsert("42", 2, te);
        ShowPen();
        TEUpdate(&dest, te);
    } else if (how == 1) {
        TEInsert("42", 2, te);
        TEUpdate(&dest, te);
    } else {
        TESetText("42", 2, te);
        TEUpdate(&dest, te);
    }
    TEDispose(te);
}

static void offscreen(const char *name, int how)
{
    GrafPort port;
    GrafPtr saved;
    Rect r;
    Point origin = { 0, 0 };

    GetPort(&saved);
    memset(bits, 0, sizeof bits);
    OpenPort(&port);
    port.portBits.baseAddr = (Ptr)bits;
    port.portBits.rowBytes = ROWBYTES;
    SetRect(&port.portBits.bounds, 0, 0, 512, 342);
    SetRect(&r, 0, 0, 124, 273);
    port.portRect = r;
    RectRgn(port.visRgn, &r);
    RectRgn(port.clipRgn, &r);
    EraseRect(&r);
    draw(how);
    record(name, bits, ROWBYTES, origin);
    ClosePort(&port);
    SetPort(saved);
}

int main(void)
{
    WindowPtr w;
    Rect bounds;
    Point origin;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pteoffscreen.out");
    offscreen("game", 0);
    offscreen("shown", 1);
    offscreen("update", 2);
    SetRect(&bounds, 64, 60, 300, 330);
    w = NewWindow(0, &bounds, (ConstStringPtr)"\pFigures", true, 2, (WindowPtr)-1L, false, 0);
    SetPort(w);
    EraseRect(&w->portRect);
    draw(2);
    origin.h = 64;
    origin.v = 60;
    record("window", (unsigned char *)qd.screenBits.baseAddr, 64, origin);
    probeEnd();
    return 0;
}
