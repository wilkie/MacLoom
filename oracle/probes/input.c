/*
 * The mouse and keyboard, as the System makes events of them: a timeline
 * of clicks, a drag, and keys -- plain, shifted, with Command -- played on
 * the hardware (probe.h), and every event GetNextEvent gives while it
 * plays and a little after.
 *
 * * `ev`: each event that is not null, in order, args its index: what,
 *   message (hex), modifiers (hex), where (v:h).
 * * `after`: GetMouse (local to the screen port), Button(), and
 *   SysEvtMask, once the timeline is done.
 */

#include "probe.h"

static ProbeTimeline timeline;

static void step(short tick, short kind, short a, short b)
{
    ProbeStep *s = &timeline.steps[timeline.count++];

    s->tick = tick;
    s->kind = kind;
    s->a = a;
    s->b = b;
}

#define MAX_EVENTS 64

static EventRecord events[MAX_EVENTS];
static short got;

int main(void)
{
    EventRecord e;
    long done = 0;
    Point where;
    short i;
    char *p;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pinput.out");
    FlushEvents(everyEvent, 0);

    step(2, PROBE_MOVE, 100, 200);
    step(4, PROBE_DOWN, 0, 0);
    step(8, PROBE_UP, 0, 0);
    step(10, PROBE_MOVE, 150, 250);
    step(12, PROBE_DOWN, 0, 0);
    step(15, PROBE_UP, 0, 0);
    step(18, PROBE_KEY_DOWN, PROBE_KEY_A, 0);
    step(22, PROBE_KEY_UP, PROBE_KEY_A, 0);
    step(26, PROBE_KEY_DOWN, PROBE_KEY_RETURN, 0);
    step(30, PROBE_KEY_UP, PROBE_KEY_RETURN, 0);
    step(34, PROBE_KEY_DOWN, PROBE_KEY_SHIFT, 0);
    step(38, PROBE_KEY_DOWN, PROBE_KEY_A, 0);
    step(42, PROBE_KEY_UP, PROBE_KEY_A, 0);
    step(46, PROBE_KEY_UP, PROBE_KEY_SHIFT, 0);
    step(50, PROBE_KEY_DOWN, PROBE_KEY_COMMAND, 0);
    step(54, PROBE_KEY_DOWN, PROBE_KEY_Q, 0);
    step(58, PROBE_KEY_UP, PROBE_KEY_Q, 0);
    step(62, PROBE_KEY_UP, PROBE_KEY_COMMAND, 0);
    step(66, PROBE_KEY_DOWN, PROBE_KEY_1, 0);
    step(70, PROBE_KEY_UP, PROBE_KEY_1, 0);
    step(74, PROBE_KEY_DOWN, PROBE_KEY_SPACE, 0);
    step(78, PROBE_KEY_UP, PROBE_KEY_SPACE, 0);
    step(82, PROBE_DOWN, 0, 0);
    step(86, PROBE_MOVE, 160, 260);
    step(90, PROBE_UP, 0, 0);
    step(94, PROBE_MOVE, 40, 30);

    probeInputStart(&timeline);
    for (;;) {
        if (GetNextEvent(everyEvent, &e) && got < MAX_EVENTS)
            events[got++] = e;
        if (!done && timeline.state == 2)
            done = TickCount();
        if (done && TickCount() > done + 30)
            break;
    }
    probeInputDone(&timeline);

    for (i = 0; i < got; i++) {
        p = probeNumber(probeResult, events[i].what);
        *p++ = ',';
        p = probeHex(p, events[i].message, 8);
        *p++ = ',';
        p = probeHex(p, (unsigned short)events[i].modifiers, 4);
        *p++ = ',';
        p = probeNumber(p, events[i].where.v);
        *p++ = ':';
        probeNumber(p, events[i].where.h);
        probeNumber(probeArgs, i);
        probe("ev", probeArgs, probeResult);
    }

    GetMouse(&where);
    p = probeNumber(probeResult, where.v);
    *p++ = ':';
    p = probeNumber(p, where.h);
    *p++ = ',';
    p = probeNumber(p, Button());
    *p++ = ',';
    probeHex(p, *(unsigned short *)0x0144, 4);
    probe("after", "", probeResult);

    probeEnd();
    return 0;
}
