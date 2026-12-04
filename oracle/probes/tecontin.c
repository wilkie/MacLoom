/*
 * TEContinuousStyle (_TEDispatch 10), as Apple Personal Diagnostics calls
 * it: which of a selection's font, face, size and colour are the same
 * throughout it.
 *
 * A styled record (TEStyleNew, Geneva 12 in the port) given "AAAABBBBCCCC"
 * by TEStyleInsert in three runs: 0 Geneva 12 plain, 4 Geneva 12 bold, 8
 * Times 12 bold italic. Each case selects, then calls with a mode.
 *
 * * `cont` args the case `from-to-mode`: the result (1/0), the mode
 *   after, then aStyle's font, face, size (the style record filled with
 *   $5A first, so what is left untouched shows).
 * * `get` args the offset: TEGetStyle's font, face, size, then the line
 *   height and ascent it gives.
 */

#include "probe.h"
#include <string.h>

static TEHandle te;

static void put(unsigned char *p, short v)
{
    p[0] = v >> 8;
    p[1] = v;
}

static void run(short from, short to, short mode)
{
    TextStyle st;
    short m = mode;
    Boolean r;
    char *p = probeArgs;

    p = probeNumber(p, from);
    *p++ = '-';
    p = probeNumber(p, to);
    *p++ = '-';
    p = probeNumber(p, mode);
    *p = '\0';
    TESetSelect(from, to, te);
    memset(&st, 0x5A, sizeof st);
    r = TEContinuousStyle(&m, &st, te);
    p = probeNumber(probeResult, r ? 1 : 0);
    *p++ = ' ';
    p = probeNumber(p, m);
    *p++ = ' ';
    p = probeNumber(p, st.tsFont);
    *p++ = ',';
    p = probeNumber(p, ((unsigned char *)&st)[2]);
    *p++ = ',';
    p = probeNumber(p, st.tsSize);
    *p = '\0';
    probe("cont", probeArgs, probeResult);
}

static void get(short offset)
{
    TextStyle st;
    short lh = 0x5A5A, fa = 0x5A5A;
    char *p;

    memset(&st, 0x5A, sizeof st);
    TEGetStyle(offset, &st, &lh, &fa, te);
    p = probeNumber(probeArgs, offset);
    *p = '\0';
    p = probeNumber(probeResult, st.tsFont);
    *p++ = ',';
    p = probeNumber(p, ((unsigned char *)&st)[2]);
    *p++ = ',';
    p = probeNumber(p, ((unsigned char *)&st)[3]);
    *p++ = ',';
    p = probeNumber(p, st.tsSize);
    *p++ = ' ';
    p = probeNumber(p, lh);
    *p++ = ',';
    p = probeNumber(p, fa);
    *p = '\0';
    probe("get", probeArgs, probeResult);
}

int main(void)
{
    Rect r;
    static unsigned char scrap[2 + 3 * 20];
    static const short fonts[3] = {3, 3, 20}, faces[3] = {0, 1, 3}, starts[3] = {0, 4, 8};
    short i;
    Handle sh;

    probeInitToolbox();
    HideCursor();
    probeOpen("\ptecontin.out");
    SetPort(qd.thePort);
    TextFont(3);
    TextSize(12);
    SetRect(&r, 10, 40, 300, 200);
    te = TEStyleNew(&r, &r);
    put(scrap, 3);
    for (i = 0; i < 3; i++) {
        unsigned char *e = scrap + 2 + 20 * i;

        memset(e, 0, 20);
        put(e + 2, starts[i]);
        put(e + 4, 16);
        put(e + 6, 12);
        put(e + 8, fonts[i]);
        e[10] = faces[i];
        put(e + 12, 12);
    }
    sh = NewHandle(sizeof scrap);
    memcpy(*sh, scrap, sizeof scrap);
    TEStyleInsert("AAAABBBBCCCC", 12, (StScrpHandle)sh, te);
    run(1, 3, 15);
    run(2, 6, 15);
    run(5, 10, 15);
    run(0, 12, 15);
    run(2, 6, 2);
    run(2, 6, 5);
    run(4, 4, 15);
    run(6, 6, 15);
    run(0, 0, 15);
    run(12, 12, 15);
    run(5, 10, 3);
    {
        static const short offs[] = {0, 3, 4, 5, 8, 11, 12, 13, -1};

        for (i = 0; i < (short)(sizeof offs / sizeof offs[0]); i++)
            get(offs[i]);
    }
    probeEnd();
    return 0;
}
