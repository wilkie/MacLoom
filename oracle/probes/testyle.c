/*
 * Styled TextEdit's first calls, and two of them on a plain record: what
 * TEStylNew makes, TEGetHeight and TEGetPoint, TEStylInsert with and
 * without a style scrap.
 *
 * * `plain:height` args `end,start`: TEGetHeight on a plain record of
 *   three paragraphs, the second wrapping.
 * * `plain:point` args the offset: TEGetPoint, `v,h`.
 * * `plain:insert`: after TEStylInsert of "XYZ" (no scrap) at offset 4 --
 *   teLength, selStart, selEnd, nLines, the text.
 * * `styled:record`: after TEStylNew -- lineHeight, fontAscent, the long
 *   at txFont (the style handle), txMode, txSize, nLines.
 * * `styled:style`: its TEStyleRec -- nRuns, nStyles, the runs (start,
 *   index), then each style's 18 bytes in hex.
 * * `styled:height`, `styled:point`: as for the plain record, after
 *   TESetText of the same text.
 * * `style` args `<font>-<size>`: TEStylNew's style record with the port's
 *   text in that font and size.
 * * `styled:insert`: after TEStylInsert of "abc" with a one-style scrap
 *   (Geneva 9, bold) at offset 2: teLength, then the style record as
 *   `styled:style` gives it, then lineHeight, fontAscent.
 */

#include "probe.h"

static const char text[] = "Line one\rLine two is longer than the box is wide\rThree";

static char *num(char *p, long n, char sep)
{
    p = probeNumber(p, n);
    *p++ = sep;
    return p;
}

static short word(TEHandle te, short at)
{
    return *(short *)((char *)*te + at);
}

static long longat(TEHandle te, short at)
{
    return *(long *)((char *)*te + at);
}

static void heights(const char *prefix, TEHandle te)
{
    static const long ranges[][2] = {{1, 1}, {2, 1}, {3, 1}, {0, 0}, {9, 1}, {1, 3}, {4, 2}, {2, 2}};
    char name[24], *p;
    short i;

    for (i = 0; i < 8; i++) {
        p = name;
        while (*prefix)
            *p++ = *prefix++;
        prefix -= (p - name);
        p = num(p, ranges[i][0], ',');
        probeNumber(p, ranges[i][1]);
        probeNumber(probeResult, TEGetHeight(ranges[i][0], ranges[i][1], te));
        probe("height", name, probeResult);
    }
}

static void points(const char *prefix, TEHandle te)
{
    static const short offsets[] = {0, 1, 5, 8, 9, 10, 20, 30, 49, 50, 54, 60};
    char name[24], *p;
    short i;

    for (i = 0; i < 12; i++) {
        long pt = TEGetPoint(offsets[i], te);

        p = name;
        while (*prefix)
            *p++ = *prefix++;
        prefix -= (p - name);
        probeNumber(p, offsets[i]);
        p = num(probeResult, (short)(pt >> 16), ',');
        probeNumber(p, (short)pt);
        probe("point", name, probeResult);
    }
}

static void style(const char *name, TEHandle te)
{
    TEStyleHandle sh = TEGetStyleHandle(te);
    char *p = probeResult;
    short i, n, s;

    if (!sh) {
        probe("style", name, "nil");
        return;
    }
    n = (*sh)->nRuns;
    s = (*sh)->nStyles;
    p = num(p, n, ',');
    p = num(p, s, ' ');
    for (i = 0; i <= n; i++) {
        p = num(p, (*sh)->runs[i].startChar, ':');
        p = num(p, (*sh)->runs[i].styleIndex, ' ');
    }
    for (i = 0; i < s; i++) {
        unsigned char *e = (unsigned char *)&(*(*sh)->styleTab)[i];
        short k;

        for (k = 0; k < 18; k++)
            p = probeHex(p, e[k], 2);
        *p++ = ' ';
    }
    *p = '\0';
    probe("style", name, probeResult);
}

int main(void)
{
    WindowPtr w;
    Rect bounds, dest;
    TEHandle te;
    char *p;
    short i;

    probeInitToolbox();
    HideCursor();
    probeOpen("\ptestyle.out");
    SetRect(&bounds, 20, 40, 480, 320);
    w = NewWindow(0, &bounds, "\pStyles", true, 0, (WindowPtr)-1L, false, 0);
    SetPort(w);
    SetRect(&dest, 10, 10, 130, 200);

    te = TENew(&dest, &dest);
    TESetText((Ptr)text, sizeof text - 1, te);
    heights("plain:", te);
    points("plain:", te);
    TESetSelect(4, 4, te);
    TEStyleInsert((Ptr)"XYZ", 3, 0, te);
    p = num(probeResult, word(te, 60), ',');
    p = num(p, word(te, 32), ',');
    p = num(p, word(te, 34), ',');
    p = num(p, word(te, 94), ' ');
    {
        Handle h = (Handle)longat(te, 62);
        for (i = 0; i < word(te, 60) && i < 60; i++)
            *p++ = (*h)[i] == '\r' ? '/' : (*h)[i];
        *p = '\0';
    }
    probe("insert", "plain", probeResult);
    TEDispose(te);

    te = TEStyleNew(&dest, &dest);
    p = num(probeResult, word(te, 24), ',');
    p = num(p, word(te, 26), ',');
    p = probeHex(p, longat(te, 74) != 0, 1);
    *p++ = ',';
    p = num(p, word(te, 78), ',');
    p = num(p, word(te, 80), ',');
    probeNumber(p, word(te, 94));
    probe("record", "styled", probeResult);
    style("styled:new", te);
    TESetText((Ptr)text, sizeof text - 1, te);
    style("styled:text", te);
    heights("styled:", te);
    points("styled:", te);
    {
        Handle scrap = NewHandle(2 + 20);
        ScrpSTElement *e;

        *(short *)*scrap = 1;
        e = (ScrpSTElement *)(*scrap + 2);
        e->scrpStartChar = 0;
        e->scrpHeight = 0;
        e->scrpAscent = 0;
        e->scrpFont = 3;
        e->scrpFace = bold;
        e->filler = 0;
        e->scrpSize = 9;
        e->scrpColor.red = e->scrpColor.green = e->scrpColor.blue = 0;
        TESetSelect(2, 2, te);
        TEStyleInsert((Ptr)"abc", 3, (StScrpHandle)scrap, te);
    }
    p = num(probeResult, word(te, 60), ',');
    p = num(p, word(te, 24), ',');
    probeNumber(p, word(te, 26));
    probe("insert", "styled", probeResult);
    style("styled:inserted", te);
    heights("inserted:", te);
    points("inserted:", te);

    /* What TEStylNew keeps of the port's font: Geneva 9, Monaco 9. */
    {
        static const short fonts[][2] = {{3, 9}, {4, 9}, {0, 12}, {2, 0}};
        for (i = 0; i < 4; i++) {
            TEHandle t;
            char name[12];

            TextFont(fonts[i][0]);
            TextSize(fonts[i][1]);
            t = TEStyleNew(&dest, &dest);
            p = probeNumber(name, fonts[i][0]);
            *p++ = '-';
            probeNumber(p, fonts[i][1]);
            style(name, t);
            TEDispose(t);
        }
    }

    probeEnd();
    return 0;
}
