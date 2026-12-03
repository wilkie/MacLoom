/*
 * A version 2 picture's colour opcodes on a Plus, which has no colour:
 * RGBFgCol ($001A), RGBBkCol ($001B), HiliteMode ($001C), HiliteColor
 * ($001D), DefHilite ($001E) and OpColor ($001F) -- Apple Personal
 * Diagnostics' guide has DefHilite. Each picture: its header, the clip
 * (its frame), the opcode and its data, then paintRect (10, 10, 20, 40)
 * and eraseRect (12, 20, 18, 30), drawn into (0, 0, 30, 60) of a window
 * and read back.
 *
 * * `draw` args the case: the window's rows 8 to 21, bytes 0 to 5, in
 *   hex, `/` between; then the port's fgColor and bkColor after.
 *   - `none`: no colour opcode;
 *   - `fg`, `bk`: RGBFgCol / RGBBkCol red (FFFF 0 0); `fgwhite`:
 *     RGBFgCol white; `bkblack`: RGBBkCol black;
 *   - `hilitemode`, `hilitecolor` (red), `defhilite`, `opcolor` (red).
 */

#include "probe.h"
#include <string.h>

static unsigned char pic[200];
static int n;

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

static void build(int op, unsigned r, unsigned g, unsigned b)
{
    n = 0;
    w16(0);
    w16(0); w16(0); w16(30); w16(60);
    w16(0x0011); w16(0x02FF);
    w16(0x0C00);
    w32(0xFFFFFFFFUL);
    w32(0); w32(0); w32(60UL << 16); w32(30UL << 16);
    w32(0);
    w16(0x0001); w16(10); w16(0); w16(0); w16(30); w16(60);
    if (op >= 0) {
        w16(op);
        if (op == 0x1A || op == 0x1B || op == 0x1D || op == 0x1F) {
            w16(r); w16(g); w16(b);
        }
    }
    w16(0x0031); w16(10); w16(10); w16(20); w16(40);
    w16(0x0032); w16(12); w16(20); w16(18); w16(30);
    w16(0x00FF);
    pic[0] = n >> 8;
    pic[1] = n;
}

static void draw(WindowPtr w, const char *caseName, int op, unsigned r, unsigned g, unsigned b)
{
    Handle h;
    Rect rect;
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    char *p = probeResult;
    short y, x;

    build(op, r, g, b);
    h = NewHandle(n);
    memcpy(*h, pic, n);
    ForeColor(blackColor);
    BackColor(whiteColor);
    EraseRect(&w->portRect);
    SetRect(&rect, 0, 0, 60, 30);
    DrawPicture((PicHandle)h, &rect);
    DisposeHandle(h);
    for (y = 8; y < 22; y++) {
        if (y > 8)
            *p++ = '/';
        for (x = 0; x < 6; x++)
            p = probeHex(p, base[(y + 64) * 64 + 8 + x], 2);
    }
    *p++ = ' ';
    p = probeNumber(p, w->fgColor);
    *p++ = ' ';
    probeNumber(p, w->bkColor);
    probe("draw", caseName, probeResult);
}

int main(void)
{
    WindowPtr w;
    Rect bounds;

    probeInitToolbox();
    HideCursor();
    probeOpen("\ppictcolor.out");
    SetRect(&bounds, 64, 64, 300, 200);
    w = NewWindow(0, &bounds, (ConstStringPtr)"\pColour", true, 2, (WindowPtr)-1L, false, 0);
    SetPort(w);
    draw(w, "none", -1, 0, 0, 0);
    draw(w, "fg", 0x1A, 0xFFFF, 0, 0);
    draw(w, "bk", 0x1B, 0xFFFF, 0, 0);
    draw(w, "fgwhite", 0x1A, 0xFFFF, 0xFFFF, 0xFFFF);
    draw(w, "bkblack", 0x1B, 0, 0, 0);
    draw(w, "hilitemode", 0x1C, 0, 0, 0);
    draw(w, "hilitecolor", 0x1D, 0xFFFF, 0, 0);
    draw(w, "defhilite", 0x1E, 0, 0, 0);
    draw(w, "opcolor", 0x1F, 0xFFFF, 0, 0);
    probeEnd();
    return 0;
}
