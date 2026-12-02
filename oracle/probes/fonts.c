/*
 * The Font Manager and QuickDraw's text, plain style: metrics, widths, and
 * glyphs as drawn.
 *
 * * `info`: GetFontInfo -- ascent, descent, widMax, leading -- for each
 *   family and size, `family-size`: Chicago (0), the application font (1),
 *   New York (2, not in this System), Geneva (3), Monaco (4), Times (20),
 *   Helvetica (21), Courier (22), Symbol (23); 9, 10, 11, 12, 14, 16, 18,
 *   20 and 24 points -- sizes the System has and sizes it scales.
 * * `widths`: CharWidth of every byte, 0 to 255, for the same.
 * * `draw`: the printable characters, 32 to 79 on one line and 80 to 126
 *   on the next, drawn with DrawText into an off-screen bitmap of 640 by
 *   96, srcOr, for the sizes the System has and some it scales. The record
 *   is the pen's position after each line, then the bitmap's rows, each in
 *   hex with its trailing zero bytes dropped, joined by `/`.
 */

#include "probe.h"

#define WIDTH 640
#define HEIGHT 96
#define ROW (WIDTH / 8)

static unsigned char *store;
static BitMap bits;
static GrafPort port;
static Rect all;

static const short families[] = { 0, 1, 2, 3, 4, 20, 21, 22, 23 };
static const short sizes[] = { 9, 10, 11, 12, 14, 16, 18, 20, 24 };

/* What is drawn: the sizes in the System, then some it scales. */
static const short drawn[][2] = {
    { 0, 12 }, { 3, 9 }, { 3, 10 }, { 3, 12 }, { 3, 14 }, { 3, 18 }, { 3, 20 }, { 3, 24 },
    { 4, 9 }, { 4, 12 }, { 20, 10 }, { 20, 12 }, { 21, 10 }, { 21, 12 }, { 22, 10 }, { 22, 12 },
    { 23, 10 }, { 23, 12 },
    { 0, 9 }, { 0, 18 }, { 0, 24 }, { 3, 11 }, { 20, 9 }, { 20, 14 }, { 20, 24 }, { 4, 10 }, { 2, 12 },
};

static char *pair(char *p, short family, short size)
{
    p = probeNumber(p, family);
    *p++ = '-';
    return probeNumber(p, size);
}

static void use(short family, short size)
{
    TextFont(family);
    TextSize(size);
    TextFace(0);
    TextMode(srcOr);
}

static void metrics(short family, short size)
{
    FontInfo fi;
    char *p;
    short c;

    use(family, size);
    pair(probeArgs, family, size);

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
    for (c = 0; c < 256; c++) {
        if (c)
            *p++ = ',';
        p = probeNumber(p, CharWidth((char)c));
    }
    *p = '\0';
    probe("widths", probeArgs, probeResult);
}

static void drawing(short family, short size)
{
    static char text[95];
    FontInfo fi;
    Point pen;
    short first, second, y, x, last;
    char *p;

    for (x = 0; x < 95; x++)
        text[x] = (char)(32 + x);
    use(family, size);
    GetFontInfo(&fi);
    EraseRect(&all);
    first = fi.ascent + 2;
    second = first + fi.descent + fi.leading + fi.ascent + 2;

    p = probeResult;
    MoveTo(2, first);
    DrawText(text, 0, 48);
    GetPen(&pen);
    p = probeNumber(p, pen.h);
    *p++ = ',';
    MoveTo(2, second);
    DrawText(text, 48, 47);
    GetPen(&pen);
    p = probeNumber(p, pen.h);

    for (y = 0; y < HEIGHT; y++) {
        *p++ = '/';
        for (last = ROW - 1; last >= 0 && !store[y * ROW + last]; last--)
            ;
        for (x = 0; x <= last; x++)
            p = probeHex(p, store[y * ROW + x], 2);
    }
    *p = '\0';
    pair(probeArgs, family, size);
    probe("draw", probeArgs, probeResult);
}

int main(void)
{
    short f, s;

    probeInitToolbox();
    probeOpen("\pfonts.out");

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

    for (f = 0; f < (short)(sizeof families / sizeof families[0]); f++)
        for (s = 0; s < (short)(sizeof sizes / sizeof sizes[0]); s++)
            metrics(families[f], sizes[s]);
    for (f = 0; f < (short)(sizeof drawn / sizeof drawn[0]); f++)
        drawing(drawn[f][0], drawn[f][1]);

    ClosePort(&port);
    probeEnd();
    return 0;
}
