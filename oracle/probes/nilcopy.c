/*
 * CopyBits with thePort nil, as Virtus VR calls it -- screen to screen,
 * after SetPort(nil): whether the menu bar is kept.
 *
 * A port on the screen paints (100, 100, 140, 200) (top left bottom
 * right) black; the menu bar's rows are left as drawn. Then thePort nil,
 * and the black rect copied (srcCopy) to the case's place; thePort the
 * port again.
 *
 * * `copy` args the case: the black pixels in the destination rect, then
 *   those in its rows above 20 (the menu bar's).
 *   - `top`: to (0, 0, 40, 100); `low`: to (200, 300, 240, 400);
 *   - `port`: `top` with the port current, not nil.
 */

#include "probe.h"

static GrafPort port;

static void run(const char *name, short t, short l, int nilport)
{
    Rect src, dst;
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    long n = 0, m = 0;
    short x, y;
    char *p = probeResult;

    SetPort(&port);
    SetRect(&src, 100, 100, 200, 140);
    PaintRect(&src);
    SetRect(&dst, l, t, l + 100, t + 40);
    if (nilport)
        SetPort(0);
    CopyBits(&qd.screenBits, &qd.screenBits, &src, &dst, srcCopy, 0);
    SetPort(&port);
    for (y = dst.top; y < dst.bottom; y++)
        for (x = dst.left; x < dst.right; x++)
            if (base[y * 64 + (x >> 3)] & (0x80 >> (x & 7))) {
                n++;
                if (y < 20)
                    m++;
            }
    p = probeNumber(p, n);
    *p++ = ' ';
    p = probeNumber(p, m);
    *p = '\0';
    probe("copy", name, probeResult);
}

int main(void)
{
    probeInitToolbox();
    HideCursor();
    probeOpen("\pnilcopy.out");
    OpenPort(&port);
    run("top", 0, 0, 1);
    run("low", 200, 300, 1);
    run("port", 0, 0, 0);
    probeEnd();
    return 0;
}
