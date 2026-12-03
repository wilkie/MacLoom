/*
 * TruncString (_ScriptUtil $8208FFE0): a string cut to a width in the
 * port's font -- at its end or in its middle -- with the ellipsis ($C9),
 * and what it answers. The port's font is the system font, 12 point;
 * then Geneva 9.
 *
 * * `raw`: the call made by hand, its result's room filled with $5A5A
 *   first: the word left there (hex), and the stack's change.
 * * `trunc` args the font, the width, where (end or middle) and the
 *   string's number: the answer, the width of the result, and the result
 *   (the ellipsis shown as `~`).
 */

#include "probe.h"

static const unsigned char *strings[] = {
    "\pSelect \322System Folder\323",
    "\pAn interesting document name",
    "\pWW",
    "\p",
    "\pa b c d e f g h i j k l m n o p",
};

static const short widths[] = {500, 120, 80, 40, 20, 12, 8, 1, 0, -5};

static void run(const char *font)
{
    Str255 s;
    short i, k, where, w, hit;
    char *p;

    for (i = 0; i < (short)(sizeof strings / sizeof strings[0]); i++)
        for (k = 0; k < (short)(sizeof widths / sizeof widths[0]); k++)
            for (where = 0; where < 2; where++) {
                BlockMove(strings[i], s, strings[i][0] + 1);
                hit = TruncString(widths[k], s, where ? 0x4000 : 0);
                w = StringWidth(s);
                p = probeArgs;
                while (*font)
                    *p++ = *font++;
                font -= p - probeArgs;
                *p++ = ' ';
                p = probeNumber(p, widths[k]);
                *p++ = ' ';
                *p++ = where ? 'm' : 'e';
                *p++ = ' ';
                p = probeNumber(p, i);
                *p = '\0';
                p = probeNumber(probeResult, hit);
                *p++ = ' ';
                p = probeNumber(p, w);
                *p++ = ' ';
                {
                    short n;
                    for (n = 1; n <= s[0]; n++)
                        *p++ = s[n] == 0xC9 ? '~' : (s[n] < 0x80 ? s[n] : '?');
                }
                *p = '\0';
                probe("trunc", probeArgs, probeResult);
            }
}

Str255 rawString = "\pAn interesting document name";
unsigned short rawResult;
long rawMoved;

long rawSaved;

static void raw(void)
{
    __asm__ volatile(
        "move.l %%sp,rawSaved\n\t"
        "move.w #0x5A5A,-(%%sp)\n\t"
        "move.w #20,-(%%sp)\n\t"
        "pea rawString\n\t"
        "move.w #0,-(%%sp)\n\t"
        "move.l #0x8208FFE0,-(%%sp)\n\t"
        ".short 0xA8B5\n\t"
        "move.w (%%sp)+,rawResult\n\t"
        "move.l rawSaved,%%d0\n\t"
        "sub.l %%sp,%%d0\n\t"
        "move.l %%d0,rawMoved\n\t"
        : : : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\ptruncstr.out");
    raw();
    {
        char *p = probeHex(probeResult, rawResult, 4);
        *p++ = ' ';
        p = probeNumber(p, rawMoved);
        *p = '\0';
        probe("raw", "", probeResult);
    }
    run("sys");
    TextFont(3);
    TextSize(9);
    run("gen9");
    probeEnd();
    return 0;
}
