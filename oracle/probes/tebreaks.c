/*
 * TextEdit's line breaks, as numbers: a TE record's line starts for texts
 * at every width from 16 to 216, two pixels apart, in Chicago 12 and
 * Geneva 9.
 *
 * * `lines`: args `<font>-<size>:<text>:<width>` -- the text's index, the
 *   destRect's width -- the result nLines, then each of lineStarts[0..
 *   nLines], comma-separated.
 * * `record`: for each font, after TENew and TESetText of text 1 at 100:
 *   lineHeight, fontAscent, teLength, just, txFont, txFace, txMode, txSize,
 *   selStart, selEnd, active, crOnly.
 */

#include "probe.h"

static const char *texts[] = {
    "Hello",
    "The quick brown fox jumps over the lazy dog.",
    "Supercalifragilisticexpialidocious word",
    "Two  spaces   and    four",
    "Line one\rLine two\r\rAfter a blank",
    "Trailing spaces     ",
    "Many words to fill the box well past its bottom edge so that the last lines fall out of it",
    "a b c d e f g h i j k l m n o p q r s t u v w x y z",
    "WWWWWWWWWWWWWWWWWWWW iiiiiiiiiiiiiiiiiiii mmmm,mmmm.mmmm-mmmm",
};

static const short fonts[][2] = { { 0, 12 }, { 3, 9 } };

static short length(const char *s)
{
    short n = 0;

    while (s[n])
        n++;
    return n;
}

static char *num(char *p, short n, char sep)
{
    p = probeNumber(p, n);
    *p++ = sep;
    return p;
}

int main(void)
{
    WindowPtr w;
    Rect bounds, dest;
    TEHandle te;
    TEPtr t;
    short f, i, width, n;
    char *p;

    probeInitToolbox();
    probeOpen("\ptebreaks.out");

    SetRect(&bounds, 20, 40, 480, 320);
    w = NewWindow(0, &bounds, (ConstStringPtr)"\p", false, 2, (WindowPtr)-1L, false, 0);
    SetPort(w);

    for (f = 0; f < 2; f++) {
        TextFont(fonts[f][0]);
        TextSize(fonts[f][1]);

        SetRect(&dest, 10, 10, 110, 200);
        te = TENew(&dest, &dest);
        TESetText((Ptr)texts[1], length(texts[1]), te);
        t = *te;
        p = probeResult;
        p = num(p, t->lineHeight, ',');
        p = num(p, t->fontAscent, ',');
        p = num(p, t->teLength, ',');
        p = num(p, t->just, ',');
        p = num(p, t->txFont, ',');
        p = num(p, t->txFace, ',');
        p = num(p, t->txMode, ',');
        p = num(p, t->txSize, ',');
        p = num(p, t->selStart, ',');
        p = num(p, t->selEnd, ',');
        p = num(p, t->active, ',');
        p = probeNumber(p, t->crOnly);
        *p = '\0';
        p = num(probeArgs, fonts[f][0], '-');
        probeNumber(p, fonts[f][1]);
        probe("record", probeArgs, probeResult);
        TEDispose(te);

        for (i = 0; i < (short)(sizeof texts / sizeof texts[0]); i++) {
            for (width = 16; width <= 216; width += 2) {
                SetRect(&dest, 10, 10, 10 + width, 200);
                te = TENew(&dest, &dest);
                TESetText((Ptr)texts[i], length(texts[i]), te);
                TECalText(te);
                t = *te;
                p = num(probeResult, t->nLines, ':');
                for (n = 0; n <= t->nLines; n++)
                    p = num(p, t->lineStarts[n], n < t->nLines ? ',' : '\0');
                *p = '\0';
                p = num(probeArgs, fonts[f][0], '-');
                p = num(p, fonts[f][1], ':');
                p = num(p, i, ':');
                probeNumber(p, width);
                probe("lines", probeArgs, probeResult);
                TEDispose(te);
            }
        }
    }

    probeEnd();
    return 0;
}
