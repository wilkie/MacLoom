/*
 * The Script Manager's Char2Pixel ($820C0016) and Pixel2Char ($820E0014)
 * on a Plus with Roman alone -- ZTerm measures its lines by them. The text
 * "Hi, iWm." in the window's port, Geneva 9 (font 3) and Monaco 9 (4).
 *
 * * `c2p` args `<font>:<offset>:<slop>:<direction>`: Char2Pixel(text, 8,
 *   slop, offset, direction) -- offsets 0 to 9 with slop 0 direction 0;
 *   offsets 3 and 8 with slop 7; offset 3 with direction -1.
 * * `p2c` args `<font>:<pixel>:<slop>`: Pixel2Char(text, 8, slop, pixel,
 *   leftSide) and leftSide (1 or 0), `,` between -- pixels -2 to 50, slop
 *   0; pixels 10 and 40 with slop 7.
 */

#include "probe.h"

static const char text[] = "Hi, iWm.";

static short c2p(short slop, short offset, short direction)
{
    short r;

    __asm__ volatile("clr.w -(%%sp)\n\tmove.l %1,-(%%sp)\n\tmove.w #8,-(%%sp)\n\tmove.w %2,-(%%sp)\n\tmove.w %3,-(%%sp)\n\tmove.w %4,-(%%sp)\n\tmove.l #0x820C0016,-(%%sp)\n\t.short 0xA8B5\n\tmove.w (%%sp)+,%0"
                     : "=d"(r) : "r"(text), "r"(slop), "r"(offset), "r"(direction) : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
    return r;
}

static short p2c(short slop, short pixel, Boolean *left)
{
    short r;

    __asm__ volatile("clr.w -(%%sp)\n\tmove.l %1,-(%%sp)\n\tmove.w #8,-(%%sp)\n\tmove.w %2,-(%%sp)\n\tmove.w %3,-(%%sp)\n\tmove.l %4,-(%%sp)\n\tmove.l #0x820E0014,-(%%sp)\n\t.short 0xA8B5\n\tmove.w (%%sp)+,%0"
                     : "=d"(r) : "r"(text), "r"(slop), "r"(pixel), "r"(left) : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
    return r;
}

static void c2pCase(short font, short offset, short slop, short direction)
{
    char *a = probeNumber(probeArgs, font);

    *a++ = ':';
    a = probeNumber(a, offset);
    *a++ = ':';
    a = probeNumber(a, slop);
    *a++ = ':';
    probeNumber(a, direction);
    probeNumber(probeResult, c2p(slop, offset, direction));
    probe("c2p", probeArgs, probeResult);
}

static void p2cCase(short font, short pixel, short slop)
{
    Boolean left = 7;
    short r;
    char *a = probeNumber(probeArgs, font), *p;

    *a++ = ':';
    a = probeNumber(a, pixel);
    *a++ = ':';
    probeNumber(a, slop);
    r = p2c(slop, pixel, &left);
    p = probeNumber(probeResult, r);
    *p++ = ',';
    probeNumber(p, left);
    probe("p2c", probeArgs, probeResult);
}

int main(void)
{
    static const short fonts[] = { 3, 4 };
    WindowPtr w;
    Rect bounds;
    short f, i;

    probeInitToolbox();
    probeOpen("\pcharpix.out");
    SetRect(&bounds, 40, 60, 300, 200);
    w = NewWindow(0, &bounds, (ConstStringPtr)"\pText", true, 2, (WindowPtr)-1L, false, 0);
    SetPort(w);
    for (f = 0; f < 2; f++) {
        TextFont(fonts[f]);
        TextSize(9);
        for (i = 0; i <= 9; i++)
            c2pCase(fonts[f], i, 0, 0);
        c2pCase(fonts[f], 3, 7, 0);
        c2pCase(fonts[f], 8, 7, 0);
        c2pCase(fonts[f], 3, 0, -1);
        for (i = -2; i <= 50; i++)
            p2cCase(fonts[f], i, 0);
        p2cCase(fonts[f], 10, 7);
        p2cCase(fonts[f], 40, 7);
    }
    probeEnd();
    return 0;
}
