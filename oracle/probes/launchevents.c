/*
 * The events waiting when a program starts, as Art Importer finds one: its
 * splash screen waits for an event other than an update
 * (GetNextEvent(222)), and on the Mac goes before 600 ticks.
 *
 * * `peek`: the first event OSEventAvail(everyEvent) sees after the Init
 *   calls -- what, message (hex), where (v,h), modifiers (hex) -- or
 *   `none`. (Its `when` is left out: the hard disk's, 84 or 85 ticks
 *   before the program's start on the Mac, is the boot's timing.)
 * * `first`: then GetNextEvent(everyEvent) once, its answer (1/0) and the
 *   event, as `peek` -- a disk-inserted event's message given MountVol's
 *   result in its high word.
 * * `os` args the index: each event GetOSEvent(everyEvent) takes then,
 *   `end` past the last.
 * * `gne` args the index: then GetNextEvent(222) polled for 300 ticks,
 *   each event it gives that way.
 */

#include "probe.h"

#ifndef LAUNCHEVENTS_OUT
#define LAUNCHEVENTS_OUT "\plaunchevents.out"
#endif

static long t0;

static void put(const char *fn, short i, EventRecord *e)
{
    char *p = probeResult;

    probeNumber(probeArgs, i);
    p = probeNumber(p, e->what);
    *p++ = ' ';
    p = probeHex(p, e->message, 8);
    *p++ = ' ';
    p = probeNumber(p, e->where.v);
    *p++ = ',';
    p = probeNumber(p, e->where.h);
    *p++ = ' ';
    p = probeHex(p, e->modifiers, 4);
    *p = '\0';
    probe(fn, probeArgs, probeResult);
}

int main(void)
{
    static EventRecord got[16];
    EventRecord e, peek, first;
    short n = 0, i, any, gave;

    t0 = *(long *)0x016A;
    probeInitToolbox();
    any = OSEventAvail(everyEvent, &peek);
    gave = GetNextEvent(everyEvent, &first);
    while (n < 16 && GetOSEvent(everyEvent, &got[n]))
        n++;
    HideCursor();
    probeOpen(LAUNCHEVENTS_OUT);
    if (any)
        put("peek", 0, &peek);
    else
        probe("peek", "0", "none");
    probeNumber(probeArgs, gave);
    put("first", gave, &first);
    for (i = 0; i < n; i++)
        put("os", i, &got[i]);
    probeNumber(probeArgs, n);
    probe("os", probeArgs, "end");
    n = 0;
    {
        long until = *(long *)0x016A + 300;

        while (*(long *)0x016A < until && n < 16)
            if (GetNextEvent(222, &e) && e.what != updateEvt)
                put("gne", n++, &e);
    }
    probeNumber(probeArgs, n);
    probe("gne", probeArgs, "end");
    probeEnd();
    return 0;
}
