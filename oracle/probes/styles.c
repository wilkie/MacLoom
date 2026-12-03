/*
 * QuickDraw's text styles: what bold, italic, underline, outline, shadow,
 * condense and extend do to a font's metrics, its widths, and its glyphs.
 *
 * For each font -- Chicago 12, Geneva 9, Geneva 12, Times 12, Monaco 9 --
 * and each style (every one alone, some together, all seven):
 *
 * * `face`: the port's txFace after TextFace, as a number -- which byte of
 *   the word the ROM takes the style from.
 * * `info`: GetFontInfo -- ascent, descent, widMax, leading.
 * * `widths`: CharWidth of each printable character, 32 to 126.
 * * `draw`: a sample line, with descenders for underline to meet, drawn
 *   with DrawString at (4, 20) into a bitmap of 512 by 40; the record is the
 *   pen's position after, then the rows in hex, trailing zero bytes dropped,
 *   joined by `/`.
 *
 * Args are `family-size-style`.
 */

#include "probe.h"

#define WIDTH 512
#define HEIGHT 40
#define ROW (WIDTH / 8)

static unsigned char *store;
static BitMap bits;
static GrafPort port;
static Rect all;

#ifndef STYLES_OUT
#define STYLES_OUT "\pstyles.out"
static const short fonts[][2] = { { 0, 12 }, { 3, 9 }, { 3, 12 }, { 20, 12 }, { 4, 9 } };
static const short faces[] = {
    0, 1, 2, 4, 8, 16, 32, 64,
    3, 5, 6, 9, 17, 24, 25, 33, 65, 66, 96, 127,
};
#endif

static char *key(char *p, short family, short size, short face)
{
    p = probeNumber(p, family);
    *p++ = '-';
    p = probeNumber(p, size);
    *p++ = '-';
    return probeNumber(p, face);
}

static void one(short family, short size, short face)
{
    static unsigned char sample[] = "\pHamburgefonstiv gjpqy ACE 0123 .,;";
    FontInfo fi;
    Point pen;
    short c, y, x, last;
    char *p;

    TextFont(family);
    TextSize(size);
    TextFace(face);
    TextMode(srcOr);
    key(probeArgs, family, size, face);

    probeNumber(probeResult, (unsigned char)port.txFace);
    probe("face", probeArgs, probeResult);

    GetFontInfo(&fi);
    p = probeNumber(probeResult, fi.ascent);
    *p++ = ',';
    p = probeNumber(p, fi.descent);
    *p++ = ',';
    p = probeNumber(p, fi.widMax);
    *p++ = ',';
    probeNumber(p, fi.leading);
    probe("info", probeArgs, probeResult);

    p = probeResult;
    for (c = 32; c < 127; c++) {
        if (c > 32)
            *p++ = ',';
        p = probeNumber(p, CharWidth((char)c));
    }
    *p = '\0';
    probe("widths", probeArgs, probeResult);

    EraseRect(&all);
    MoveTo(4, 20);
    DrawString(sample);
    GetPen(&pen);
    p = probeNumber(probeResult, pen.h);
    for (y = 0; y < HEIGHT; y++) {
        *p++ = '/';
        for (last = ROW - 1; last >= 0 && !store[y * ROW + last]; last--)
            ;
        for (x = 0; x <= last; x++)
            p = probeHex(p, store[y * ROW + x], 2);
    }
    *p = '\0';
    probe("draw", probeArgs, probeResult);
}

int main(void)
{
    short f, s;

    probeInitToolbox();
    probeOpen(STYLES_OUT);

    store = (unsigned char *)NewPtrClear((long)ROW * HEIGHT);
    bits.baseAddr = (Ptr)store;
    bits.rowBytes = ROW;
    SetRect(&bits.bounds, 0, 0, WIDTH, HEIGHT);
    all = bits.bounds;
    OpenPort(&port);
    SetPortBits(&bits);
    PortSize(WIDTH, HEIGHT);
    RectRgn(port.visRgn, &all);
    ClipRect(&all);

    for (f = 0; f < (short)(sizeof fonts / sizeof fonts[0]); f++)
        for (s = 0; s < (short)(sizeof faces / sizeof faces[0]); s++)
            one(fonts[f][0], fonts[f][1], faces[s]);

    ClosePort(&port);
    probeEnd();
    return 0;
}
