/*
 * QuickDraw's regions, as bytes (rgnprobe.h): what each call leaves in its
 * destination, and the Booleans the tests answer.
 *
 * * `rect`: SetRectRgn of an ordinary, a flat and an inverted rectangle;
 *   RectRgn; SetEmptyRgn; NewRgn as it comes.
 * * `union`, `sect`, `diff`, `xor`: two overlapping rectangles, two apart,
 *   two touching, one inside another, a region with itself, and with an
 *   empty region -- the shapes a window manager makes.
 * * `chain`: an L shape (a union) then cut (a difference), unioned with a
 *   third, so the data has many scan lines.
 * * `offset`, `inset`: a rectangle and the L moved and shrunk; inset past
 *   nothing, and outward (negative).
 * * `open`: OpenRgn, FrameRect, CloseRgn -- one rectangle, two overlapping
 *   (the overlap is XORed out), two apart.
 * * `empty`, `equal`, `ptin`, `rectin`: the tests, at the edges.
 * * `copy`: CopyRgn of the L.
 */

#include "rgnprobe.h"

static RgnHandle a, b, d, l;

static void rect(RgnHandle h, short top, short left, short bottom, short right)
{
    SetRectRgn(h, left, top, right, bottom);
}

static void boolean(const char *function, const char *args, Boolean answer)
{
    probe(function, args, answer ? "1" : "0");
}

typedef pascal void (*Op)(RgnHandle, RgnHandle, RgnHandle);

static void both(const char *function, Op op)
{
    rect(a, 10, 10, 50, 50);
    rect(b, 30, 30, 70, 70);
    op(a, b, d);
    rgnRecord(function, "overlap", d);

    rect(b, 60, 60, 80, 80);
    op(a, b, d);
    rgnRecord(function, "apart", d);

    rect(b, 10, 50, 50, 90);
    op(a, b, d);
    rgnRecord(function, "touching", d);

    rect(b, 20, 20, 30, 30);
    op(a, b, d);
    rgnRecord(function, "inside", d);

    op(a, a, d);
    rgnRecord(function, "itself", d);

    SetEmptyRgn(b);
    op(a, b, d);
    rgnRecord(function, "empty", d);

    op(l, a, d);
    rgnRecord(function, "l-shape", d);
}

/* The trap glue as function pointers: the traps are inline words. */
static pascal void unionOp(RgnHandle x, RgnHandle y, RgnHandle z) { UnionRgn(x, y, z); }
static pascal void sectOp(RgnHandle x, RgnHandle y, RgnHandle z) { SectRgn(x, y, z); }
static pascal void diffOp(RgnHandle x, RgnHandle y, RgnHandle z) { DiffRgn(x, y, z); }
static pascal void xorOp(RgnHandle x, RgnHandle y, RgnHandle z) { XorRgn(x, y, z); }

int main(void)
{
    Rect r;
    Point pt;
    RgnHandle e;

    probeInitToolbox();
    probeOpen("\pregions.out");

    a = NewRgn();
    b = NewRgn();
    d = NewRgn();
    l = NewRgn();
    e = NewRgn();

    rgnRecord("rect", "new", a);
    rect(a, 10, 20, 30, 40);
    rgnRecord("rect", "set", a);
    rect(a, 10, 20, 10, 40);
    rgnRecord("rect", "flat", a);
    rect(a, 30, 40, 10, 20);
    rgnRecord("rect", "inverted", a);
    SetRect(&r, 5, 6, 7, 8);
    RectRgn(a, &r);
    rgnRecord("rect", "rectrgn", a);
    SetEmptyRgn(a);
    rgnRecord("rect", "setempty", a);

    /* The L: a tall bar and a foot. */
    rect(a, 0, 0, 100, 20);
    rect(b, 80, 0, 100, 60);
    UnionRgn(a, b, l);
    rgnRecord("chain", "l", l);
    rect(b, 40, 5, 50, 15);
    DiffRgn(l, b, d);
    rgnRecord("chain", "l-holed", d);
    rect(b, 10, 30, 30, 50);
    UnionRgn(d, b, d);
    rgnRecord("chain", "l-holed-island", d);

    both("union", unionOp);
    both("sect", sectOp);
    both("diff", diffOp);
    both("xor", xorOp);

    rect(a, 10, 10, 50, 50);
    OffsetRgn(a, 5, -3);
    rgnRecord("offset", "rect", a);
    CopyRgn(l, d);
    OffsetRgn(d, -10, 20);
    rgnRecord("offset", "l", d);

    rect(a, 10, 10, 50, 50);
    InsetRgn(a, 5, 10);
    rgnRecord("inset", "rect", a);
    rect(a, 10, 10, 50, 50);
    InsetRgn(a, -5, -10);
    rgnRecord("inset", "rect-out", a);
    rect(a, 10, 10, 50, 50);
    InsetRgn(a, 20, 0);
    rgnRecord("inset", "rect-to-nothing", a);
    rect(a, 10, 10, 50, 50);
    InsetRgn(a, 30, 0);
    rgnRecord("inset", "rect-past-nothing", a);
    CopyRgn(l, d);
    InsetRgn(d, 3, 3);
    rgnRecord("inset", "l", d);
    CopyRgn(l, d);
    InsetRgn(d, -3, -3);
    rgnRecord("inset", "l-out", d);

    OpenRgn();
    SetRect(&r, 10, 10, 50, 50);
    FrameRect(&r);
    CloseRgn(d);
    rgnRecord("open", "one", d);
    OpenRgn();
    SetRect(&r, 10, 10, 50, 50);
    FrameRect(&r);
    SetRect(&r, 30, 30, 70, 70);
    FrameRect(&r);
    CloseRgn(d);
    rgnRecord("open", "overlap", d);
    OpenRgn();
    SetRect(&r, 10, 10, 20, 20);
    FrameRect(&r);
    SetRect(&r, 40, 40, 50, 50);
    FrameRect(&r);
    CloseRgn(d);
    rgnRecord("open", "apart", d);

    CopyRgn(l, d);
    rgnRecord("copy", "l", d);

    rect(a, 10, 10, 50, 50);
    boolean("empty", "rect", EmptyRgn(a));
    SetEmptyRgn(e);
    boolean("empty", "empty", EmptyRgn(e));
    rect(a, 10, 10, 10, 50);
    boolean("empty", "flat", EmptyRgn(a));

    rect(a, 10, 10, 50, 50);
    rect(b, 10, 10, 50, 50);
    boolean("equal", "same", EqualRgn(a, b));
    rect(b, 10, 10, 50, 51);
    boolean("equal", "differ", EqualRgn(a, b));
    SetEmptyRgn(a);
    rect(b, 5, 5, 5, 9);
    boolean("equal", "empties", EqualRgn(a, b));

    pt.v = 0; pt.h = 0;
    boolean("ptin", "l-corner", PtInRgn(pt, l));
    pt.v = 99; pt.h = 59;
    boolean("ptin", "l-foot-end", PtInRgn(pt, l));
    pt.v = 50; pt.h = 30;
    boolean("ptin", "l-notch", PtInRgn(pt, l));
    pt.v = 100; pt.h = 10;
    boolean("ptin", "l-bottom-edge", PtInRgn(pt, l));
    pt.v = 50; pt.h = 20;
    boolean("ptin", "l-right-edge", PtInRgn(pt, l));

    SetRect(&r, 30, 30, 40, 40);
    boolean("rectin", "l-notch", RectInRgn(&r, l));
    SetRect(&r, 15, 30, 25, 40);
    boolean("rectin", "l-straddle", RectInRgn(&r, l));
    SetRect(&r, 60, 0, 70, 10);
    boolean("rectin", "l-beside-bbox", RectInRgn(&r, l));
    SetRect(&r, 0, 100, 10, 110);
    boolean("rectin", "l-touching-below", RectInRgn(&r, l));

    probeEnd();
    return 0;
}
