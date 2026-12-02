/*
 * What TEInsert erases: a window painted black, a TextEdit record made in
 * it (its view rectangle a little wider than its destination, as
 * Mechanical Anarchy makes its figures), the text put in by TEInsert, and
 * the rows around the record recorded -- the black that is left shows
 * what was erased and what was not. The record is never activated.
 *
 * * `screen` args the case: the screen's rows from 2 above the record's
 *   destination to 2 below it, bytes 8 to 31 of each in hex, `/` between.
 *   - `empty`: "42" put into a record with no text (Chicago 12);
 *   - `monaco`: the same in Monaco 9;
 *   - `end`: " there" put after "Hello";
 *   - `middle`: "XY" put in "Hello" after "He" (TESetSelect 2, 2);
 *   - `update`: no TEInsert, but "42" set by TESetText and drawn by
 *     TEUpdate, its rectangle the destination (as Mechanical Anarchy's);
 *   - `updateview`: the same, TEUpdate's rectangle the view.
 */

#include "probe.h"
#include <string.h>

#define ROW 64

static WindowPtr w;

static void snap(const char *name, const Rect *dest)
{
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    Point top;
    short y, x;
    char *p = probeResult;

    top.h = dest->left;
    top.v = dest->top;
    LocalToGlobal(&top);
    for (y = top.v - 2; y < top.v + (dest->bottom - dest->top) + 2; y++) {
        if (y > top.v - 2)
            *p++ = '/';
        for (x = 8; x < 32; x++)
            p = probeHex(p, base[y * ROW + x], 2);
    }
    *p = '\0';
    probe("screen", name, probeResult);
}

static void one(const char *name, short font, short size, const char *first, short at,
                const char *insert, short update)
{
    Rect dest, view;
    TEHandle te;

    PaintRect(&w->portRect);
    TextFont(font);
    TextSize(size);
    SetRect(&dest, 94, 13, 121, 25);
    SetRect(&view, 92, 13, 124, 24);
    te = TENew(&dest, &view);
    if (first[0]) {
        TESetText(first, strlen(first), te);
        TESetSelect(at, at, te);
    }
    if (update == 1)
        TEUpdate(&dest, te);
    else if (update == 2)
        TEUpdate(&view, te);
    else
        TEInsert(insert, strlen(insert), te);
    snap(name, &dest);
    TEDispose(te);
}

int main(void)
{
    Rect bounds;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pteerase.out");
    SetRect(&bounds, 40, 60, 300, 200);
    w = NewWindow(0, &bounds, (ConstStringPtr)"\pErase", true, 2, (WindowPtr)-1L, false, 0);
    SetPort(w);
    one("empty", 0, 12, "", 0, "42", 0);
    one("monaco", 4, 9, "", 0, "42", 0);
    one("end", 0, 12, "Hello", 5, " there", 0);
    one("middle", 0, 12, "Hello", 2, "XY", 0);
    one("update", 4, 9, "42", 2, "", 1);
    one("updateview", 4, 9, "42", 2, "", 2);
    probeEnd();
    return 0;
}
