/*
 * A port's own bottlenecks (`grafProcs`): which drawing calls go by them,
 * with what verb and shape, and whether anything is drawn when the
 * procedure draws nothing. The window's QDProcs come from SetStdProcs, then
 * `rectProc`, `rRectProc`, `ovalProc` and `rgnProc` are replaced by the
 * probe's own, which note each call; one case's `rectProc` passes the call
 * on to StdRect.
 *
 * * `calls` args the case: the calls noted, `kind:verb:top,left,bottom,right`
 *   each (`kind` r, q for a rounded rectangle, o, g for a region -- its
 *   bounding box), `;` between; then `/` and the black pixels of the
 *   case's 40-by-40 square after (it starts white; black for `EraseRect`,
 *   `EraseOval` and the TextEdit cases).
 */

#include "probe.h"
#include <string.h>

static WindowPtr w;
static Rect sq;
static char noted[400];
static char *at;
static Boolean passOn;

static void note(char kind, GrafVerb verb, const Rect *r)
{
    if (at - noted > 340)
        return;
    if (at != noted)
        *at++ = ';';
    *at++ = kind;
    *at++ = ':';
    at = probeNumber(at, verb);
    *at++ = ':';
    at = probeNumber(at, r->top);
    *at++ = ',';
    at = probeNumber(at, r->left);
    *at++ = ',';
    at = probeNumber(at, r->bottom);
    *at++ = ',';
    at = probeNumber(at, r->right);
    *at = '\0';
}

static pascal void myRect(GrafVerb verb, const Rect *r)
{
    note('r', verb, r);
    if (passOn)
        StdRect(verb, r);
}

static pascal void myRRect(GrafVerb verb, const Rect *r, short ow, short oh)
{
    note('q', verb, r);
}

static pascal void myOval(GrafVerb verb, const Rect *r)
{
    note('o', verb, r);
}

static pascal void myRgn(GrafVerb verb, RgnHandle rgn)
{
    note('g', verb, &(**rgn).rgnBBox);
}

static long blacks(void)
{
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    Point p;
    long n = 0;
    short x, y;

    p.h = sq.left;
    p.v = sq.top;
    LocalToGlobal(&p);
    for (y = p.v; y < p.v + 40; y++)
        for (x = p.h; x < p.h + 40; x++)
            if (base[y * 64 + (x >> 3)] & (0x80 >> (x & 7)))
                n++;
    return n;
}

enum { FRAME_RECT, PAINT_RECT, ERASE_RECT, INVERT_RECT, FILL_RECT, PAINT_ROUND, PAINT_OVAL,
       ERASE_OVAL, PAINT_RGN, TE_UPDATE, TE_INSERT, PASS_ON, CASES };

static const char *const names[] = { "FrameRect", "PaintRect", "EraseRect", "InvertRect",
    "FillRect", "PaintRoundRect", "PaintOval", "EraseOval", "PaintRgn", "TEUpdate",
    "TEInsert", "PaintRect-StdRect" };

static Boolean startsBlack(int c)
{
    return c == ERASE_RECT || c == ERASE_OVAL || c == TE_UPDATE || c == TE_INSERT;
}

static void act(int c)
{
    Rect r = sq, dest;
    RgnHandle rgn;
    TEHandle te;

    InsetRect(&r, 4, 4);
    switch (c) {
    case FRAME_RECT: FrameRect(&r); break;
    case PAINT_RECT: case PASS_ON: PaintRect(&r); break;
    case ERASE_RECT: EraseRect(&r); break;
    case INVERT_RECT: InvertRect(&r); break;
    case FILL_RECT: FillRect(&r, &qd.gray); break;
    case PAINT_ROUND: PaintRoundRect(&r, 8, 8); break;
    case PAINT_OVAL: PaintOval(&r); break;
    case ERASE_OVAL: EraseOval(&r); break;
    case PAINT_RGN:
        rgn = NewRgn();
        RectRgn(rgn, &r);
        PaintRgn(rgn);
        DisposeRgn(rgn);
        break;
    case TE_UPDATE:
    case TE_INSERT:
        dest = r;
        dest.left += 2;
        dest.right -= 3;
        te = TENew(&dest, &r);
        if (c == TE_UPDATE) {
            TESetText("WM", 2, te);
            TEUpdate(&dest, te);
        } else {
            TEInsert("WM", 2, te);
        }
        TEDispose(te);
        break;
    }
}

int main(void)
{
    static QDProcs procs;
    Rect bounds;
    int c;
    char *p;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pgrafprocs.out");
    SetRect(&bounds, 40, 60, 300, 200);
    w = NewWindow(0, &bounds, (ConstStringPtr)"\pProcs", true, 2, (WindowPtr)-1L, false, 0);
    SetPort(w);
    SetRect(&sq, 20, 20, 60, 60);
    SetStdProcs(&procs);
    procs.rectProc = myRect;
    procs.rRectProc = myRRect;
    procs.ovalProc = myOval;
    procs.rgnProc = myRgn;
    for (c = 0; c < CASES; c++) {
        w->grafProcs = 0;
        if (startsBlack(c))
            PaintRect(&sq);
        else
            EraseRect(&sq);
        at = noted;
        *at = '\0';
        passOn = c == PASS_ON;
        w->grafProcs = &procs;
        act(c);
        w->grafProcs = 0;
        p = probeResult;
        strcpy(p, noted);
        p += strlen(p);
        *p++ = '/';
        probeNumber(p, blacks());
        probe("calls", names[c], probeResult);
    }
    probeEnd();
    return 0;
}
