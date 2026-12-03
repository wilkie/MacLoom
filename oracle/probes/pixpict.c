/*
 * A version 2 picture's pixmap ($98, PackBitsRect with the pixmap's flag) as
 * the Plus draws it, by mode -- ZipIt's picture draws an 8-bit pixmap in
 * `transparent` (36), and the Mac shows the image, where CopyBits in mode
 * 36 inverts (`copymodes`).
 *
 * `pix` args `<table>:<mode>`: a picture of a 16 by 2 pixmap, 8 bits a
 * pixel, its rows the indices 0 0 1 1 ..., drawn at the window's (0, 0)
 * over the destination filled with $AA; the table `wb` index 0 white and
 * 1 black, `bw` the reverse, `grey` index 0 white and 1 a mid grey
 * ($8000). The destination's two bytes of the first row (hex).
 * `bits` args the mode: the same with a 1-bit bitmap ($90, BitsRect),
 * its bytes $33.
 */

#include "probe.h"
#include <string.h>

static unsigned char pic[512];
static int n;

static void b(int v) { pic[n++] = v; }
static void w16(int v) { b((v >> 8) & 0xFF); b(v & 0xFF); }
static void w32(long v) { w16((v >> 16) & 0xFFFF); w16(v & 0xFFFF); }
static void rect(int t, int l, int bo, int r) { w16(t); w16(l); w16(bo); w16(r); }

/* `table` 0 none (a bitmap), 1 wb, 2 bw, 3 grey. */
static void build(int table, int mode)
{
    int y, x;

    n = 0;
    w16(0);
    rect(0, 0, 2, 16);
    w16(0x0011); w16(0x02FF); w16(0x0C00);
    w32(-1);
    w32(0); w32(0); w32(0x00100000); w32(0x00020000);
    w32(0);
    w16(0x0001); w16(10); rect(0, 0, 2, 16);
    w16(table ? 0x0098 : 0x0090);
    if (table) {
        w16(0x8000 | 16);
        rect(0, 0, 2, 16);
        w16(0); w16(0); w32(0); w32(0x00480000); w32(0x00480000);
        w16(0); w16(8); w16(1); w16(8); w32(0); w32(0); w32(0);
        w32(0); w16(0); w16(1);
        w16(0);
        if (table == 2) { w16(0); w16(0); w16(0); } else { w16(0xFFFF); w16(0xFFFF); w16(0xFFFF); }
        w16(1);
        if (table == 1) { w16(0); w16(0); w16(0); }
        else if (table == 2) { w16(0xFFFF); w16(0xFFFF); w16(0xFFFF); }
        else { w16(0x8000); w16(0x8000); w16(0x8000); }
    } else {
        w16(2);
        rect(0, 0, 2, 16);
    }
    rect(0, 0, 2, 16);
    rect(0, 0, 2, 16);
    w16(mode);
    for (y = 0; y < 2; y++) {
        if (table) {
            /* Packed, as ZipIt's: a count, then 16 bytes literal. */
            b(17);
            b(15);
            for (x = 0; x < 16; x++)
                b((x & 2) ? 1 : 0);
        }
        else {
            b(0x33);
            b(0x33);
        }
    }
    if (n & 1)
        b(0);
    w16(0x00FF);
    pic[0] = (n >> 8) & 0xFF;
    pic[1] = n & 0xFF;
}

static void draw(WindowPtr win, const char *fn, const char *args, int table, int mode)
{
    static Pattern grey __attribute__((aligned(2))) = { { 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA } };
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    Handle h;
    Rect r;
    char *p;

    build(table, mode);
    h = NewHandle(n);
    memcpy(*h, pic, n);
    SetRect(&r, 0, 0, 16, 2);
    FillRect(&win->portRect, &grey);
    DrawPicture((PicHandle)h, &r);
    DisposeHandle(h);
    p = probeHex(probeResult, base[64 * 64 + 8], 2);
    probeHex(p, base[64 * 64 + 9], 2);
    probe(fn, args, probeResult);
}

int main(void)
{
    static const short modes[] = { 0, 1, 2, 3, 4, 5, 6, 7, 32, 33, 34, 35, 36, 37, 38, 39, 50, 64 };
    static const char *const tables[] = { "wb", "bw", "grey" };
    WindowPtr win;
    Rect bounds;
    unsigned i;
    int t;
    char *a;

    probeInitToolbox();
    HideCursor();
    probeOpen("\ppixpict.out");
    SetRect(&bounds, 64, 64, 300, 200);
    win = NewWindow(0, &bounds, (ConstStringPtr)"\pPix", true, 2, (WindowPtr)-1L, false, 0);
    SetPort(win);
    for (i = 0; i < sizeof modes / sizeof modes[0]; i++) {
        probeNumber(probeArgs, modes[i]);
        draw(win, "bits", probeArgs, 0, modes[i]);
    }
    for (t = 0; t < 3; t++)
        for (i = 0; i < sizeof modes / sizeof modes[0]; i++) {
            a = probeArgs;
            strcpy(a, tables[t]);
            a += strlen(a);
            *a++ = ':';
            probeNumber(a, modes[i]);
            draw(win, "pix", probeArgs, t + 1, modes[i]);
        }
    probeEnd();
    return 0;
}
