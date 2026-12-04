/*
 * A version 2 picture's 8-bit pixmap as Virtus VR's are -- PackBitsRgn
 * ($99), 360 by 188, a 256-entry table -- drawn on the Plus, stepped
 * to from a small PackBitsRect ($98) that draws (`pixpict`): which of
 * the steps the Plus's QuickDraw takes. Each case is recorded before the
 * next is drawn, so a case that brings the Mac down ends the records.
 *
 * Each case: a picture of a w by h pixmap, its table `n` entries (index i
 * white to black as i goes, index 0 white), each row index 0 then index
 * n-1 in two halves, packed (word counts once rowBytes is over 250);
 * drawn at its frame, the port's (40, 0) (top left), in srcCopy, over
 * white.
 *
 * * `draw` args the case: the black pixels in the frame.
 *   - `rect2`: $98, 16 by 2, 2 entries; `rgn2`: $99, the region its
 *     frame's rect, 16 by 2, 2 entries;
 *   - `rect256`: $98, 16 by 2, 256 entries; `rgn256`: $99 so;
 *   - `widerect`: $98, 360 by 188, 256 entries; `widergn`: $99 so --
 *     Virtus's.
 */

#include "probe.h"
#include <string.h>

static unsigned char *pic;
static long n;

static void b(int v) { pic[n++] = v; }
static void w16(int v) { b((v >> 8) & 0xFF); b(v & 0xFF); }
static void w32(long v) { w16((v >> 16) & 0xFFFF); w16(v & 0xFFFF); }
static void rect(int t, int l, int bo, int r) { w16(t); w16(l); w16(bo); w16(r); }

/* A run of `count` bytes `v`, PackBits, at most 128 a run. */
static void run(int count, int v)
{
    while (count > 0) {
        int c = count > 128 ? 128 : count;
        if (c == 1) {
            b(0);
            b(v);
        } else {
            b(257 - c);
            b(v);
        }
        count -= c;
    }
}

static void build(int rgn, int w, int h, int entries)
{
    int y, i;
    long start;

    n = 0;
    w16(0);
    rect(40, 0, 40 + h, w);
    w16(0x0011); w16(0x02FF); w16(0x0C00);
    w32(-1);
    w32(0); w32(0); w32((long)w << 16); w32((long)h << 16);
    w32(0);
    w16(0x001E);
    w16(0x0001); w16(10); rect(40, 0, 40 + h, w);
    w16(rgn ? 0x0099 : 0x0098);
    w16(0x8000 | w);
    rect(40, 0, 40 + h, w);
    w16(0); w16(0); w32(0); w32(0x00480000); w32(0x00480000);
    w16(0); w16(8); w16(1); w16(8); w32(0); w32(0); w32(0);
    w32(0x1234); w16(0); w16(entries - 1);
    for (i = 0; i < entries; i++) {
        unsigned v = 0xFFFF - (unsigned)((0xFFFFL * i) / (entries - 1));
        w16(i); w16(v); w16(v); w16(v);
    }
    rect(40, 0, 40 + h, w);
    rect(40, 0, 40 + h, w);
    w16(0);
    if (rgn) {
        w16(10);
        rect(40, 0, 40 + h, w);
    }
    for (y = 0; y < h; y++) {
        start = n;
        if (w > 250)
            w16(0);
        else
            b(0);
        run(w / 2, 0);
        run(w - w / 2, entries - 1);
        if (w > 250) {
            pic[start] = ((n - start - 2) >> 8) & 0xFF;
            pic[start + 1] = (n - start - 2) & 0xFF;
        } else
            pic[start] = n - start - 1;
    }
    if (n & 1)
        b(0);
    w16(0x00FF);
    pic[0] = (n >> 8) & 0xFF;
    pic[1] = n & 0xFF;
}

static void draw(GrafPtr port, const char *name, int rgn, int w, int h, int entries)
{
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    Handle hd;
    Rect r;
    long count = 0;
    short x, y;

    build(rgn, w, h, entries);
    hd = NewHandle(n);
    memcpy(*hd, pic, n);
    EraseRect(&port->portRect);
    SetRect(&r, 0, 40, w, 40 + h);
    DrawPicture((PicHandle)hd, &r);
    DisposeHandle(hd);
    for (y = 40; y < 40 + h; y++)
        for (x = 0; x < w; x++)
            if (base[y * 64 + (x >> 3)] & (0x80 >> (x & 7)))
                count++;
    probeNumber(probeResult, count);
    probe("draw", name, probeResult);
}

int main(void)
{
    static GrafPort port;

    probeInitToolbox();
    HideCursor();
    probeOpen("\ppixbig.out");
    pic = (unsigned char *)NewPtr(16000);
    OpenPort(&port);
    draw(&port, "rect2", 0, 16, 2, 2);
    draw(&port, "rgn2", 1, 16, 2, 2);
    draw(&port, "rect256", 0, 16, 2, 256);
    draw(&port, "rgn256", 1, 16, 2, 256);
    draw(&port, "widerect", 0, 360, 188, 256);
    draw(&port, "widergn", 1, 360, 188, 256);
    probeEnd();
    return 0;
}
