/*
 * What QuickDraw draws, bit for bit: each case drawn into an off-screen
 * bitmap of the probe's own -- 64 pixels by 40, 8 bytes a row -- erased
 * first, and recorded as its 320 bytes in hex, a row at a time from the top.
 *
 * The port is the probe's: OpenPort, then its bits the bitmap's
 * (SetPortBits), its rectangle the bitmap's (PortSize), its visible and
 * clip regions the bitmap's bounds. Each case starts from PenNormal, the
 * origin (0,0) and that clip.
 *
 * * `rect`: PaintRect, FrameRect (with pens of 1x1, 3x2 and wider than the
 *   rectangle), EraseRect inside a painted rectangle, InvertRect across one.
 * * `fill`: FillRect with each standard pattern, and gray over an odd
 *   rectangle -- where a pattern's rows and columns fall.
 * * `mode`: PaintRect in each of the eight pattern modes, gray, over a
 *   painted rectangle.
 * * `origin`: SetOrigin, then gray filled -- whether patterns move with it.
 * * `clip`: ClipRect smaller than what is painted.
 * * `line`: MoveTo and LineTo -- horizontal, vertical, each octant's
 *   slopes, a single point, backwards -- with pens of 1x1, 2x3 and 4x1.
 * * `oval`: PaintOval and FrameOval, small and large, round and long.
 * * `rgn`: PaintRgn and FrameRgn of an L, and FrameRgn with a 2x2 pen.
 */

#include "rgnprobe.h"

#define WIDTH 64
#define HEIGHT 40
#define ROW 8

static unsigned char store[ROW * HEIGHT];
static BitMap bits;
static GrafPort port;
static Rect all;

static void fresh(void)
{
    SetOrigin(0, 0);
    PenNormal();
    ClipRect(&all);
    EraseRect(&all);
}

static void dump(const char *function, const char *args)
{
    char *p = probeResult;
    short i;

    for (i = 0; i < ROW * HEIGHT; i++)
        p = probeHex(p, store[i], 2);
    probe(function, args, probeResult);
}

static void rect(Rect *r, short left, short top, short right, short bottom)
{
    SetRect(r, left, top, right, bottom);
}

static void line(const char *args, short h1, short v1, short h2, short v2, short pw, short ph)
{
    fresh();
    PenSize(pw, ph);
    MoveTo(h1, v1);
    LineTo(h2, v2);
    dump("line", args);
}

int main(void)
{
    Rect r, s;
    RgnHandle l, b;
    short mode;
    static const char *modes[8] = {
        "patCopy", "patOr", "patXor", "patBic", "notPatCopy", "notPatOr", "notPatXor", "notPatBic"
    };

    probeInitToolbox();
    probeOpen("\pdrawing.out");

    bits.baseAddr = (Ptr)store;
    bits.rowBytes = ROW;
    SetRect(&bits.bounds, 0, 0, WIDTH, HEIGHT);
    all = bits.bounds;
    OpenPort(&port);
    SetPortBits(&bits);
    PortSize(WIDTH, HEIGHT);
    RectRgn(port.visRgn, &all);

    rect(&r, 10, 5, 50, 30);

    fresh();
    PaintRect(&r);
    dump("rect", "paint");
    fresh();
    FrameRect(&r);
    dump("rect", "frame");
    fresh();
    PenSize(3, 2);
    FrameRect(&r);
    dump("rect", "frame-3x2");
    fresh();
    PenSize(30, 30);
    FrameRect(&r);
    dump("rect", "frame-wide-pen");
    fresh();
    PaintRect(&r);
    rect(&s, 20, 10, 40, 20);
    EraseRect(&s);
    dump("rect", "erase");
    fresh();
    PaintRect(&r);
    rect(&s, 0, 15, 30, 38);
    InvertRect(&s);
    dump("rect", "invert");
    fresh();
    rect(&s, 30, 20, 20, 10);
    PaintRect(&s);
    dump("rect", "inverted");

    fresh();
    FillRect(&r, &qd.gray);
    dump("fill", "gray");
    fresh();
    FillRect(&r, &qd.ltGray);
    dump("fill", "ltGray");
    fresh();
    FillRect(&r, &qd.dkGray);
    dump("fill", "dkGray");
    fresh();
    rect(&s, 3, 7, 29, 21);
    FillRect(&s, &qd.ltGray);
    dump("fill", "ltGray-odd");

    for (mode = patCopy; mode <= notPatBic; mode++) {
        fresh();
        rect(&s, 0, 0, 32, 40);
        PaintRect(&s);
        PenPat(&qd.gray);
        PenMode(mode);
        PaintRect(&r);
        dump("mode", modes[mode - patCopy]);
    }

    fresh();
    SetOrigin(3, 5);
    rect(&s, 3, 5, 40, 30);
    FillRect(&s, &qd.ltGray);
    dump("origin", "ltGray-3-5");
    fresh();
    SetOrigin(-10, 2);
    PaintRect(&r);
    dump("origin", "paint--10-2");

    fresh();
    rect(&s, 20, 0, 40, 40);
    ClipRect(&s);
    PaintRect(&r);
    dump("clip", "paint");

    line("h", 5, 10, 50, 10, 1, 1);
    line("v", 10, 5, 10, 35, 1, 1);
    line("diag", 5, 5, 35, 35, 1, 1);
    line("shallow", 2, 5, 60, 20, 1, 1);
    line("steep", 10, 2, 25, 38, 1, 1);
    line("shallow-up", 2, 30, 60, 12, 1, 1);
    line("steep-back", 40, 2, 30, 38, 1, 1);
    line("back", 50, 20, 5, 10, 1, 1);
    line("point", 20, 20, 20, 20, 1, 1);
    line("h-2x3", 5, 10, 50, 10, 2, 3);
    line("diag-2x3", 5, 5, 35, 30, 2, 3);
    line("shallow-4x1", 2, 5, 60, 20, 4, 1);
    line("steep-4x1", 10, 2, 25, 30, 4, 1);

    fresh();
    rect(&s, 5, 5, 25, 25);
    PaintOval(&s);
    dump("oval", "paint-20");
    fresh();
    FrameOval(&s);
    dump("oval", "frame-20");
    fresh();
    rect(&s, 2, 3, 61, 37);
    PaintOval(&s);
    dump("oval", "paint-long");
    fresh();
    FrameOval(&s);
    dump("oval", "frame-long");
    fresh();
    rect(&s, 10, 10, 15, 17);
    PaintOval(&s);
    dump("oval", "paint-small");
    fresh();
    PenSize(3, 2);
    rect(&s, 2, 3, 61, 37);
    FrameOval(&s);
    dump("oval", "frame-long-3x2");

    l = NewRgn();
    b = NewRgn();
    SetRectRgn(l, 5, 5, 15, 35);
    SetRectRgn(b, 5, 25, 45, 35);
    UnionRgn(l, b, l);
    fresh();
    PaintRgn(l);
    dump("rgn", "paint-l");
    fresh();
    FrameRgn(l);
    dump("rgn", "frame-l");
    fresh();
    PenSize(2, 2);
    FrameRgn(l);
    dump("rgn", "frame-l-2x2");

    ClosePort(&port);
    probeEnd();
    return 0;
}
