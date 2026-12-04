/*
 * TESetStyle (`_TEDispatch` selector 1), as Zip-It calls it: a styled
 * record's runs and style table after it, for each mode, over part of the
 * text, all of it and none of it; and on a plain record.
 *
 * Each case: a fresh TEStylNew record (Geneva 12 in the port), the text
 * "Hello world, styled text.", then any `pre` call, TESetSelect, and the
 * call (redraw false). The style asked: Monaco, bold+italic, 9.
 *
 * * `set` args the case: nRuns,nStyles, the runs (start:index), then
 *   each style's 18 bytes in hex; then `/`, the record's lineHeight,
 *   fontAscent and nLines; then `/` and the null style's scrap (count,
 *   then its first element's 20 bytes in hex), `-` if none.
 *   Cases, the selection and mode:
 *   - `font` 6-11 doFont; `face` 6-11 doFace; `size` 6-11 doSize;
 *   - `all` 6-11 doAll; `whole` 0-25 doAll; `start` 0-5 doAll; `end`
 *     20-25 doAll;
 *   - `add` 6-11 addSize (size 9 added); `faceplain` 6-11 doFace with
 *     plain, after `face`; `facebold` 6-11 doFace with bold, after
 *     `face`; `toggle` 6-11 doFace+doToggle, after `face`;
 *     `toggle2` 2-11 doFace+doToggle, after `face`;
 *   - `twice` 6-11 doAll, then 0-25 doFont Geneva; `over` 4-8 doAll then
 *     6-11 doSize 24;
 *   - `empty` 6-6 doAll; `same` 6-11 doFont Geneva (the font it has).
 * * `plain` args the mode: a TENew record's txFont,txFace,txSize, its
 *   lineHeight and fontAscent, after TESetStyle of the whole text.
 */

#include "probe.h"

static const char text[] = "Hello world, styled text.";
static Rect dest;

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

static void report(const char *name, TEHandle te)
{
    TEStyleHandle sh = TEGetStyleHandle(te);
    char *p = probeResult;
    short i, n, s;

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
    *p++ = '/';
    p = num(p, word(te, 24), ',');
    p = num(p, word(te, 26), ',');
    p = num(p, word(te, 94), '/');
    {
        NullSTHandle nh = (*sh)->nullStyle;
        StScrpHandle scrap = nh ? (*nh)->nullScrap : 0;

        if (!scrap)
            *p++ = '-';
        else {
            unsigned char *e = (unsigned char *)*scrap + 2;
            short k;

            p = num(p, (*scrap)->scrpNStyles, ' ');
            if ((*scrap)->scrpNStyles)
                for (k = 0; k < 20; k++)
                    p = probeHex(p, e[k], 2);
        }
    }
    *p = '\0';
    probe("set", name, probeResult);
}

static TEHandle fresh(void)
{
    TEHandle te = TEStyleNew(&dest, &dest);

    TESetText((Ptr)text, sizeof text - 1, te);
    return te;
}

static void call(TEHandle te, short from, short to, short mode, short font, short face, short size)
{
    TextStyle st;

    st.tsFont = font;
    st.tsFace = face;
    st.tsSize = size;
    st.tsColor.red = st.tsColor.green = st.tsColor.blue = 0;
    TESetSelect(from, to, te);
    TESetStyle(mode, &st, false, te);
}

static void one(const char *name, short from, short to, short mode, short font, short face, short size)
{
    TEHandle te = fresh();

    call(te, from, to, mode, font, face, size);
    report(name, te);
    TEDispose(te);
}

static void after_face(const char *name, short from, short to, short mode, short face)
{
    TEHandle te = fresh();

    call(te, 6, 11, doFace, 4, bold | italic, 9);
    call(te, from, to, mode, 4, face, 9);
    report(name, te);
    TEDispose(te);
}

static void plain(const char *name, short mode)
{
    TEHandle te = TENew(&dest, &dest);
    char *p = probeResult;

    TESetText((Ptr)text, sizeof text - 1, te);
    call(te, 0, 25, mode, 4, bold, 9);
    p = num(p, word(te, 74), ',');
    p = num(p, *((unsigned char *)*te + 76), ',');
    p = num(p, word(te, 80), ',');
    p = num(p, word(te, 24), ',');
    probeNumber(p, word(te, 26));
    probe("plain", name, probeResult);
    TEDispose(te);
}

int main(void)
{
    WindowPtr w;
    Rect bounds;
    TEHandle te;

    probeInitToolbox();
    HideCursor();
    probeOpen("\ptesetstyle.out");
    SetRect(&bounds, 20, 40, 480, 320);
    w = NewWindow(0, &bounds, "\pStyles", true, 0, (WindowPtr)-1L, false, 0);
    SetPort(w);
    TextFont(3);
    TextSize(12);
    SetRect(&dest, 10, 10, 400, 200);

    one("font", 6, 11, doFont, 4, bold | italic, 9);
    one("face", 6, 11, doFace, 4, bold | italic, 9);
    one("size", 6, 11, doSize, 4, bold | italic, 9);
    one("all", 6, 11, doAll, 4, bold | italic, 9);
    one("whole", 0, 25, doAll, 4, bold | italic, 9);
    one("start", 0, 5, doAll, 4, bold | italic, 9);
    one("end", 20, 25, doAll, 4, bold | italic, 9);
    one("add", 6, 11, addSize, 4, bold | italic, 9);
    after_face("faceplain", 6, 11, doFace, 0);
    after_face("facebold", 6, 11, doFace, bold);
    after_face("toggle", 6, 11, doFace | doToggle, bold);
    after_face("toggle2", 2, 11, doFace | doToggle, bold);
    te = fresh();
    call(te, 6, 11, doAll, 4, bold | italic, 9);
    call(te, 0, 25, doFont, 3, 0, 12);
    report("twice", te);
    TEDispose(te);
    te = fresh();
    call(te, 4, 8, doAll, 4, bold | italic, 9);
    call(te, 6, 11, doSize, 4, 0, 24);
    report("over", te);
    TEDispose(te);
    one("empty", 6, 6, doAll, 4, bold | italic, 9);
    one("same", 6, 11, doFont, 3, 0, 12);
    plain("font", doFont);
    plain("face", doFace);
    plain("size", doSize);
    plain("all", doAll);
    probeEnd();
    return 0;
}
