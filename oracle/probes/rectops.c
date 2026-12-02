/*
 * QuickDraw's rectangle arithmetic, at its edges. The counterpart of
 * WinLoom's rectops, which asks USER the same questions.
 *
 * Each record is one call: its answer (or 0 for a procedure), then the
 * rectangle it left, as `top:left:bottom:right` -- QuickDraw's order.
 *
 * * `sect`: overlapping, touching at an edge, apart, and with an empty
 *   rectangle; the destination filled with 7s first, to see whether it is
 *   written when there is no intersection.
 * * `union`: apart, with an empty rectangle (is it left out, as Windows
 *   leaves it out?), and two empty ones.
 * * `empty`: `EmptyRect` of an ordinary, a flat and an inverted rectangle.
 * * `inset`: shrunk, grown, shrunk to exactly nothing and past it.
 * * `offset`: moved, and moved past 32767.
 * * `equal`: the same, and two empty ones that differ.
 * * `ptin`: each corner, and just outside each edge.
 * * `pt2rect`: `Pt2Rect` of two points in each order, the same point
 *   twice, and two on a line (NetTrek).
 */

#include "probe.h"

static Rect make(short top, short left, short bottom, short right)
{
    Rect r;

    SetRect(&r, left, top, right, bottom); /* SetRect takes left first */
    return r;
}

static void result(const char *function, const char *args, long answer, const Rect *r)
{
    char *p = probeNumber(probeResult, answer);

    *p++ = ',';
    p = probeNumber(p, r->top);
    *p++ = ':';
    p = probeNumber(p, r->left);
    *p++ = ':';
    p = probeNumber(p, r->bottom);
    *p++ = ':';
    p = probeNumber(p, r->right);
    probe(function, args, probeResult);
}

static void sect(const char *args, Rect a, Rect b)
{
    Rect out = make(7, 7, 7, 7);
    Boolean answer = SectRect(&a, &b, &out);

    result("sect", args, answer, &out);
}

static void unite(const char *args, Rect a, Rect b)
{
    Rect out = make(7, 7, 7, 7);

    UnionRect(&a, &b, &out);
    result("union", args, 0, &out);
}

static void pt2(const char *args, short v1, short h1, short v2, short h2)
{
    Point a, b;
    Rect out = make(7, 7, 7, 7);

    a.v = v1;
    a.h = h1;
    b.v = v2;
    b.h = h2;
    Pt2Rect(a, b, &out);
    result("pt2rect", args, 0, &out);
}

static void inset(const char *args, Rect r, short dh, short dv)
{
    InsetRect(&r, dh, dv);
    result("inset", args, 0, &r);
}

static void ptin(const char *args, short v, short h)
{
    Rect r = make(0, 0, 10, 10);
    Point p;

    p.v = v;
    p.h = h;
    result("ptin", args, PtInRect(p, &r), &r);
}

int main(void)
{
    Rect a = make(0, 0, 10, 10);
    Rect r;

    probeInitToolbox();
    probeOpen("\prectops.out");

    sect("overlap", a, make(5, 5, 15, 15));
    sect("touching", a, make(0, 10, 10, 20));
    sect("apart", a, make(20, 20, 30, 30));
    sect("empty", a, make(3, 3, 8, 3));
    sect("same", a, a);

    unite("apart", a, make(20, 20, 30, 30));
    unite("empty", a, make(40, 40, 50, 30));
    unite("both-empty", make(40, 40, 50, 30), make(5, 5, 5, 5));

    r = a;
    result("empty", "ordinary", EmptyRect(&r), &r);
    r = make(0, 0, 0, 10);
    result("empty", "flat", EmptyRect(&r), &r);
    r = make(10, 10, 0, 0);
    result("empty", "inverted", EmptyRect(&r), &r);

    inset("shrunk", a, 2, 3);
    inset("grown", a, -2, -3);
    inset("to-nothing", a, 5, 0);
    inset("past-nothing", a, 6, 0);
    inset("one-left", make(0, 0, 10, 11), 5, 0);

    r = a;
    OffsetRect(&r, 3, -4);
    result("offset", "moved", 0, &r);
    r = make(32760, 32760, 32766, 32766);
    OffsetRect(&r, 10, 10);
    result("offset", "wrapped", 0, &r);

    r = a;
    result("equal", "same", EqualRect(&a, &r), &r);
    r = make(5, 5, 5, 5);
    result("equal", "empties", EqualRect(&r, &(Rect){ 0, 0, 0, 0 }), &r);

    ptin("top-left", 0, 0);
    ptin("bottom-right", 9, 9);
    ptin("bottom-edge", 10, 5);
    ptin("right-edge", 5, 10);
    ptin("above", -1, 5);
    ptin("left-of", 5, -1);
    pt2("ordered", 1, 2, 30, 40);
    pt2("reversed", 30, 40, 1, 2);
    pt2("crossed", 1, 40, 30, 2);
    pt2("same", 5, 6, 5, 6);
    pt2("line", 5, 6, 5, 60);
    pt2("negative", -10, 20, 10, -20);

    probeEnd();
    return 0;
}
