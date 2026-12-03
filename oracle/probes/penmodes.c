/*
 * PaintRect in each pen mode, 0 to 15 -- the source modes (srcCopy ...
 * notSrcBic) as well as the pattern modes -- with a gray pen pattern
 * ($AA55...), over a bitmap of rows $F0, in a port of its own.
 *
 * * `mode` args the mode: the bitmap's first two rows after (hex, 2 bytes
 *   each).
 * * `oval`, `rrect`, `rgn`, `frame`, `line` args the mode, 0 to 7 and 11:
 *   PaintOval, PaintRoundRect (8 by 8), PaintRgn (of the rectangle),
 *   FrameRect and a line from 0,0 to 15,15, pen 3 by 3 (LineTo), the same.
 */

#include "probe.h"

static unsigned short bits[16];

static void run(const char *fn, int mode, int shape)
{
    GrafPort port;
    BitMap bm;
    Rect r = { 0, 0, 16, 16 };
    Pattern gray;
    int i;
    char *p;

    for (i = 0; i < 16; i++)
        bits[i] = 0xF0F0;
    bm.baseAddr = (Ptr)bits;
    bm.rowBytes = 2;
    SetRect(&bm.bounds, 0, 0, 16, 16);
    OpenPort(&port);
    SetPortBits(&bm);
    PortSize(16, 16);
    RectRgn(port.visRgn, &r);
    ClipRect(&r);
    for (i = 0; i < 8; i++)
        gray.pat[i] = (i & 1) ? 0x55 : 0xAA;
    PenPat(&gray);
    PenMode(mode);
    switch (shape) {
    case 0: PaintRect(&r); break;
    case 1: PaintOval(&r); break;
    case 2: PaintRoundRect(&r, 8, 8); break;
    case 3: {
        RgnHandle h = NewRgn();
        RectRgn(h, &r);
        PaintRgn(h);
        DisposeRgn(h);
        break;
    }
    case 4: FrameRect(&r); break;
    case 5: PenSize(3, 3); MoveTo(0, 0); LineTo(15, 15); break;
    }
    ClosePort(&port);
    p = probeNumber(probeArgs, mode);
    *p = '\0';
    p = probeHex(probeResult, bits[0], 4);
    *p++ = ' ';
    p = probeHex(p, bits[1], 4);
    *p++ = ' ';
    p = probeHex(p, bits[8], 4);
    *p = '\0';
    probe(fn, probeArgs, probeResult);
}

int main(void)
{
    int m;

    probeInitToolbox();
    probeOpen("\ppenmodes.out");
    for (m = 0; m < 16; m++)
        run("mode", m, 0);
    {
        static const char *names[] = { "", "oval", "rrect", "rgn", "frame", "line" };
        int k;

        for (k = 1; k <= 5; k++) {
            for (m = 0; m < 8; m++)
                run(names[k], m, k);
            run(names[k], 11, k);
        }
    }
    probeEnd();
    return 0;
}
