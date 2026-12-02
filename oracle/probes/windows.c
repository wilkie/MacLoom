/*
 * The Window Manager, as the screen shows it: the desktop InitWindows
 * draws, each kind of window NewWindow makes, the desktop put back by
 * DisposeWindow, and two windows overlapping.
 *
 * * `screen`: the whole screen -- 512 by 342, 64 bytes a row -- in four
 *   records, args `<step>:<first row>`, each its rows in hex joined by `/`.
 *   The cursor is hidden first, so it is not in the picture.
 * * `regions`: for a window, its structure, content, update and visible
 *   regions (rgnprobe.h's format), joined by ` | `.
 * * `port`: a window's portRect and its bitmap's bounds, `top:left:bottom:
 *   right` each; and visible, hilited, goAwayFlag, titleWidth.
 *
 * Steps: `desktop`; `w<procID>` for each window kind -- 0 document, 1 dialog
 * box, 2 plain box, 3 alternate box, 4 document without grow box, 8 with
 * zoom box, 16 rounded -- shown with a title and a close box; `gone<procID>`
 * after DisposeWindow; `two` with a document window over another;
 * `twoSelected` after SelectWindow of the one behind.
 */

#include "rgnprobe.h"

#define ROWS 342
#define ROW 64

static void screen(const char *step)
{
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    short part, y, x;
    char *p;

    for (part = 0; part < 4; part++) {
        short first = part * 86, last = first + 86;

        if (last > ROWS)
            last = ROWS;
        p = probeResult;
        for (y = first; y < last; y++) {
            if (y > first)
                *p++ = '/';
            for (x = 0; x < ROW; x++)
                p = probeHex(p, base[y * ROW + x], 2);
        }
        *p = '\0';
        p = probeArgs;
        while (*step)
            *p++ = *step++;
        step -= (p - probeArgs);
        *p++ = ':';
        probeNumber(p, first);
        probe("screen", probeArgs, probeResult);
    }
}

static char *rect(char *p, const Rect *r)
{
    p = probeNumber(p, r->top);
    *p++ = ':';
    p = probeNumber(p, r->left);
    *p++ = ':';
    p = probeNumber(p, r->bottom);
    *p++ = ':';
    return probeNumber(p, r->right);
}

static void describe(const char *step, WindowPtr w)
{
    WindowPeek wp = (WindowPeek)w;
    char *p;

    p = rgnFormat(probeResult, wp->strucRgn);
    *p++ = ' '; *p++ = '|'; *p++ = ' ';
    p = rgnFormat(p, wp->contRgn);
    *p++ = ' '; *p++ = '|'; *p++ = ' ';
    p = rgnFormat(p, wp->updateRgn);
    *p++ = ' '; *p++ = '|'; *p++ = ' ';
    rgnFormat(p, w->visRgn);
    probe("regions", step, probeResult);

    p = rect(probeResult, &w->portRect);
    *p++ = ' ';
    p = rect(p, &w->portBits.bounds);
    *p++ = ' ';
    p = probeNumber(p, wp->visible);
    *p++ = ',';
    p = probeNumber(p, wp->hilited);
    *p++ = ',';
    p = probeNumber(p, wp->goAwayFlag);
    *p++ = ',';
    probeNumber(p, wp->titleWidth);
    probe("port", step, probeResult);
}

static WindowPtr make(short procID, short top, short left, const char *title)
{
    Rect bounds;

    SetRect(&bounds, left, top, left + 200, top + 140);
    return NewWindow(0, &bounds, (ConstStringPtr)title, true, procID, (WindowPtr)-1L, true, 0);
}

int main(void)
{
    static const short kinds[] = { 0, 1, 2, 3, 4, 8, 16 };
    static char step[16];
    WindowPtr w, v;
    short i;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pwindows.out");

    screen("desktop");

    for (i = 0; i < (short)(sizeof kinds / sizeof kinds[0]); i++) {
        step[0] = 'w';
        probeNumber(step + 1, kinds[i]);
        w = make(kinds[i], 60, 50, "\pProbe Window");
        describe(step, w);
        screen(step);
        DisposeWindow(w);
        step[0] = 'g'; step[1] = 'o'; step[2] = 'n'; step[3] = 'e';
        probeNumber(step + 4, kinds[i]);
        screen(step);
    }

    v = make(0, 50, 40, "\pBehind");
    w = make(0, 110, 150, "\pIn Front");
    describe("two-back", v);
    describe("two-front", w);
    screen("two");
    SelectWindow(v);
    describe("selected-back", v);
    describe("selected-front", w);
    screen("twoSelected");

    probeEnd();
    return 0;
}
