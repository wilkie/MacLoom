/*
 * CopyBits, bit for bit. A source bitmap of 32 by 16, its bits made by a
 * fixed sequence (so no shape hides an error), copied into the probe's port's
 * bitmap of 64 by 40, which is filled with gray first; each record is that
 * bitmap's 320 bytes in hex, a row at a time from the top.
 *
 * * `mode`: the whole source, same size, in each of the eight source modes.
 * * `align`: source and destination at odd bit offsets.
 * * `edge`: a source rectangle past its bitmap's edge; a destination past
 *   its bitmap's.
 * * `clip`: a mask region (an L); the port's clip rectangle; a destination
 *   that is not the port's bitmap, the port's clip small -- whether the
 *   port's clip is applied to it.
 * * `scale`: the source stretched to 48x24, 64x32, 16x8, 20x10, 7x23 and
 *   33x15.
 * * `overlap`: a copy within the port's own bitmap, overlapping, moved
 *   down, up, left and right.
 */

#include "rgnprobe.h"

#define WIDTH 64
#define HEIGHT 40
#define ROW 8
#define SW 32
#define SH 16
#define SROW 4

static unsigned char store[ROW * HEIGHT];
static unsigned char other[ROW * HEIGHT];
static unsigned char source[SROW * SH];
static BitMap bits, otherBits, sourceBits;
static GrafPort port;
static Rect all;

static void dumpOf(const char *function, const char *args, const unsigned char *bytes)
{
    char *p = probeResult;
    short i;

    for (i = 0; i < ROW * HEIGHT; i++)
        p = probeHex(p, bytes[i], 2);
    probe(function, args, probeResult);
}

static void dump(const char *function, const char *args)
{
    dumpOf(function, args, store);
}

static void fresh(void)
{
    PenNormal();
    ClipRect(&all);
    FillRect(&all, &qd.gray);
}

/* The source's bits: a fixed linear congruential sequence. */
static void makeSource(void)
{
    unsigned long seed = 12345;
    short i;

    for (i = 0; i < SROW * SH; i++) {
        seed = seed * 1103515245UL + 12345UL;
        source[i] = (unsigned char)(seed >> 16);
    }
}

static void copy(short sl, short st, short sr, short sb, short dl, short dt, short dr, short db, short mode, RgnHandle mask)
{
    Rect s, d;

    SetRect(&s, sl, st, sr, sb);
    SetRect(&d, dl, dt, dr, db);
    CopyBits(&sourceBits, &port.portBits, &s, &d, mode, mask);
}

int main(void)
{
    short mode;
    Rect r, s, d;
    RgnHandle l, b;
    static const char *modes[8] = {
        "srcCopy", "srcOr", "srcXor", "srcBic", "notSrcCopy", "notSrcOr", "notSrcXor", "notSrcBic"
    };

    probeInitToolbox();
    probeOpen("\pcopybits.out");
    makeSource();

    sourceBits.baseAddr = (Ptr)source;
    sourceBits.rowBytes = SROW;
    SetRect(&sourceBits.bounds, 0, 0, SW, SH);
    otherBits.baseAddr = (Ptr)other;
    otherBits.rowBytes = ROW;
    SetRect(&otherBits.bounds, 0, 0, WIDTH, HEIGHT);
    bits.baseAddr = (Ptr)store;
    bits.rowBytes = ROW;
    SetRect(&bits.bounds, 0, 0, WIDTH, HEIGHT);
    all = bits.bounds;
    OpenPort(&port);
    SetPortBits(&bits);
    PortSize(WIDTH, HEIGHT);
    RectRgn(port.visRgn, &all);

    for (mode = srcCopy; mode <= notSrcBic; mode++) {
        fresh();
        copy(0, 0, SW, SH, 8, 8, 8 + SW, 8 + SH, mode, 0);
        dump("mode", modes[mode]);
    }

    fresh();
    copy(0, 0, SW, SH, 3, 5, 3 + SW, 5 + SH, srcCopy, 0);
    dump("align", "dst-3");
    fresh();
    copy(5, 2, 29, 14, 11, 7, 35, 19, srcCopy, 0);
    dump("align", "src-5-dst-11");
    fresh();
    copy(7, 0, 30, 16, 1, 1, 24, 17, srcXor, 0);
    dump("align", "src-7-dst-1-xor");

    fresh();
    copy(-8, -4, 24, 12, 10, 10, 42, 26, srcCopy, 0);
    dump("edge", "src-past-top-left");
    fresh();
    copy(16, 8, 48, 24, 10, 10, 42, 26, srcCopy, 0);
    dump("edge", "src-past-bottom-right");
    fresh();
    copy(0, 0, SW, SH, 48, 30, 48 + SW, 30 + SH, srcCopy, 0);
    dump("edge", "dst-past-bottom-right");
    fresh();
    copy(0, 0, SW, SH, -10, -6, -10 + SW, -6 + SH, srcCopy, 0);
    dump("edge", "dst-past-top-left");

    l = NewRgn();
    b = NewRgn();
    SetRectRgn(l, 8, 8, 20, 24);
    SetRectRgn(b, 8, 18, 40, 24);
    UnionRgn(l, b, l);
    fresh();
    copy(0, 0, SW, SH, 8, 8, 8 + SW, 8 + SH, srcCopy, l);
    dump("clip", "mask-l");
    fresh();
    SetRect(&r, 12, 10, 30, 20);
    ClipRect(&r);
    copy(0, 0, SW, SH, 8, 8, 8 + SW, 8 + SH, srcCopy, 0);
    dump("clip", "cliprect");
    fresh();
    SetRect(&r, 12, 10, 30, 20);
    ClipRect(&r);
    for (mode = 0; mode < ROW * HEIGHT; mode++)
        other[mode] = 0;
    SetRect(&s, 0, 0, SW, SH);
    SetRect(&d, 8, 8, 8 + SW, 8 + SH);
    CopyBits(&sourceBits, &otherBits, &s, &d, srcCopy, 0);
    dumpOf("clip", "not-port-bits", other);

    fresh();
    copy(0, 0, SW, SH, 4, 4, 52, 28, srcCopy, 0);
    dump("scale", "48x24");
    fresh();
    copy(0, 0, SW, SH, 0, 4, 64, 36, srcCopy, 0);
    dump("scale", "64x32");
    fresh();
    copy(0, 0, SW, SH, 10, 10, 26, 18, srcCopy, 0);
    dump("scale", "16x8");
    fresh();
    copy(0, 0, SW, SH, 10, 10, 30, 20, srcCopy, 0);
    dump("scale", "20x10");
    fresh();
    copy(0, 0, SW, SH, 10, 5, 17, 28, srcCopy, 0);
    dump("scale", "7x23");
    fresh();
    copy(0, 0, SW, SH, 10, 10, 43, 25, srcCopy, 0);
    dump("scale", "33x15");
    fresh();
    copy(0, 0, SW, SH, 5, 5, 53, 29, srcXor, 0);
    dump("scale", "48x24-xor");

    /* Within the port's bitmap: the source copied in first, then moved. */
    fresh();
    copy(0, 0, SW, SH, 8, 8, 8 + SW, 8 + SH, srcCopy, 0);
    SetRect(&s, 8, 8, 8 + SW, 8 + SH);
    SetRect(&d, 8, 13, 8 + SW, 13 + SH);
    CopyBits(&port.portBits, &port.portBits, &s, &d, srcCopy, 0);
    dump("overlap", "down-5");
    fresh();
    copy(0, 0, SW, SH, 8, 8, 8 + SW, 8 + SH, srcCopy, 0);
    SetRect(&d, 8, 3, 8 + SW, 3 + SH);
    CopyBits(&port.portBits, &port.portBits, &s, &d, srcCopy, 0);
    dump("overlap", "up-5");
    fresh();
    copy(0, 0, SW, SH, 8, 8, 8 + SW, 8 + SH, srcCopy, 0);
    SetRect(&d, 3, 8, 3 + SW, 8 + SH);
    CopyBits(&port.portBits, &port.portBits, &s, &d, srcCopy, 0);
    dump("overlap", "left-5");
    fresh();
    copy(0, 0, SW, SH, 8, 8, 8 + SW, 8 + SH, srcCopy, 0);
    SetRect(&d, 21, 8, 21 + SW, 8 + SH);
    CopyBits(&port.portBits, &port.portBits, &s, &d, srcCopy, 0);
    dump("overlap", "right-13");

    ClosePort(&port);
    probeEnd();
    return 0;
}
