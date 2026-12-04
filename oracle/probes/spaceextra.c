/*
 * SpaceExtra ($A88E), as the Visual MSB tutorial justifies its lines: the
 * extra width each space is given, in TextWidth, StringWidth and CharWidth,
 * and where DrawText leaves the pen and puts each word.
 *
 * The port's text Geneva 12 (and Chicago 12 where named), srcOr, in a
 * window at the screen's top left.
 *
 * * `width` args the extra (in 1/65536 of a pixel, hex) and the case:
 *   TextWidth of the text, StringWidth of it, CharWidth(' ') and
 *   CharWidth('a'), `,` between.
 *   - `one` "a b"; `three` "a b c d"; `lead` "  ab"; `none` "abc".
 * * `draw` args the extra and the case: DrawText of the text from h 10 --
 *   the pen's h after, then the first black column (h) of each word,
 *   `,` between.
 * * Extras: 0, 1.0, 0.5, 0.25, 0.75, 2.6, 7.3, -1.0, -0.5; `face`
 *   bold, `chicago` Chicago 12.
 */

#include "probe.h"
#include <string.h>

static WindowPtr w;

static char *num(char *p, long n, char sep)
{
    p = probeNumber(p, n);
    *p++ = sep;
    return p;
}

static void args(long extra, const char *name)
{
    char *p = probeHex(probeArgs, extra, 8);
    *p++ = ' ';
    strcpy(p, name);
}

static void width(long extra, const char *name, const char *text)
{
    unsigned char s[40];
    short n = strlen(text);
    char *p;

    s[0] = n;
    memcpy(s + 1, text, n);
    SpaceExtra(extra);
    args(extra, name);
    p = num(probeResult, TextWidth((Ptr)text, 0, n), ',');
    p = num(p, StringWidth(s), ',');
    p = num(p, CharWidth(' '), ',');
    probeNumber(p, CharWidth('a'));
    probe("width", probeArgs, probeResult);
    SpaceExtra(0);
}

static int black(short h)
{
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    Point o;
    short y, gx;

    o.h = h;
    o.v = 0;
    LocalToGlobal(&o);
    gx = o.h;
    for (y = 0; y < 30; y++) {
        Point g;

        g.h = 0;
        g.v = 30 + y;
        LocalToGlobal(&g);
        if (base[g.v * 64 + (gx >> 3)] & (0x80 >> (gx & 7)))
            return 1;
    }
    return 0;
}

static void draw(long extra, const char *name, const char *text)
{
    short n = strlen(text), h, in = 0;
    Rect r;
    char *p;

    SetRect(&r, 0, 0, 400, 80);
    EraseRect(&r);
    SpaceExtra(extra);
    MoveTo(10, 50);
    DrawText((Ptr)text, 0, n);
    args(extra, name);
    p = num(probeResult, qd.thePort->pnLoc.h, ' ');
    for (h = 0; h < 400; h++) {
        int b = black(h);

        if (b && !in) {
            /* a word's start: the first black after a gap of 3 or more */
            if (h < 3 || (!black(h - 1) && !black(h - 2) && !black(h - 3)))
                p = num(p, h, ',');
        }
        in = b;
    }
    *p = '\0';
    probe("draw", probeArgs, probeResult);
    SpaceExtra(0);
}

int main(void)
{
    static const long extras[] = {
        0, 0x10000L, 0x8000L, 0x4000L, 0xC000L, 0x29999L, 0x74CCCL, -0x10000L, -0x8000L,
    };
    Rect b;
    short i;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pspaceextra.out");
    SetRect(&b, 0, 20, 500, 120);
    w = NewWindow(0, &b, (ConstStr255Param)"\p", true, plainDBox, (WindowPtr)-1L, false, 0);
    SetPort(w);
    TextFont(3);
    TextSize(12);
    for (i = 0; i < (short)(sizeof extras / sizeof extras[0]); i++) {
        width(extras[i], "one", "a b");
        width(extras[i], "three", "a b c d");
        width(extras[i], "lead", "  ab");
        width(extras[i], "none", "abc");
        draw(extras[i], "three", "aa bb cc dd ee ff gg hh");
    }
    TextFace(bold);
    width(0x8000L, "face", "a b c d");
    draw(0x8000L, "face", "aa bb cc dd ee ff gg hh");
    TextFace(0);
    TextFont(0);
    width(0x29999L, "chicago", "a b c d");
    draw(0x29999L, "chicago", "aa bb cc dd ee ff gg hh");
    probeEnd();
    return 0;
}
