/*
 * Lines drawn into an open region: OpenRgn, a path of MoveTo and LineTo
 * (or Line), CloseRgn -- the region's bytes (rgnprobe.h) for each path.
 *
 * * `path` args the path's name: `triangle`, `diamond`, `steep`,
 *   `shallow`, `square` (a rectangle drawn as four lines), `hexagon`,
 *   `bowtie` (crossing itself), `open` (one line, not closed), `two` (two
 *   triangles apart), `twoover` (two overlapping), `pen3` (the triangle
 *   with a 3 by 3 pen), `mixed` (the triangle and a FrameRect), `relative`
 *   (the diamond by Line), `vertical` (a line straight down, alone),
 *   `big` (a triangle 300 pixels across).
 */

#include "rgnprobe.h"

static RgnHandle h;

static void poly(const short *pts, short n)
{
    short i;

    MoveTo(pts[0], pts[1]);
    for (i = 1; i < n; i++)
        LineTo(pts[2 * i], pts[2 * i + 1]);
}

static void path(const char *name, const short *pts, short n)
{
    OpenRgn();
    poly(pts, n);
    CloseRgn(h);
    rgnRecord("path", name, h);
}

int main(void)
{
    static const short triangle[] = {10, 10, 50, 10, 30, 40, 10, 10};
    static const short diamond[] = {30, 10, 50, 30, 30, 50, 10, 30, 30, 10};
    static const short steep[] = {20, 10, 25, 60, 15, 60, 20, 10};
    static const short shallow[] = {10, 20, 80, 25, 10, 30, 10, 20};
    static const short square[] = {10, 10, 40, 10, 40, 30, 10, 30, 10, 10};
    static const short hexagon[] = {20, 10, 40, 10, 50, 25, 40, 40, 20, 40, 10, 25, 20, 10};
    static const short bowtie[] = {10, 10, 50, 50, 50, 10, 10, 50, 10, 10};
    static const short open[] = {10, 10, 40, 30};
    static const short second[] = {70, 10, 90, 40, 60, 30, 70, 10};
    static const short over[] = {30, 20, 70, 20, 50, 50, 30, 20};
    static const short vertical[] = {20, 10, 20, 40};
    static const short big[] = {10, 10, 310, 60, 100, 200, 10, 10};
    Rect r;

    probeInitToolbox();
    probeOpen("\prgnlines.out");
    h = NewRgn();

    path("triangle", triangle, 4);
    path("diamond", diamond, 5);
    path("steep", steep, 4);
    path("shallow", shallow, 4);
    path("square", square, 5);
    path("hexagon", hexagon, 7);
    path("bowtie", bowtie, 5);
    path("open", open, 2);

    OpenRgn();
    poly(triangle, 4);
    poly(second, 4);
    CloseRgn(h);
    rgnRecord("path", "two", h);

    OpenRgn();
    poly(triangle, 4);
    poly(over, 4);
    CloseRgn(h);
    rgnRecord("path", "twoover", h);

    PenSize(3, 3);
    path("pen3", triangle, 4);
    PenNormal();

    OpenRgn();
    poly(triangle, 4);
    SetRect(&r, 20, 5, 60, 25);
    FrameRect(&r);
    CloseRgn(h);
    rgnRecord("path", "mixed", h);

    OpenRgn();
    MoveTo(30, 10);
    Line(20, 20);
    Line(-20, 20);
    Line(-20, -20);
    Line(20, -20);
    CloseRgn(h);
    rgnRecord("path", "relative", h);

    path("vertical", vertical, 2);
    path("big", big, 4);

    probeEnd();
    return 0;
}
