/*
 * Text in srcCopy: which box its white covers. A bitmap 128 by 40 is
 * painted black, a string drawn in srcCopy at (4, 20), and each row's
 * first and last white pixel recorded.
 *
 * * `box` args `family-size-face-string`: for each row 0 to 39 with any
 *   white, `row:first-last`, joined by spaces; then the pen's h.
 */

#include "probe.h"

#define WIDTH 128
#define HEIGHT 40
#define ROW (WIDTH / 8)

static unsigned char *store;
static BitMap bits;
static GrafPort port;
static Rect all;

static int white(short x, short y)
{
    return !(store[y * ROW + (x >> 3)] & (0x80 >> (x & 7)));
}

static void one(short family, short size, short face, const char *s)
{
    unsigned char text[32];
    short i, y, x, first, last;
    Point pen;
    char *p;

    for (i = 0; s[i]; i++)
        text[i + 1] = s[i];
    text[0] = i;
    TextFont(family);
    TextSize(size);
    TextFace(face);
    TextMode(srcCopy);
    FillRect(&all, &qd.black);
    MoveTo(4, 20);
    DrawString(text);
    GetPen(&pen);

    p = probeNumber(probeArgs, family);
    *p++ = '-';
    p = probeNumber(p, size);
    *p++ = '-';
    p = probeNumber(p, face);
    *p++ = '-';
    for (i = 0; s[i]; i++)
        *p++ = s[i];
    *p = '\0';
    p = probeResult;
    for (y = 0; y < HEIGHT; y++) {
        first = -1;
        for (x = 0; x < WIDTH; x++)
            if (white(x, y)) {
                if (first < 0)
                    first = x;
                last = x;
            }
        if (first < 0)
            continue;
        p = probeNumber(p, y);
        *p++ = ':';
        p = probeNumber(p, first);
        *p++ = '-';
        p = probeNumber(p, last);
        *p++ = ' ';
    }
    p = probeNumber(p, pen.h);
    probe("box", probeArgs, probeResult);
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\ptextcopy.out");

    store = (unsigned char *)NewPtrClear((long)ROW * HEIGHT);
    bits.baseAddr = (Ptr)store;
    bits.rowBytes = ROW;
    SetRect(&bits.bounds, 0, 0, WIDTH, HEIGHT);
    all = bits.bounds;
    OpenPort(&port);
    SetPortBits(&bits);
    PortSize(WIDTH, HEIGHT);
    RectRgn(port.visRgn, &all);
    ClipRect(&all);

    one(3, 12, 0, "Absynth");
    one(3, 12, 0, "ace");
    one(3, 12, 0, "Ab");
    one(3, 12, 1, "Absynth");
    one(3, 9, 0, "Absynth");
    one(3, 14, 0, "Absynth");
    one(0, 12, 0, "Absynth");
    one(20, 12, 0, "Absynth");
    one(4, 9, 0, "Absynth");
    one(2, 12, 0, "Absynth");

    ClosePort(&port);
    probeEnd();
    return 0;
}
