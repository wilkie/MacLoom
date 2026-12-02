/*
 * TextEdit's TextBox: how it breaks text into lines, justifies them, and
 * what of its box it erases -- the static text of every dialog.
 *
 * Into a bitmap of 512 by 120, filled black, TextBox draws a text in the
 * box (10, 10) to (10 + width, 10 + 100). The record is the bitmap's rows
 * 8 to 112, each its columns 8 to 12 + width in hex, whole bytes, joined by
 * `/`. Args `<font>-<size>:<text>:<width>:<just>` -- the text's index;
 * just 0 left, 1 centred, -1 right.
 */

#include "probe.h"

#define WIDTH 512
#define HEIGHT 120
#define ROW (WIDTH / 8)

static unsigned char *store;
static BitMap bits;
static GrafPort port;
static Rect all;

static const char *texts[] = {
    "Hello",
    "The quick brown fox jumps over the lazy dog.",
    "Supercalifragilisticexpialidocious word",
    "Two  spaces   and    four",
    "Line one\rLine two\r\rAfter a blank",
    "Trailing spaces     ",
    "Many words to fill the box well past its bottom edge so that the last lines fall out of it entirely and are clipped away by the box",
    "",
};

static const short widths[] = { 40, 100, 200 };
static const short justs[] = { 0, 1, -1 };
static const short fonts[][2] = { { 0, 12 }, { 3, 9 } };

static void one(short font, short t, short w, short just)
{
    Rect box;
    short y, x, len = 0;
    char *p;

    while (texts[t][len])
        len++;
    FillRect(&all, &qd.black);
    SetRect(&box, 10, 10, 10 + w, 110);
    TETextBox(texts[t], len, &box, just);

    p = probeResult;
    for (y = 8; y < 112; y++) {
        if (y > 8)
            *p++ = '/';
        for (x = 1; x <= (12 + w) / 8; x++)
            p = probeHex(p, store[y * ROW + x], 2);
    }
    *p = '\0';

    p = probeNumber(probeArgs, fonts[font][0]);
    *p++ = '-';
    p = probeNumber(p, fonts[font][1]);
    *p++ = ':';
    p = probeNumber(p, t);
    *p++ = ':';
    p = probeNumber(p, w);
    *p++ = ':';
    probeNumber(p, just);
    probe("box", probeArgs, probeResult);
}

int main(void)
{
    short f, t, w, j;

    probeInitToolbox();
    probeOpen("\ptextbox.out");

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

    for (f = 0; f < 2; f++) {
        TextFont(fonts[f][0]);
        TextSize(fonts[f][1]);
        for (t = 0; t < (short)(sizeof texts / sizeof texts[0]); t++)
            for (w = 0; w < 3; w++)
                for (j = 0; j < 3; j++)
                    one(f, t, widths[w], justs[j]);
    }

    ClosePort(&port);
    probeEnd();
    return 0;
}
