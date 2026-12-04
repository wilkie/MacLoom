/*
 * Booted from the hard disk (record.mjs --disk hd), as Art Importer is:
 * FlushEvents(everyEvent, 0) at once, then the queue polled -- whether the
 * SCSI disk's disk-inserted event (`launcheventshd`) comes again after it.
 *
 * * `before`: whether OSEventAvail(everyEvent) saw a disk-inserted event
 *   just before the flush (`disk`, else `none`).
 * * `after` args the index: each event GetOSEvent(everyEvent) takes in
 *   the 600 ticks after the flush -- what, message (hex), and its `when`
 *   less the flush's ticks, rounded down to tens: before the flush, the
 *   same event, never taken off; `end` past the last.
 */

#include "probe.h"

int main(void)
{
    static EventRecord got[8];
    EventRecord e;
    long t0, until;
    short n = 0, i;
    char *p;

    EventRecord pre;
    short had = OSEventAvail(everyEvent, &pre) && pre.what == diskEvt;

    FlushEvents(everyEvent, 0);
    t0 = *(volatile long *)0x016A;
    probeInitToolbox();
    until = t0 + 600;
    while (*(volatile long *)0x016A < until && n < 8)
        if (GetOSEvent(everyEvent, &e)) {
            got[n++] = e;
        }
    HideCursor();
    probeOpen("\pflushdiskhd.out");
    probe("before", "", had ? "disk" : "none");
    for (i = 0; i < n; i++) {
        probeNumber(probeArgs, i);
        p = probeNumber(probeResult, got[i].what);
        *p++ = ' ';
        p = probeHex(p, got[i].message, 8);
        *p++ = ' ';
        probeNumber(p, (got[i].when - t0) / 10 * 10);
        probe("after", probeArgs, probeResult);
    }
    probeNumber(probeArgs, n);
    probe("after", probeArgs, "end");
    probeEnd();
    return 0;
}
