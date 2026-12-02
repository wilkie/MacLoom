/*
 * What a hidden pen stops: each drawing call made between HidePen and
 * ShowPen, on a square painted beforehand (black for the calls that clear,
 * white for the rest), and the square's black pixels counted after.
 * Mechanical Anarchy hides the pen around TEInsert and draws the text by
 * TEUpdate after.
 *
 * * `drawn` args the call: the black pixels of its 32-by-32 square, after
 *   the call with the pen hidden; then, after `/`, the same with the pen
 *   shown -- so the call's own effect is seen beside it.
 */

#include "probe.h"
#include <string.h>

static WindowPtr w;
static Rect sq;

enum { ERASE_RECT, FILL_RECT, INVERT_RECT, PAINT_RECT, FRAME_RECT, ERASE_OVAL,
       PAINT_OVAL, LINE_TO, DRAW_STRING, DRAW_CHAR, COPY_BITS, ERASE_RGN, TE_INSERT,
       TE_UPDATE, CALLS };

static const char *const names[] = { "EraseRect", "FillRect", "InvertRect", "PaintRect",
    "FrameRect", "EraseOval", "PaintOval", "LineTo", "DrawString", "DrawChar", "CopyBits",
    "EraseRgn", "TEInsert", "TEUpdate" };

static Boolean clears(int c)
{
    return c == ERASE_RECT || c == ERASE_OVAL || c == ERASE_RGN || c == TE_INSERT
        || c == TE_UPDATE;
}

static long blacks(void)
{
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    Point at;
    long n = 0;
    short x, y;

    at.h = sq.left;
    at.v = sq.top;
    LocalToGlobal(&at);
    for (y = at.v; y < at.v + 32; y++)
        for (x = at.h; x < at.h + 32; x++)
            if (base[y * 64 + (x >> 3)] & (0x80 >> (x & 7)))
                n++;
    return n;
}

static void act(int c)
{
    static Pattern gray = { { 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55 } };
    static BitMap src;
    static unsigned short bits[32 * 2];
    Rect r = sq;
    RgnHandle rgn;
    TEHandle te;
    int i;

    switch (c) {
    case ERASE_RECT: EraseRect(&r); break;
    case FILL_RECT: FillRect(&r, &gray); break;
    case INVERT_RECT: InvertRect(&r); break;
    case PAINT_RECT: PaintRect(&r); break;
    case FRAME_RECT: FrameRect(&r); break;
    case ERASE_OVAL: EraseOval(&r); break;
    case PAINT_OVAL: PaintOval(&r); break;
    case LINE_TO: MoveTo(r.left, r.top); LineTo(r.right - 1, r.bottom - 1); break;
    case DRAW_STRING: MoveTo(r.left + 2, r.top + 20); DrawString("\pWM"); break;
    case DRAW_CHAR: MoveTo(r.left + 2, r.top + 20); DrawChar('W'); break;
    case COPY_BITS:
        for (i = 0; i < 64; i++)
            bits[i] = 0xFFFF;
        src.baseAddr = (Ptr)bits;
        src.rowBytes = 4;
        SetRect(&src.bounds, 0, 0, 32, 16);
        SetRect(&r, 0, 0, 32, 16);
        {
            Rect d = sq;
            d.bottom = d.top + 16;
            CopyBits(&src, &w->portBits, &r, &d, srcCopy, 0);
        }
        break;
    case ERASE_RGN:
        rgn = NewRgn();
        RectRgn(rgn, &r);
        EraseRgn(rgn);
        DisposeRgn(rgn);
        break;
    case TE_INSERT:
    case TE_UPDATE:
        te = TENew(&r, &r);
        if (c == TE_INSERT) {
            TEInsert("WM", 2, te);
        } else {
            TESetText("WM", 2, te);
            TEUpdate(&r, te);
        }
        TEDispose(te);
        break;
    }
}

static void one(int c)
{
    long hidden, shown;
    char *p;

    if (clears(c))
        PaintRect(&sq);
    else
        EraseRect(&sq);
    HidePen();
    act(c);
    ShowPen();
    hidden = blacks();
    if (clears(c))
        PaintRect(&sq);
    else
        EraseRect(&sq);
    act(c);
    shown = blacks();
    p = probeNumber(probeResult, hidden);
    *p++ = '/';
    probeNumber(p, shown);
    probe("drawn", names[c], probeResult);
}

int main(void)
{
    Rect bounds;
    int c;

    probeInitToolbox();
    HideCursor();
    probeOpen("\phidepen.out");
    SetRect(&bounds, 40, 60, 300, 200);
    w = NewWindow(0, &bounds, (ConstStringPtr)"\pPen", true, 2, (WindowPtr)-1L, false, 0);
    SetPort(w);
    SetRect(&sq, 20, 20, 52, 52);
    for (c = 0; c < CALLS; c++)
        one(c);
    probeEnd();
    return 0;
}
