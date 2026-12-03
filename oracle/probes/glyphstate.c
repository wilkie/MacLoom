/*
 * Fractional widths as text is drawn: a version 2 picture's glyphState
 * opcode ($002E, its length word, then outline preferred, preserve
 * glyph, fractional widths, scaling disabled), as ACTION Files' manual
 * draws its title with -- Times (20) 72, from Times 12 -- and
 * SetFractEnable.
 *
 * Each case draws "ACTION Files" at (8, 80) of a window, Times plain:
 *
 * * `draw` args the case: the columns the text's ink starts and ends at,
 *   as `start-end` runs over its rows; then `pen` the pen's h after (a
 *   picture's: where DrawPicture leaves it), `fract` FractEnable ($0BF4)
 *   after.
 *   - `pic12`, `pic72`: a picture (its clip its frame, 500 by 240, drawn
 *     at the window's origin), txFont 20, txSize, glyphState with
 *     fractional widths $FF, then DHDVText; `pic12off`, `pic72off`:
 *     glyphState with them nought; `pic72none`: no glyphState.
 *   - `str12`, `str72`: DrawString, FractEnable off; `str12f`, `str72f`:
 *     on (SetFractEnable(true)), turned off after.
 *   - `bold12f`, `bold24f`, `bold48f`, `italic12f`, `bolditalic12f`,
 *     `underline12f`, `outline12f`: styled, FractEnable on; `bold12`,
 *     `bold48`: bold, off.
 * * `width` args the size and `f` where FractEnable is on: StringWidth
 *   of the text.
 */

#include "probe.h"
#include <string.h>

static unsigned char pic[200];
static int n;
static WindowPtr w;

static const char text[] = "ACTION Files";

static void w16(unsigned v)
{
    pic[n++] = v >> 8;
    pic[n++] = v;
}

static void w32(unsigned long v)
{
    w16(v >> 16);
    w16(v);
}

static void build(int size, int glyph)
{
    int len = sizeof text - 1;

    n = 0;
    w16(0);
    w16(0); w16(0); w16(240); w16(500);
    w16(0x0011); w16(0x02FF);
    w16(0x0C00);
    w32(0xFFFFFFFFUL);
    w32(0); w32(0); w32(500UL << 16); w32(240UL << 16);
    w32(0);
    w16(0x0001); w16(10); w16(0); w16(0); w16(240); w16(500);
    w16(0x0003); w16(20);
    w16(0x000D); w16(size);
    if (glyph >= 0) {
        w16(0x002E); w16(4);
        pic[n++] = 0; pic[n++] = 0; pic[n++] = glyph; pic[n++] = 0;
    }
    /* DHDVText from (0, 0): dh 8, dv 80. */
    w16(0x002B); pic[n++] = 8; pic[n++] = 80;
    pic[n++] = len;
    memcpy(pic + n, text, len);
    n += len;
    if (n & 1)
        pic[n++] = 0;
    w16(0x00FF);
    pic[0] = n >> 8;
    pic[1] = n;
}

/* The ink's columns, as runs, over the window's rows 10 to 100. */
static char *columns(char *p)
{
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    Point o;
    short x, y, inked, was = 0, first = 1;

    o.h = 0;
    o.v = 0;
    LocalToGlobal(&o);
    for (x = 0; x <= 500; x++) {
        inked = 0;
        if (x < 500)
            for (y = 10; y < 100 && !inked; y++) {
                short gx = o.h + x, gy = o.v + y;
                if (base[gy * 64 + (gx >> 3)] & (0x80 >> (gx & 7)))
                    inked = 1;
            }
        if (inked && !was) {
            if (!first)
                *p++ = ' ';
            first = 0;
            p = probeNumber(p, x);
            *p++ = '-';
        } else if (!inked && was) {
            p = probeNumber(p, x - 1);
        }
        was = inked;
    }
    return p;
}

static void finish(const char *name)
{
    char *p = columns(probeResult);

    strcpy(p, " pen ");
    p += 5;
    p = probeNumber(p, w->pnLoc.h);
    strcpy(p, " fract ");
    p += 7;
    p = probeNumber(p, *(unsigned char *)0x0BF4);
    probe("draw", name, probeResult);
}

static void drawStyled(const char *name, int size, int fract, int face);

static void drawPic(const char *name, int size, int glyph)
{
    Handle h;
    Rect r;

    build(size, glyph);
    h = NewHandle(n);
    memcpy(*h, pic, n);
    EraseRect(&w->portRect);
    MoveTo(0, 0);
    SetRect(&r, 0, 0, 500, 240);
    DrawPicture((PicHandle)h, &r);
    DisposeHandle(h);
    finish(name);
}

static void drawStr(const char *name, int size, int fract)
{
    drawStyled(name, size, fract, 0);
}

static void drawStyled(const char *name, int size, int fract, int face)
{
    Str255 s;

    s[0] = sizeof text - 1;
    memcpy(s + 1, text, s[0]);
    EraseRect(&w->portRect);
    TextFont(20);
    TextSize(size);
    TextFace(face);
    SetFractEnable(fract);
    MoveTo(8, 80);
    DrawString(s);
    finish(name);
    SetFractEnable(false);
    TextFont(0);
    TextSize(0);
    TextFace(0);
}

static void width(int size, int fract)
{
    Str255 s;
    char *p = probeArgs;

    s[0] = sizeof text - 1;
    memcpy(s + 1, text, s[0]);
    TextFont(20);
    TextSize(size);
    SetFractEnable(fract);
    p = probeNumber(p, size);
    if (fract)
        *p++ = 'f', *p = '\0';
    probeNumber(probeResult, StringWidth(s));
    probe("width", probeArgs, probeResult);
    SetFractEnable(false);
    TextFont(0);
    TextSize(0);
}

int main(void)
{
    Rect bounds;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pglyphstate.out");
    SetRect(&bounds, 4, 40, 508, 280);
    w = NewWindow(0, &bounds, (ConstStringPtr)"\p", true, 2, (WindowPtr)-1L, false, 0);
    SetPort(w);
    drawPic("pic12", 12, 0xFF);
    drawPic("pic12off", 12, 0);
    drawPic("pic72", 72, 0xFF);
    drawPic("pic72off", 72, 0);
    drawPic("pic72none", 72, -1);
    drawStr("str12", 12, 0);
    drawStr("str12f", 12, 1);
    drawStr("str72", 72, 0);
    drawStr("str72f", 72, 1);
    drawStyled("bold12f", 12, 1, bold);
    drawStyled("bold48f", 48, 1, bold);
    drawStyled("bold24f", 24, 1, bold);
    drawStyled("italic12f", 12, 1, italic);
    drawStyled("bolditalic12f", 12, 1, bold | italic);
    drawStyled("underline12f", 12, 1, underline);
    drawStyled("outline12f", 12, 1, outline);
    drawStyled("bold12", 12, 0, bold);
    drawStyled("bold48", 48, 0, bold);
    width(12, 0);
    width(12, 1);
    width(72, 0);
    width(72, 1);
    probeEnd();
    return 0;
}
