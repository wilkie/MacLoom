/*
 * TextEdit's hooks by TECustomHook (_TEDispatch 12): HyperCard (Avid
 * Cataloger's, Beyond Cyberpunk's) puts a draw hook that does nothing in
 * its records, and draws their text itself.
 *
 * Each record: TENew (or TEStylNew) in a window, its view and destination
 * (10, 10, 200, 100), Geneva 12, the text "Hello there" return "Second
 * line of text" (or `wrap`'s, one paragraph over several lines).
 *
 * * `hooks` args `plain` or `styled`: for each hook (0 EOL, 1 draw, 2
 *   width, 3 hit test) what TECustomHook gave back for it in `addr` --
 *   `own`, an even address not the program's -- then `back` if a second
 *   call gave the address the first put in; then the record's long at 66
 *   (recalBack, recalLines): a handle, `app` in the application heap,
 *   its size, and its longs -- `h0` to `h3` the hooks, `0`, `own`.
 * * `draw` args the case: the draw hook's calls, `/` between -- D0 and D1
 *   (offset and length, words), A0 less the text's start, `t` if A3 is
 *   the record and A4 its handle, the pen (h, v) and the port's txFont and
 *   txSize; then `ink` the view's black pixels after, by line bands
 *   (lineHeight from the view's top), five.
 *   - `update`: TEUpdate of the view, the hook drawing nothing;
 *   - `updatedraw`: the hook drawing the text itself (DrawText of A0, D0,
 *     D1); `nohook`: TextEdit's own;
 *   - `styled`: a TEStylNew record's TEUpdate.
 * * `insert` args the case, as `draw`: the text drawn first by TextEdit's
 *   own hook, then the hook put in, then TESetSelect(at, at) and
 *   TEInsert -- `blank`, `drawn`, `own` (no hook): "XY" at 5; `start`:
 *   at 12, the second line's start; `wrapblank`, `wrapdrawn`, `wrapown`:
 *   "XXXXXXXX" at 5 in `wrap`, its lines broken again.
 */

#include "probe.h"
#include <string.h>

long rD0, rD1, rA0, rA3, rA4;
static char log[2000];
static char *lp;
static short drawing;
static TEHandle current;
static WindowPtr w;

void logHook(void);

__asm__(
    "    .globl drawHook\n"
    "drawHook:\n"
    "    movem.l %d0-%d7/%a0-%a6,-(%sp)\n"
    "    move.l %d0,rD0\n"
    "    move.l %d1,rD1\n"
    "    move.l %a0,rA0\n"
    "    move.l %a3,rA3\n"
    "    move.l %a4,rA4\n"
    "    jsr logHook\n"
    "    movem.l (%sp)+,%d0-%d7/%a0-%a6\n"
    "    rts\n"
    "    .globl dummyHook\n"
    "dummyHook:\n"
    "    rts\n");

void drawHook(void);
void dummyHook(void);

void logHook(void)
{
    char *start = *(*current)->hText;
    GrafPtr port;

    GetPort(&port);
    if (lp != log)
        *lp++ = '/';
    lp = probeNumber(lp, (short)rD0);
    *lp++ = ',';
    lp = probeNumber(lp, (short)rD1);
    *lp++ = ',';
    lp = probeNumber(lp, rA0 - (long)start);
    *lp++ = ',';
    *lp++ = (rA3 == (long)*current && rA4 == (long)current) ? 't' : 'f';
    *lp++ = ',';
    lp = probeNumber(lp, port->pnLoc.h);
    *lp++ = ',';
    lp = probeNumber(lp, port->pnLoc.v);
    *lp++ = ',';
    lp = probeNumber(lp, port->txFont);
    *lp++ = ',';
    lp = probeNumber(lp, port->txSize);
    *lp = '\0';
    if (drawing)
        DrawText((Ptr)rA0, (short)rD0, (short)rD1);
}

static const char text[] = "Hello there\rSecond line of text";

static TEHandle make(int styled, const char *t)
{
    Rect r;
    TEHandle h;

    SetPort(w);
    TextFont(3);
    TextSize(12);
    SetRect(&r, 10, 10, 200, 100);
    h = styled ? TEStyleNew(&r, &r) : TENew(&r, &r);
    TESetText((Ptr)t, strlen(t), h);
    return h;
}

/* A default hook: TextEdit's own, an even address not the program's. */
static char *own(char *p, long a)
{
    if (a && !(a & 1) && a != (long)dummyHook && a != (long)drawHook)
        strcpy(p, "own");
    else
        p = probeHex(p, a, 8) - 3;
    return p + 3;
}

static void hooks(const char *name, int styled)
{
    TEHandle h = make(styled, text);
    long old[4], again;
    char *p = probeResult;
    short i, k;
    long disp;

    for (i = 0; i < 4; i++) {
        old[i] = (long)dummyHook + 0;
        TECustomHook(i, (UniversalProcPtr *)&old[i], h);
        again = (long)drawHook;
        TECustomHook(i, (UniversalProcPtr *)&again, h);
        p = own(p, old[i]);
        if (again == (long)dummyHook)
            strcpy(p, " back"), p += 5;
        *p++ = ' ';
        /* Put TextEdit's own back. */
        TECustomHook(i, (UniversalProcPtr *)&old[i], h);
    }
    /* recalBack and recalLines: a handle in the application heap. */
    disp = *(long *)((char *)*h + 66);
    {
        long size = GetHandleSize((Handle)disp);
        strcpy(p, (disp & 0x00FFFFFFL) >= (long)ApplicationZone() ? "app " : "sys ");
        p += 4;
        p = probeNumber(p, size);
        for (i = 0; i < size / 4 && i < 12; i++) {
            long v = (*(long **)disp)[i];
            *p++ = i ? ',' : ' ';
            for (k = 0; k < 4; k++)
                if (v == old[k])
                    break;
            if (k < 4) {
                *p++ = 'h';
                p = probeNumber(p, k);
            } else if (v == 0) {
                *p++ = '0';
            } else {
                p = own(p, v);
            }
        }
    }
    probe("hooks", name, probeResult);
    TEDispose(h);
}

/* The view's ink, line band by line band. */
static char *bands(char *p, TEHandle h)
{
    short i, top = 10, lh = (*h)->lineHeight;
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    Point o;

    o.h = 0;
    o.v = 0;
    LocalToGlobal(&o);
    strcpy(p, " ink");
    p += 4;
    for (i = 0; i < 5; i++) {
        long n = 0;
        short x, y;

        for (y = top + i * lh; y < top + (i + 1) * lh && y < 100; y++)
            for (x = 10; x < 200; x++) {
                short gx = o.h + x, gy = o.v + y;
                if (base[gy * 64 + (gx >> 3)] & (0x80 >> (gx & 7)))
                    n++;
            }
        *p++ = i ? ',' : ' ';
        p = probeNumber(p, n);
    }
    return p;
}

static void draw(const char *name, int styled, int hook, int draws)
{
    TEHandle h = make(styled, text);
    long old;
    char *p;

    current = h;
    lp = log;
    *lp = '\0';
    drawing = draws;
    EraseRect(&w->portRect);
    if (hook) {
        old = (long)drawHook;
        TECustomHook(1, (UniversalProcPtr *)&old, h);
    }
    TEUpdate(&(*h)->viewRect, h);
    p = probeResult;
    strcpy(p, log);
    p += strlen(p);
    bands(p, h);
    probe("draw", name, probeResult);
    TEDispose(h);
}

/* The text drawn by TextEdit's own hook, then the hook put in, then an
   insertion. */
static void insert(const char *name, const char *t, short at, const char *what, int hook, int draws)
{
    TEHandle h = make(0, t);
    long old;
    char *p;

    current = h;
    EraseRect(&w->portRect);
    TEUpdate(&(*h)->viewRect, h);
    lp = log;
    *lp = '\0';
    drawing = draws;
    if (hook) {
        old = (long)drawHook;
        TECustomHook(1, (UniversalProcPtr *)&old, h);
    }
    TESetSelect(at, at, h);
    TEInsert((Ptr)what, strlen(what), h);
    p = probeResult;
    strcpy(p, log);
    p += strlen(p);
    bands(p, h);
    probe("insert", name, probeResult);
    TEDispose(h);
}

static const char wrap[] = "Hello there friends of mine, and some more words to wrap";

int main(void)
{
    Rect bounds;

    probeInitToolbox();
    HideCursor();
    probeOpen("\ptehook.out");
    SetRect(&bounds, 40, 60, 300, 220);
    w = NewWindow(0, &bounds, (ConstStringPtr)"\pHooks", true, 2, (WindowPtr)-1L, false, 0);
    SetPort(w);
    hooks("plain", 0);
    hooks("styled", 1);
    draw("update", 0, 1, 0);
    draw("updatedraw", 0, 1, 1);
    draw("nohook", 0, 0, 0);
    draw("styled", 1, 1, 0);
    insert("blank", text, 5, "XY", 1, 0);
    insert("drawn", text, 5, "XY", 1, 1);
    insert("own", text, 5, "XY", 0, 0);
    insert("start", text, 12, "XY", 1, 0);
    insert("wrapblank", wrap, 5, "XXXXXXXX", 1, 0);
    insert("wrapdrawn", wrap, 5, "XXXXXXXX", 1, 1);
    insert("wrapown", wrap, 5, "XXXXXXXX", 0, 0);
    probeEnd();
    return 0;
}
