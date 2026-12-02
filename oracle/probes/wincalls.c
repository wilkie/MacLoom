/*
 * The Window Manager calls a program makes beyond NewWindow: SetWTitle,
 * ShowWindow and HideWindow, DrawGrowIcon, SizeWindow, MoveWindow (its
 * content's bits, and its `front`), BringToFront.
 *
 * * `screen`: the whole screen, four records, args `<step>:<first row>`.
 * * `state`: for each window, args `<step>:<1 or 2>`: visible, hilited,
 *   titleWidth; portRect and portBits.bounds; then its structure, content,
 *   update and visible regions (rgnprobe.h), joined by ` | `.
 * * `title`: GetWTitle of window 1 after SetWTitle.
 *
 * Window 1 is a document window with a zoom box (procID 8), made
 * invisible; window 2 a document window, made visible.
 */

#include "rgnprobe.h"

#define ROWS 342
#define ROW 64

static WindowPtr w1, w2;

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

static char *num(char *p, short n, char sep)
{
    p = probeNumber(p, n);
    *p++ = sep;
    return p;
}

static char *rect(char *p, const Rect *r, char sep)
{
    p = num(p, r->top, ':');
    p = num(p, r->left, ':');
    p = num(p, r->bottom, ':');
    return num(p, r->right, sep);
}

static void one(const char *step, WindowPtr w, short n)
{
    WindowPeek wp = (WindowPeek)w;
    char *p = probeResult;

    p = num(p, wp->visible, ',');
    p = num(p, wp->hilited, ',');
    p = num(p, wp->titleWidth, ' ');
    p = rect(p, &w->portRect, ' ');
    p = rect(p, &w->portBits.bounds, ' ');
    p = rgnFormat(p, wp->strucRgn);
    *p++ = ' '; *p++ = '|'; *p++ = ' ';
    p = rgnFormat(p, wp->contRgn);
    *p++ = ' '; *p++ = '|'; *p++ = ' ';
    p = rgnFormat(p, wp->updateRgn);
    *p++ = ' '; *p++ = '|'; *p++ = ' ';
    rgnFormat(p, w->visRgn);
    p = probeArgs;
    while (*step)
        *p++ = *step++;
    *p++ = ':';
    probeNumber(p, n);
    probe("state", probeArgs, probeResult);
}

static void both(const char *step)
{
    one(step, w1, 1);
    if (w2)
        one(step, w2, 2);
    screen(step);
}

int main(void)
{
    Rect bounds, r;
    Str255 title;
    short i;
    char *p;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pwincalls.out");

    SetRect(&bounds, 40, 60, 240, 200);
    w1 = NewWindow(0, &bounds, (ConstStringPtr)"\pFirst", false, 8, (WindowPtr)-1L, true, 0);
    SetWTitle(w1, (ConstStringPtr)"\pRenamed Window");
    GetWTitle(w1, title);
    p = probeResult;
    for (i = 1; i <= title[0]; i++)
        *p++ = title[i];
    *p = '\0';
    probe("title", "", probeResult);
    both("invisible");

    ShowWindow(w1);
    both("shown");

    SetPort(w1);
    DrawGrowIcon(w1);
    both("grow");

    SetRect(&bounds, 200, 120, 420, 260);
    w2 = NewWindow(0, &bounds, (ConstStringPtr)"\pSecond", true, 0, (WindowPtr)-1L, true, 0);
    both("second");

    SizeWindow(w1, 260, 120, true);
    both("sized");

    /* Something in window 1's content, to see whether a move keeps it. */
    SetPort(w1);
    SetRect(&r, 10, 10, 60, 50);
    PaintRect(&r);
    SetRect(&r, 0, 70, 260, 80);
    FillRect(&r, &qd.gray);
    both("painted");

    MoveWindow(w1, 30, 150, false);
    both("moved");

    BringToFront(w1);
    both("front");

    HideWindow(w2);
    both("hidden");

    ShowWindow(w2);
    both("reshown");

    MoveWindow(w2, 250, 40, true);
    both("movefront");

    probeEnd();
    return 0;
}
