/*
 * InitZone ($A019), as Apple Personal Diagnostics calls it: a small zone
 * of the program's own, in a block of 368 bytes, two master pointers.
 *
 * * `zone` args the case: the result (D0); whether TheZone ($0118) is the
 *   new zone after (1/0); the header's first 52 bytes as offsets from the
 *   zone's start where they are addresses within it (`+n`), else in hex,
 *   `,` between, a long each -- `sparePtr` (44) left out, `-`: the
 *   System's patch puts its own routine there.
 *   - `small`: 368 bytes, 2 masters, no grow procedure;
 *   - `bigger`: 2048 bytes, 8 masters.
 * * `alloc` args the case: after SetZone(the zone), NewHandle(16): the
 *   handle's master pointer and its block as offsets from the zone (`out`
 *   if outside), then FreeMem's answer, then MemError.
 */

#include "probe.h"

static void run(const char *name, long size, short masters)
{
    Ptr block = NewPtr(size);
    THz saved = GetZone();
    char *p = probeResult;
    long start = (long)block, limit = (long)block + size, i;
    struct {
        Ptr startPtr, limitPtr;
        short cMoreMasters;
        ProcPtr pGrowZone;
    } pb;
    register long d0 __asm__("d0");
    register void *a0 __asm__("a0") = &pb;

    pb.startPtr = block;
    pb.limitPtr = (Ptr)limit;
    pb.cMoreMasters = masters;
    pb.pGrowZone = 0;
    __asm__ volatile(".short 0xA019" : "=d"(d0) : "a"(a0) : "d1", "d2", "a1", "memory");
    p = probeNumber(p, (short)d0);
    *p++ = ' ';
    *p++ = (*(long *)0x0118 == start) ? '1' : '0';
    for (i = 0; i < 52; i += 4) {
        long v = *(long *)(start + i);

        *p++ = i ? ',' : ' ';
        if (i == 44)
            *p++ = '-';
        else if (v >= start && v <= limit) {
            *p++ = '+';
            p = probeNumber(p, v - start);
        } else
            p = probeHex(p, v, 8);
    }
    *p = '\0';
    probe("zone", name, probeResult);
    {
        Handle h;
        long free;
        OSErr err;

        SetZone((THz)block);
        h = NewHandle(16);
        err = MemError();
        free = FreeMem();
        SetZone(saved);
        p = probeResult;
        if (h && (long)h >= start && (long)h < limit)
            p = probeNumber(p, (long)h - start);
        else {
            *p++ = 'o', *p++ = 'u', *p++ = 't';
        }
        *p++ = ',';
        if (h && (long)*h >= start && (long)*h < limit)
            p = probeNumber(p, (long)*h - start);
        else {
            *p++ = 'o', *p++ = 'u', *p++ = 't';
        }
        *p++ = ' ';
        p = probeNumber(p, free);
        *p++ = ' ';
        p = probeNumber(p, err);
        *p = '\0';
        probe("alloc", name, probeResult);
    }
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\pinitzone.out");
    run("small", 368, 2);
    run("bigger", 2048, 8);
    probeEnd();
    return 0;
}
