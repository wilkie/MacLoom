/*
 * TrackControl, by a hand: buttons, a check box, and scroll bars' arrows,
 * pages and thumbs pressed, dragged and let go on the hardware (probe.h's
 * timelines), each found as an application finds it -- the mouseDown's
 * place made local, FindControl, TrackControl with no action procedure.
 *
 * * `track`: args the gesture's name: FindControl's part, TrackControl's
 *   answer, and the control's value after.
 * * `screen`: the whole screen, four records, after `thumb` and at the end.
 */

#include "probe.h"

#define ROWS 342
#define ROW 64

static ProbeTimeline timeline;
static WindowPtr w;

static void step(short tick, short kind, short a, short b)
{
    ProbeStep *s = &timeline.steps[timeline.count++];

    s->tick = tick;
    s->kind = kind;
    s->a = a;
    s->b = b;
}

static void screen(const char *name)
{
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    short part, y, x;
    char *p;

    for (part = 0; part < 4; part++) {
        short first = part * 86, last = first + 86;

        if (last > ROWS)
            last = ROWS;
        p = probeResult;
        for (y = first; y < last; y++) {
            if (y > first)
                *p++ = '/';
            for (x = 0; x < ROW; x++)
                p = probeHex(p, base[y * ROW + x], 2);
        }
        *p = '\0';
        p = probeArgs;
        while (*name)
            *p++ = *name++;
        name -= (p - probeArgs);
        *p++ = ':';
        probeNumber(p, first);
        probe("screen", probeArgs, probeResult);
    }
}

/* A press at (v, h), global; the mouse moved to each of `moves` while it
 * is down; let go; then away. */
static void gesture(const char *name, short v, short h, short n, const short *moves)
{
    EventRecord e;
    ControlHandle c = 0;
    Point pt;
    long started;
    short found = -1, tracked = -1, value = -1, i, t = 1;
    Boolean down = false;
    char *p;

    step(t++, PROBE_MOVE, v, h);
    step(t += 2, PROBE_DOWN, 0, 0);
    for (i = 0; i < n; i++)
        step(t += 4, PROBE_MOVE, moves[2 * i], moves[2 * i + 1]);
    step(t += 4, PROBE_UP, 0, 0);
    step(t += 2, PROBE_MOVE, 330, 500);

    probeInputStart(&timeline);
    started = TickCount();
    while (!down && TickCount() < started + 600)
        if (GetNextEvent(mDownMask, &e))
            down = true;
    if (down) {
        pt = e.where;
        GlobalToLocal(&pt);
        found = FindControl(pt, w, &c);
        if (c) {
            tracked = TrackControl(c, pt, 0);
            value = GetControlValue(c);
        }
    }
    while (!probeInputDone(&timeline) && TickCount() < started + 900)
        ;
    FlushEvents(everyEvent, 0);
    timeline.count = 0;

    p = probeNumber(probeResult, found);
    *p++ = ',';
    p = probeNumber(p, tracked);
    *p++ = ',';
    probeNumber(p, value);
    probe("track", name, probeResult);
}

static ControlHandle make(short top, short left, short bottom, short right,
                          const char *title, short value, short min, short max, short proc)
{
    Rect r;

    SetRect(&r, left, top, right, bottom);
    return NewControl(w, &r, (ConstStringPtr)title, true, value, min, max, proc, 0);
}

int main(void)
{
    static const short out[] = { 60, 120 };
    static const short thumb[] = { 132, 278, 152, 278 };
    static const short slop[] = { 248, 70, 330, 84 };
    static const short hthumb[] = { 248, 70, 249, 84 };
    Rect bounds;

    probeInitToolbox();
    HideCursor();
    probeOpen("\ptrackcontrol.out");

    SetRect(&bounds, 20, 40, 480, 320);
    w = NewWindow(0, &bounds, (ConstStringPtr)"\pControls", true, 2, (WindowPtr)-1L, false, 0);
    SetPort(w);
    make(10, 10, 30, 80, "\pOK", 0, 0, 1, pushButProc);
    make(40, 10, 56, 140, "\pCheck Box", 0, 0, 1, checkBoxProc);
    make(10, 250, 190, 266, "\p", 30, 0, 100, scrollBarProc);
    make(200, 10, 216, 240, "\p", 0, 0, 10, scrollBarProc);

    gesture("button", 60, 60, 0, 0);
    gesture("buttonout", 60, 60, 1, out);
    gesture("check", 88, 40, 0, 0);
    gesture("up", 58, 278, 0, 0);
    gesture("pagedown", 190, 278, 0, 0);
    gesture("thumb", 112, 278, 2, thumb);
    screen("thumb");
    gesture("hslop", 248, 54, 2, slop);
    gesture("hthumb", 248, 54, 2, hthumb);
    screen("end");

    probeEnd();
    return 0;
}
