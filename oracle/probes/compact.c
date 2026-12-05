/*
 * The heap compacted and purged: which blocks move, and where.
 *
 * * `gap` args the trap: handles A, B and C of 100 bytes each, made in
 *   turn, B disposed of, then CompactMem($800000) or MaxMem: C's block
 *   less A's before and after, and whether A's block moved (Y/N).
 * * `locked`: A, B, L and C, L locked, B disposed of, CompactMem: L's
 *   block less A's before and after, C's less L's before and after.
 * * `purge` args the trap: P purgeable, Q purgeable and locked, R plain,
 *   then PurgeMem($800000), MaxMem or CompactMem($800000): each master
 *   pointer nil (0) or not (1), then MemErr.
 * * `ptr`: a handle H of 1000 bytes, then NewPtr(16): the pointer less
 *   H's block as it was, and H's block's move.
 * * `flags` args a System 'STR ' resource: its master pointer's flags as
 *   GetResource leaves them -- -8190's attributes purgeable, -16454's
 *   locked, -16096's neither.
 * Offsets in hex, signed.
 */

#include "probe.h"

#define BLOCK(h) ((long)*(Handle)(h) & 0x00FFFFFFL)

static char *off(char *p, long d)
{
    if (d < 0) {
        *p++ = '-';
        d = -d;
    }
    p = probeHex(p, d, 6);
    *p++ = ' ';
    *p = '\0';
    return p;
}

static void squeeze(int which)
{
    if (which == 0)
        CompactMem(0x800000L);
    else if (which == 1)
        MaxMem(0);
    else
        PurgeMem(0x800000L);
}

static void gap(int which, const char *name)
{
    Handle a = NewHandle(100), b = NewHandle(100), c = NewHandle(100);
    long a0 = BLOCK(a), c0 = BLOCK(c);
    char *p = probeResult;

    DisposeHandle(b);
    squeeze(which);
    p = off(p, c0 - a0);
    p = off(p, BLOCK(c) - BLOCK(a));
    *p++ = BLOCK(a) == a0 ? 'N' : 'Y';
    *p = '\0';
    probe("gap", name, probeResult);
    DisposeHandle(a);
    DisposeHandle(c);
}

static void locked(void)
{
    Handle a = NewHandle(100), b = NewHandle(100), l = NewHandle(100),
           c = NewHandle(100);
    long a0, l0, c0;
    char *p = probeResult;

    HLock(l);
    a0 = BLOCK(a); l0 = BLOCK(l); c0 = BLOCK(c);
    DisposeHandle(b);
    CompactMem(0x800000L);
    p = off(p, l0 - a0);
    p = off(p, BLOCK(l) - BLOCK(a));
    p = off(p, c0 - l0);
    p = off(p, BLOCK(c) - BLOCK(l));
    *p = '\0';
    probe("locked", "", probeResult);
    HUnlock(l);
    DisposeHandle(a);
    DisposeHandle(l);
    DisposeHandle(c);
}

static void purge(int which, const char *name)
{
    Handle pp = NewHandle(100), q = NewHandle(100), r = NewHandle(100);
    char *p = probeResult;

    HPurge(pp);
    HPurge(q);
    HLock(q);
    squeeze(which);
    *p++ = *pp ? '1' : '0';
    *p++ = *q ? '1' : '0';
    *p++ = *r ? '1' : '0';
    *p++ = ' ';
    p = probeNumber(p, MemError());
    *p = '\0';
    probe("purge", name, probeResult);
    HUnlock(q);
    DisposeHandle(pp);
    DisposeHandle(q);
    DisposeHandle(r);
}

static void ptr(void)
{
    Handle h = NewHandle(1000);
    long h0 = BLOCK(h);
    Ptr x = NewPtr(16);
    char *p = probeResult;

    p = off(p, ((long)x & 0x00FFFFFFL) - h0);
    p = off(p, BLOCK(h) - h0);
    *p = '\0';
    probe("ptr", "", probeResult);
    DisposePtr(x);
    DisposeHandle(h);
}

static void flags(short id, const char *name)
{
    Handle h = GetResource('STR ', id);
    char *p = probeResult;

    p = probeHex(p, h ? *(unsigned char *)h : 0xEE, 2);
    *p = '\0';
    probe("flags", name, probeResult);
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\pcompact.out");
    gap(0, "CompactMem");
    gap(1, "MaxMem");
    gap(2, "PurgeMem");
    locked();
    purge(2, "PurgeMem");
    purge(1, "MaxMem");
    purge(0, "CompactMem");
    ptr();
    flags(-8190, "purgeable");
    flags(-16454, "locked");
    flags(-16096, "plain");
    probeEnd();
    return 0;
}
