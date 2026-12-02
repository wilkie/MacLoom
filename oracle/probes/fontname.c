/*
 * A version 2 picture's fontName opcode ($002C): a font's ID in the
 * picture and its name, which DrawPicture looks up for the picture's later
 * txFont opcodes -- ZTerm's pictures have them. Each picture: its header,
 * the clip (its frame), perhaps a fontName, txFont, txSize 12, and LongText "Wg" at (20, 4),
 * drawn into (0, 0, 30, 60) of a window and read back.
 *
 * * `draw` args the case: the window's rows 4 to 26, bytes 0 to 6, in
 *   hex, `/` between.
 *   - `string`: no picture, the text by DrawString in Geneva 12;
 *   - `v1`: the same text in a version 1 picture, txFont 3, no clipRgn
 *     opcode; `v1clip`: with one, the picture's frame. The version 2
 *     pictures have one, after their header. `v1named`: `v1clip` with
 *     ZTerm's fontName (4 "Geneva") and glyphState opcodes before its
 *     txFont, each with its length word.
 *   - `geneva`: txFont 3, no fontName;
 *   - `mapped`: fontName 300 "Geneva", txFont 300;
 *   - `unknown`: fontName 300 "Nonesuch", txFont 300;
 *   - `bare`: txFont 300, no fontName;
 *   - `remapped`: fontName 4 "Geneva", txFont 4 (4 is Monaco);
 *   - `monaco`: txFont 4, no fontName.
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

static void build(int oldId, const char *name, int font)
{
    int len;

    n = 0;
    w16(0);
    w16(0); w16(0); w16(30); w16(60);
    w16(0x0011); w16(0x02FF);
    w16(0x0C00);
    w32(0xFFFFFFFFUL);
    w32(0); w32(0); w32(60UL << 16); w32(30UL << 16);
    w32(0);
    w16(0x0001); w16(10); w16(0); w16(0); w16(30); w16(60);
    if (name) {
        len = strlen(name);
        w16(0x002C);
        w16(2 + 1 + len);
        w16(oldId);
        pic[n++] = len;
        memcpy(pic + n, name, len);
        n += len;
        if (n & 1)
            pic[n++] = 0;
    }
    w16(0x0003); w16(font);
    w16(0x000D); w16(12);
    w16(0x0028); w16(20); w16(4); pic[n++] = 2; pic[n++] = 'W'; pic[n++] = 'g';
    if (n & 1)
        pic[n++] = 0;
    w16(0x00FF);
    pic[0] = n >> 8;
    pic[1] = n;
}

static void buildV1(int clip)
{
    /* ZTerm's: fontName and glyphState in a version 1 picture, each with
     * its length word. */
    static const unsigned char named[] = {
        0x2C, 0, 9, 0, 4, 6, 'G', 'e', 'n', 'e', 'v', 'a', 0x2E, 0, 4, 0, 0, 0, 0,
    };
    static const unsigned char head[] = { 0, 0, 0, 0, 0, 0, 0, 30, 0, 60, 0x11, 0x01 };
    static const unsigned char clipRgn[] = { 0x01, 0, 10, 0, 0, 0, 0, 0, 30, 0, 60 };
    static const unsigned char body[] = {
        0x03, 0, 3, 0x0D, 0, 12, 0x28, 0, 20, 0, 4, 2, 'W', 'g', 0xFF,
    };

    n = 0;
    memcpy(pic, head, sizeof head);
    n += sizeof head;
    if (clip) {
        memcpy(pic + n, clipRgn, sizeof clipRgn);
        n += sizeof clipRgn;
    }
    if (clip == 2) {
        memcpy(pic + n, named, sizeof named);
        n += sizeof named;
    }
    memcpy(pic + n, body, sizeof body);
    n += sizeof body;
    pic[1] = n;
}

static void draw(WindowPtr w, const char *caseName, int oldId, const char *name, int font)
{
    Handle h;
    Rect r;
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    char *p = probeResult;
    short y, x;

    if (font < 0 && font != -2)
        buildV1(font == -3 ? 1 : font == -4 ? 2 : 0);
    else
        build(oldId, name, font);
    h = NewHandle(n);
    memcpy(*h, pic, n);
    EraseRect(&w->portRect);
    SetRect(&r, 0, 0, 60, 30);
    if (font == -2) {
        TextFont(3);
        TextSize(12);
        MoveTo(4, 20);
        DrawString("\pWg");
        TextFont(0);
        TextSize(0);
    } else {
        DrawPicture((PicHandle)h, &r);
    }
    DisposeHandle(h);
    for (y = 4; y < 27; y++) {
        if (y > 4)
            *p++ = '/';
        for (x = 0; x < 7; x++)
            p = probeHex(p, base[(y + 64) * 64 + 8 + x], 2);
    }
    *p = '\0';
    probe("draw", caseName, probeResult);
}

int main(void)
{
    WindowPtr w;
    Rect bounds;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pfontname.out");
    SetRect(&bounds, 64, 64, 300, 200);
    w = NewWindow(0, &bounds, (ConstStringPtr)"\pFonts", true, 2, (WindowPtr)-1L, false, 0);
    SetPort(w);
    draw(w, "string", 0, 0, -2);
    draw(w, "v1", 0, 0, -1);
    draw(w, "v1clip", 0, 0, -3);
    draw(w, "v1named", 0, 0, -4);
    draw(w, "geneva", 0, 0, 3);
    draw(w, "mapped", 300, "Geneva", 300);
    draw(w, "unknown", 300, "Nonesuch", 300);
    draw(w, "bare", 0, 0, 300);
    draw(w, "remapped", 4, "Geneva", 4);
    draw(w, "monaco", 0, 0, 4);
    probeEnd();
    return 0;
}
