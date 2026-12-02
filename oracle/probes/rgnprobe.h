/*
 * A region recorded as its bytes, for the probes that make regions: its
 * size, its bounding box, then its data as hex words -- the scan lines of
 * inversion points QuickDraw keeps after the first ten bytes:
 *
 *     rgnSize:top:left:bottom:right:data
 *
 * A region's handle is an address of the machine's and is never recorded;
 * what it holds is.
 */

#ifndef RGNPROBE_H
#define RGNPROBE_H

#include "probe.h"

static char *rgnFormat(char *p, RgnHandle h)
{
    RgnPtr r = *h;
    short size = r->rgnSize;
    unsigned char *bytes = (unsigned char *)r;
    short i;

    p = probeNumber(p, size);
    *p++ = ':';
    p = probeNumber(p, r->rgnBBox.top);
    *p++ = ':';
    p = probeNumber(p, r->rgnBBox.left);
    *p++ = ':';
    p = probeNumber(p, r->rgnBBox.bottom);
    *p++ = ':';
    p = probeNumber(p, r->rgnBBox.right);
    *p++ = ':';
    /* The data, beyond the ten bytes of size and box; a sane bound kept. */
    for (i = 10; i < size && i < 10 + 900; i++)
        p = probeHex(p, bytes[i], 2);
    *p = '\0';
    return p;
}

static void rgnRecord(const char *function, const char *args, RgnHandle h)
{
    rgnFormat(probeResult, h);
    probe(function, args, probeResult);
}

#endif
