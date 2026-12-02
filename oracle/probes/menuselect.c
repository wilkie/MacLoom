/*
 * MenuSelect, by a hand: menus pulled down, dragged through and let go on
 * the real hardware (probe.h's timelines), and FindWindow across a window.
 *
 * * `find`: FindWindow at a point (global), args `v,h`: its part, and 1 if
 *   it found the window, 0 for none.
 * * `select`: MenuSelect's answer, in hex, args the gesture's name; it is
 *   called with the mouseDown's place, as an application calls it.
 * * `bar`: the menu bar after it (rows 0 to 19, hex, `/`), args the name.
 * * `screen`: the whole screen, four records, after `open` and `across`,
 *   before HiliteMenu(0) -- the bits under the menus put back.
 */

#include "probe.h"

#define ROWS 342
#define ROW 64

static ProbeTimeline timeline;

static void step(short tick, short kind, short a, short b)
{
    ProbeStep *s = &timeline.steps[timeline.count++];

    s->tick = tick;
    s->kind = kind;
    s->a = a;
    s->b = b;
}

static void rows(short first, short last)
{
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    short y, x;
    char *p = probeResult;

    for (y = first; y < last; y++) {
        if (y > first)
            *p++ = '/';
        for (x = 0; x < ROW; x++)
            p = probeHex(p, base[y * ROW + x], 2);
    }
    *p = '\0';
}

static void screen(const char *name)
{
    short part;
    char *p;

    for (part = 0; part < 4; part++) {
        short first = part * 86, last = first + 86;

        rows(first, last > ROWS ? ROWS : last);
        p = probeArgs;
        while (*name)
            *p++ = *name++;
        name -= (p - probeArgs);
        *p++ = ':';
        probeNumber(p, first);
        probe("screen", probeArgs, probeResult);
    }
}

/* Plays the timeline; at its mouseDown, MenuSelect; records. */
static void gesture(const char *name, Boolean whole)
{
    EventRecord e;
    long result = -1, started;
    Boolean down = false;

    probeInputStart(&timeline);
    started = TickCount();
    while (!down && TickCount() < started + 600) {
        if (GetNextEvent(mDownMask, &e))
            down = true;
    }
    if (down)
        result = MenuSelect(e.where);
    while (!probeInputDone(&timeline) && TickCount() < started + 900)
        ;
    FlushEvents(everyEvent, 0);

    probeHex(probeResult, result, 8);
    probe("select", name, probeResult);
    rows(0, 20);
    probe("bar", name, probeResult);
    if (whole)
        screen(name);
    HiliteMenu(0);
    timeline.count = 0;
}

static void find(short v, short h, WindowPtr w)
{
    WindowPtr which;
    Point pt;
    short part;
    char *p;

    pt.v = v;
    pt.h = h;
    part = FindWindow(pt, &which);
    p = probeNumber(probeArgs, v);
    *p++ = ',';
    probeNumber(p, h);
    p = probeNumber(probeResult, part);
    *p++ = ',';
    probeNumber(p, which == w ? 1 : (which ? 2 : 0));
    probe("find", probeArgs, probeResult);
}

int main(void)
{
    static unsigned char apple[] = "\p\024";
    MenuHandle a, f, e, s;
    WindowPtr w;
    Rect bounds;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pmenuselect.out");

    a = NewMenu(128, apple);
    AppendMenu(a, (ConstStringPtr)"\pAbout Probe\311;(-");
    f = NewMenu(129, (ConstStringPtr)"\pFile");
    AppendMenu(f, (ConstStringPtr)"\pNew/N;Open\311/O;(-;Close/W;Save/S;(Save As\311;(-;Quit/Q");
    e = NewMenu(130, (ConstStringPtr)"\pEdit");
    AppendMenu(e, (ConstStringPtr)"\p(Undo/Z;(-;Cut/X;Copy/C;Paste/V;Clear");
    s = NewMenu(131, (ConstStringPtr)"\pStyle");
    AppendMenu(s, (ConstStringPtr)"\pPlain;Bold<B;Italic<I;Underline<U");
    InsertMenu(a, 0);
    InsertMenu(f, 0);
    InsertMenu(e, 0);
    InsertMenu(s, 0);
    DrawMenuBar();

    SetRect(&bounds, 50, 60, 250, 200);
    w = NewWindow(0, &bounds, (ConstStringPtr)"\pWindow", true, 0, (WindowPtr)-1L, true, 0);

    find(5, 40, w);
    find(5, 400, w);
    find(300, 400, w);
    find(50, 100, w);
    find(50, 58, w);
    find(100, 100, w);
    find(195, 245, w);
    find(199, 249, w);
    find(201, 251, w);
    find(41, 49, w);

    /* File, Open. */
    step(1, PROBE_MOVE, 10, 45);
    step(3, PROBE_DOWN, 0, 0);
    step(8, PROBE_MOVE, 44, 45);
    step(14, PROBE_UP, 0, 0);
    step(16, PROBE_MOVE, 300, 400);
    gesture("open", true);

    /* Edit, Undo: disabled. */
    step(1, PROBE_MOVE, 10, 80);
    step(3, PROBE_DOWN, 0, 0);
    step(8, PROBE_MOVE, 28, 85);
    step(14, PROBE_UP, 0, 0);
    step(16, PROBE_MOVE, 300, 400);
    gesture("undo", false);

    /* Down and up on File's title. */
    step(1, PROBE_MOVE, 10, 45);
    step(3, PROBE_DOWN, 0, 0);
    step(9, PROBE_UP, 0, 0);
    step(11, PROBE_MOVE, 300, 400);
    gesture("title", false);

    /* File, across to Edit, Cut. */
    step(1, PROBE_MOVE, 10, 45);
    step(3, PROBE_DOWN, 0, 0);
    step(7, PROBE_MOVE, 10, 85);
    step(12, PROBE_MOVE, 60, 85);
    step(17, PROBE_UP, 0, 0);
    step(19, PROBE_MOVE, 300, 400);
    gesture("across", true);

    /* In the bar, past the titles. */
    step(1, PROBE_MOVE, 10, 300);
    step(3, PROBE_DOWN, 0, 0);
    step(8, PROBE_UP, 0, 0);
    step(10, PROBE_MOVE, 300, 400);
    gesture("past", false);

    /* Style, Bold. */
    step(1, PROBE_MOVE, 10, 120);
    step(3, PROBE_DOWN, 0, 0);
    step(8, PROBE_MOVE, 44, 125);
    step(14, PROBE_UP, 0, 0);
    step(16, PROBE_MOVE, 300, 400);
    gesture("bold", false);

    /* File, let go outside it. */
    step(1, PROBE_MOVE, 10, 45);
    step(3, PROBE_DOWN, 0, 0);
    step(8, PROBE_MOVE, 44, 45);
    step(12, PROBE_MOVE, 120, 300);
    step(16, PROBE_UP, 0, 0);
    gesture("outside", false);

    probeEnd();
    return 0;
}
