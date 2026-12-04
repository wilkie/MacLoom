/*
 * A descender below the underline, as Absynth's manual draws its headings
 * (New York 14, bold and underlined): how far down each style draws.
 *
 * Each case: the screen's rect erased, "y" drawn at (100, 100) in New
 * York (2), size and face as the case names them.
 *
 * * `rows` args family-size-face: the black pixels in each row from the
 *   baseline's down to 6 below it, `,` between; then the font's ascent,
 *   descent, widMax and leading (GetFontInfo).
 */

#include "probe.h"

static void run(short font, short size, short face)
{
    GrafPtr port;
    Rect r;
    char *p = probeArgs;
    FontInfo fi;
    short y, x;
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;

    GetPort(&port);
    SetRect(&r, 80, 70, 160, 120);
    EraseRect(&r);
    TextFont(font);
    TextSize(size);
    TextFace(face);
    MoveTo(100, 100);
    DrawChar('y');
    GetFontInfo(&fi);
    p = probeNumber(p, font);
    *p++ = '-';
    p = probeNumber(p, size);
    *p++ = '-';
    p = probeNumber(p, face);
    *p = '\0';
    p = probeResult;
    for (y = 100; y <= 106; y++) {
        long n = 0;

        for (x = 80; x < 160; x++)
            if (base[y * 64 + (x >> 3)] & (0x80 >> (x & 7)))
                n++;
        if (y > 100)
            *p++ = ',';
        p = probeNumber(p, n);
    }
    *p++ = ' ';
    p = probeNumber(p, fi.ascent);
    *p++ = ',';
    p = probeNumber(p, fi.descent);
    *p++ = ',';
    p = probeNumber(p, fi.widMax);
    *p++ = ',';
    p = probeNumber(p, fi.leading);
    *p = '\0';
    probe("rows", probeArgs, probeResult);
}

int main(void)
{
    static const short sizes[] = {9, 10, 12, 14, 18, 24};
    static const short faces[] = {0, 1, 4, 5};
    short i, j;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pdescender.out");
    SetPort(qd.thePort);
    for (i = 0; i < 6; i++)
        for (j = 0; j < 4; j++)
            run(2, sizes[i], faces[j]);
    probeEnd();
    return 0;
}
