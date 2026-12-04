/*
 * A clip region whose bounding box is not its scanlines' -- as Virtus VR
 * draws with thePort nil, its regions read from low memory: whether
 * QuickDraw goes by the box or the scanlines.
 *
 * A port on the screen; its clip region made by hand: scanlines for the
 * rect (10, 10, 50, 50) (top left bottom right), 28 bytes, then the box
 * the case names written over. The rect (0, 0, 100, 100) erased, then
 * painted black through it.
 *
 * * `paint` args the case: the black pixels in (0, 0, 100, 100); then the
 *   box of those (top,left,bottom,right), `-` none.
 *   - `true`: the box (10, 10, 50, 50); `empty`: (0, 0, 0, 0);
 *   - `inverted`: (0, -1, -1, 64), Virtus's; `small`: (20, 20, 30, 30);
 *   - `large`: (0, 0, 90, 90); `rect`: a rect region of (20, 20, 30, 30),
 *     10 bytes.
 */

#include "probe.h"

static GrafPort port;

static void run(const char *name, short t, short l, short b, short r, int rect)
{
    Handle h = NewHandle(28);
    short *w = (short *)*h;
    Rect area;
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    long n = 0;
    short x, y, mt = 999, ml = 999, mb = -1, mr = -1;
    char *p = probeResult;
    RgnHandle saved = port.clipRgn;

    w[0] = rect ? 10 : 28;
    w[1] = t; w[2] = l; w[3] = b; w[4] = r;
    w[5] = 10; w[6] = 10; w[7] = 50; w[8] = 0x7FFF;
    w[9] = 50; w[10] = 10; w[11] = 50; w[12] = 0x7FFF;
    w[13] = 0x7FFF;
    SetPort(&port);
    SetRect(&area, 0, 0, 100, 100);
    port.clipRgn = saved;
    EraseRect(&area);
    port.clipRgn = (RgnHandle)h;
    PaintRect(&area);
    port.clipRgn = saved;
    for (y = 0; y < 100; y++)
        for (x = 0; x < 100; x++)
            if (base[y * 64 + (x >> 3)] & (0x80 >> (x & 7))) {
                n++;
                if (y < mt) mt = y;
                if (x < ml) ml = x;
                if (y + 1 > mb) mb = y + 1;
                if (x + 1 > mr) mr = x + 1;
            }
    p = probeNumber(p, n);
    *p++ = ' ';
    if (n == 0)
        *p++ = '-';
    else {
        p = probeNumber(p, mt); *p++ = ',';
        p = probeNumber(p, ml); *p++ = ',';
        p = probeNumber(p, mb); *p++ = ',';
        p = probeNumber(p, mr);
    }
    *p = '\0';
    probe("paint", name, probeResult);
    DisposeHandle(h);
}

int main(void)
{
    probeInitToolbox();
    HideCursor();
    probeOpen("\prgnbox.out");
    OpenPort(&port);
    run("true", 10, 10, 50, 50, 0);
    run("empty", 0, 0, 0, 0, 0);
    run("inverted", 0, -1, -1, 64, 0);
    run("small", 20, 20, 30, 30, 0);
    run("large", 0, 0, 90, 90, 0);
    run("rect", 20, 20, 30, 30, 1);
    probeEnd();
    return 0;
}
