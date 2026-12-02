/*
 * QuickDraw's ovals and lines, swept: enough of each that the rule which
 * makes them can be told from the rules that only nearly do.
 *
 * * `oval`: PaintOval of every size from 1x1 to 24x24, and some long and
 *   large ones, each at (0,0) in an off-screen bitmap of 128 by 64. The
 *   record is each row's span, as its insets from the rectangle's left and
 *   right edges: `l0,l1,...;r0,r1,...`, a row with nothing `-`.
 * * `line`: a 1x1 line from (40,30) to each point of the square 30 around
 *   it -- every slope, both ways -- and from each of those points back to
 *   (40,30). The record is each row's span drawn, `row:first-last`, rows
 *   joined by spaces.
 */

#include "probe.h"

#define WIDTH 128
#define HEIGHT 64
#define ROW (WIDTH / 8)

static unsigned char store[ROW * HEIGHT];
static BitMap bits;
static GrafPort port;
static Rect all;

static int on(short x, short y)
{
    return (store[y * ROW + (x >> 3)] & (0x80 >> (x & 7))) != 0;
}

static void ovalCase(short w, short h)
{
    Rect r;
    short x, y, first;
    char *p = probeArgs;
    char *q;

    EraseRect(&all);
    SetRect(&r, 0, 0, w, h);
    PaintOval(&r);

    p = probeNumber(p, w);
    *p++ = 'x';
    probeNumber(p, h);

    q = probeResult;
    for (y = 0; y < h; y++) {
        for (x = 0; x < w && !on(x, y); x++)
            ;
        if (y)
            *q++ = ',';
        if (x == w)
            *q++ = '-';
        else
            q = probeNumber(q, x);
    }
    *q++ = ';';
    for (y = 0; y < h; y++) {
        for (x = w - 1; x >= 0 && !on(x, y); x--)
            ;
        if (y)
            *q++ = ',';
        if (x < 0)
            *q++ = '-';
        else
            q = probeNumber(q, w - 1 - x);
    }
    *q = '\0';
    probe("oval", probeArgs, probeResult);
    (void)first;
}

static void lineCase(short h1, short v1, short h2, short v2)
{
    short x, y, first, last;
    char *p = probeArgs;
    char *q = probeResult;

    EraseRect(&all);
    MoveTo(h1, v1);
    LineTo(h2, v2);

    p = probeNumber(p, h1);
    *p++ = ',';
    p = probeNumber(p, v1);
    *p++ = '-';
    p = probeNumber(p, h2);
    *p++ = ',';
    probeNumber(p, v2);

    for (y = 0; y < HEIGHT; y++) {
        first = last = -1;
        for (x = 0; x < WIDTH; x++)
            if (on(x, y)) {
                if (first < 0)
                    first = x;
                last = x;
            }
        if (first < 0)
            continue;
        if (q != probeResult)
            *q++ = ' ';
        q = probeNumber(q, y);
        *q++ = ':';
        q = probeNumber(q, first);
        *q++ = '-';
        q = probeNumber(q, last);
    }
    *q = '\0';
    probe("line", probeArgs, probeResult);
}

int main(void)
{
    short w, h, i;
    static const short big[][2] = {
        { 59, 34 }, { 57, 32 }, { 53, 30 }, { 64, 20 }, { 20, 64 }, { 3, 60 }, { 100, 7 },
        { 31, 47 }, { 47, 31 }, { 99, 63 }, { 40, 40 }, { 33, 33 }, { 127, 64 }, { 26, 50 },
    };

    probeInitToolbox();
    probeOpen("\pshapes.out");

    bits.baseAddr = (Ptr)store;
    bits.rowBytes = ROW;
    SetRect(&bits.bounds, 0, 0, WIDTH, HEIGHT);
    all = bits.bounds;
    OpenPort(&port);
    SetPortBits(&bits);
    PortSize(WIDTH, HEIGHT);
    RectRgn(port.visRgn, &all);
    ClipRect(&all);

    for (h = 1; h <= 24; h++)
        for (w = 1; w <= 24; w++)
            ovalCase(w, h);
    for (i = 0; i < (short)(sizeof big / sizeof big[0]); i++)
        ovalCase(big[i][0], big[i][1]);

    for (i = -30; i <= 30; i++) {
        lineCase(40, 30, 40 + i, 0);
        lineCase(40, 30, 40 + i, 60);
        lineCase(40, 30, 10, 30 + i);
        lineCase(40, 30, 70, 30 + i);
        lineCase(40 + i, 0, 40, 30);
        lineCase(10, 30 + i, 40, 30);
    }

    ClosePort(&port);
    probeEnd();
    return 0;
}
