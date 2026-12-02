/*
 * The Event Manager, as windows come and go: which events GetNextEvent
 * gives, in what order, and what update events leave behind.
 *
 * * `ev`: one GetNextEvent(everyEvent) -- args `<step>:<n>`, the result
 *   `<returned>,<what>,<message>,<modifiers hex>,<where v:h>`; a window in
 *   the message is named `w1` or `w2`, as its address is not the same on
 *   every machine.
 * * `update`: for an update event, args as its `ev`'s: the window's update
 *   region (global) before BeginUpdate, its visRgn (local) between
 *   BeginUpdate and EndUpdate, and its update region after, joined by ` | `.
 * * `avail`: EventAvail and GetNextEvent with masks, PostEvent's result.
 *
 * Steps: `start` before any window; `new` after a window is made; `inval`
 * after InvalRect; `valid` after InvalRect and a ValidRect of part of it;
 * `second` after a second window over the first; `select` after
 * SelectWindow of the first; `post` the application events; `dispose` after
 * DisposeWindow of the front window.
 */

#include "rgnprobe.h"

static WindowPtr w1, w2;

/* PostEvent, a register-based OS trap Retro68 has no glue for: the event's
   code in A0, its message in D0, the result in D0. */
static short post(short code, long message)
{
    register long d0 asm("d0") = message;
    register long a0 asm("a0") = code;

    asm volatile(".short 0xA02F" : "+r"(d0), "+r"(a0) : : "d1", "d2", "a1", "cc", "memory");
    return (short)d0;
}

static char *name(char *p, long message)
{
    if (message == (long)w1 && w1) {
        *p++ = 'w';
        *p++ = '1';
        return p;
    }
    if (message == (long)w2 && w2) {
        *p++ = 'w';
        *p++ = '2';
        return p;
    }
    return probeHex(p, message, 8);
}

static char *step(char *p, const char *s, short n)
{
    while (*s)
        *p++ = *s++;
    *p++ = ':';
    return probeNumber(p, n);
}

static char *event(char *p, Boolean got, const EventRecord *e)
{
    p = probeNumber(p, got ? 1 : 0);
    *p++ = ',';
    p = probeNumber(p, e->what);
    *p++ = ',';
    p = name(p, e->message);
    *p++ = ',';
    p = probeHex(p, (unsigned short)e->modifiers, 4);
    *p++ = ',';
    p = probeNumber(p, e->where.v);
    *p++ = ':';
    return probeNumber(p, e->where.h);
}

/* GetNextEvent `count` times, each recorded; updates handled. */
static void poll(const char *s, short count)
{
    EventRecord e;
    Boolean got;
    WindowPeek w;
    short n;
    char *p;

    for (n = 0; n < count; n++) {
        got = GetNextEvent(everyEvent, &e);
        step(probeArgs, s, n);
        *event(probeResult, got, &e) = '\0';
        probe("ev", probeArgs, probeResult);
        if (got && e.what == updateEvt) {
            w = (WindowPeek)e.message;
            p = rgnFormat(probeResult, w->updateRgn);
            BeginUpdate((WindowPtr)w);
            *p++ = ' '; *p++ = '|'; *p++ = ' ';
            p = rgnFormat(p, w->port.visRgn);
            EndUpdate((WindowPtr)w);
            *p++ = ' '; *p++ = '|'; *p++ = ' ';
            rgnFormat(p, w->updateRgn);
            probe("update", probeArgs, probeResult);
        }
    }
}

static WindowPtr make(short top, short left, const char *title)
{
    Rect bounds;

    SetRect(&bounds, left, top, left + 200, top + 140);
    return NewWindow(0, &bounds, (ConstStringPtr)title, true, 0, (WindowPtr)-1L, true, 0);
}

int main(void)
{
    EventRecord e;
    Rect r;
    Boolean got;
    char *p;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pevents.out");

    poll("start", 3);

    w1 = make(50, 40, "\pFirst");
    poll("new", 4);

    SetPort(w1);
    SetRect(&r, 10, 20, 60, 50);
    InvalRect(&r);
    poll("inval", 3);

    SetRect(&r, 0, 0, 100, 100);
    InvalRect(&r);
    SetRect(&r, 0, 0, 50, 100);
    ValidRect(&r);
    poll("valid", 3);

    w2 = make(110, 150, "\pSecond");
    poll("second", 6);

    SelectWindow(w1);
    poll("select", 6);

    /* The application's own events, and the masks. */
    p = probeNumber(probeResult, post(app1Evt, 42));
    *p++ = ',';
    probeNumber(p, post(app2Evt, 43));
    probe("avail", "post", probeResult);
    got = EventAvail(everyEvent, &e);
    *event(probeResult, got, &e) = '\0';
    probe("avail", "everyEvent", probeResult);
    got = GetNextEvent(app2Mask, &e);
    *event(probeResult, got, &e) = '\0';
    probe("avail", "app2Mask", probeResult);
    got = GetNextEvent(mDownMask, &e);
    *event(probeResult, got, &e) = '\0';
    probe("avail", "mDownMask", probeResult);
    poll("post", 3);

    post(app1Evt, 1);
    post(app2Evt, 2);
    post(app3Evt, 3);
    FlushEvents(app1Mask | app3Mask, 0);
    poll("flush", 3);

    DisposeWindow(w1);
    w1 = 0;
    poll("dispose", 6);

    probeEnd();
    return 0;
}
