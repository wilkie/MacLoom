/*
 * Where the boot leaves the System file's resource map: in the System
 * heap, below the application's zone, as Disk Copy's "Total available
 * space" (what CompactMem finds) depends on.
 *
 * * `sys`: SysMapHndl, its master pointer's contents, the map's
 *   handle size, and the master pointer's flags byte.
 * * `zones`: SysZone and ApplZone.
 * * `app`: whether the application's map (TopMapHndl's, refnum CurApRefNum)
 *   is in the application zone, and its handle's flags byte.
 * * `where` args a resource: the heap its data is in -- `A` the
 *   application's zone, `S` below it (the System heap), `R` the ROM, `-`
 *   none -- and its master pointer's flags byte. MBDF 0 (InitMenus's),
 *   KCHR 0, PAT 16 and FOND 0 have `resSysHeap`; PAT 17 has not. `WDEF`
 *   is a new window's definition procedure, not GetResource's.
 * * `heap`: HeapEnd and the application zone's zcbFree as main begins,
 *   before the Toolbox is set up.
 */

#include "probe.h"

#ifndef SYSMAP_OUT
#define SYSMAP_OUT "\psysmap.out"
#endif

#define LONG(a) (*(unsigned long *)(a))

static void where(const char *what, unsigned long h)
{
    unsigned long p;
    char *r = probeResult;

    h &= 0x00FFFFFFUL;
    p = h ? LONG(h) & 0x00FFFFFFUL : 0;
    *r++ = !p ? '-' : p >= 0x400000UL ? 'R' : p < LONG(0x2AA) ? 'S' : 'A';
    *r++ = ' ';
    r = probeHex(r, h ? *(unsigned char *)h : 0, 2);
    *r = '\0';
    probe("where", what, probeResult);
}

int main(void)
{
    static const Rect bounds = {60, 60, 160, 260};
    WindowPtr w;
    unsigned long h, top, applzone;
    unsigned long heapEnd = LONG(0x114), zcbFree = LONG(LONG(0x2AA) + 12);
    char *p;

    probeInitToolbox();
    probeOpen(SYSMAP_OUT);

    h = LONG(0xA54);
    p = probeResult;
    p = probeHex(p, h, 8); *p++ = ' ';
    p = probeHex(p, LONG(h) & 0x00FFFFFFUL, 8); *p++ = ' ';
    p = probeHex(p, GetHandleSize((Handle)h), 8); *p++ = ' ';
    p = probeHex(p, *(unsigned char *)h, 2);
    *p = '\0';
    probe("sys", "", probeResult);

    applzone = LONG(0x2AA);
    p = probeResult;
    p = probeHex(p, LONG(0x2A6), 8); *p++ = ' ';
    p = probeHex(p, applzone, 8);
    *p = '\0';
    probe("zones", "", probeResult);

    top = LONG(0xA50);
    p = probeResult;
    *p++ = (top > applzone && (LONG(top) & 0x00FFFFFFUL) > applzone) ? 'Y' : 'N';
    *p++ = ' ';
    p = probeNumber(p, *(short *)((LONG(top) & 0x00FFFFFFUL) + 20));
    *p++ = ' ';
    p = probeHex(p, *(unsigned char *)top, 2);
    *p = '\0';
    probe("app", "", probeResult);

    where("MBDF 0", (unsigned long)GetResource('MBDF', 0));
    where("KCHR 0", (unsigned long)GetResource('KCHR', 0));
    where("PAT 16", (unsigned long)GetResource('PAT ', 16));
    where("PAT 17", (unsigned long)GetResource('PAT ', 17));
    where("FOND 0", (unsigned long)GetResource('FOND', 0));
    w = NewWindow(0, &bounds, "\pw", 1, 0, (WindowPtr)-1, 0, 0);
    /* windowDefProc, its variation in the high byte. */
    where("WDEF", *(unsigned long *)((char *)w + 126));
    DisposeWindow(w);
    p = probeResult;
    p = probeHex(p, heapEnd, 8); *p++ = ' ';
    p = probeHex(p, zcbFree, 8);
    *p = '\0';
    probe("heap", "", probeResult);
    probeEnd();
    return 0;
}
