/*
 * The Notification Manager: NMInstall ($A05E) and NMRemove ($A05F), a
 * request with no mark, icon, sound, string or response -- as AllWrite's
 * "Send as E-Mail" helper installs one.
 *
 * * `call` args the call: its result (D0), and for an install the
 *   request's qType after and whether its nmReserved changed (hex).
 *   `install` a request of qType 8 (nmType); `badtype` one of qType 4;
 *   `remove` the first; `again` it removed a second time.
 */

#include "probe.h"

static NMRec rec, bad;

static long trapInstall(NMRec *r)
{
    register void *a0 __asm__("a0") = r;
    register long d0 __asm__("d0");

    __asm__ volatile(".short 0xA05E" : "=r"(d0), "+r"(a0) : : "d1", "d2", "a1", "cc", "memory");
    return d0;
}

static long trapRemove(NMRec *r)
{
    register void *a0 __asm__("a0") = r;
    register long d0 __asm__("d0");

    __asm__ volatile(".short 0xA05F" : "=r"(d0), "+r"(a0) : : "d1", "d2", "a1", "cc", "memory");
    return d0;
}

static void result(const char *name, long d0, NMRec *r)
{
    char *p = probeNumber(probeResult, (short)d0);

    if (r) {
        *p++ = ' ';
        p = probeNumber(p, r->qType);
        *p++ = ' ';
        p = probeHex(p, (unsigned long)r->nmReserved, 8);
    }
    *p = '\0';
    probe("call", name, probeResult);
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\pnotify.out");
    rec.qType = 8;
    rec.nmMark = 0;
    rec.nmIcon = 0;
    rec.nmSound = 0;
    rec.nmStr = 0;
    rec.nmResp = 0;
    rec.nmRefCon = 0x1234;
    rec.nmReserved = 0x55555555;
    result("install", trapInstall(&rec), &rec);
    bad = rec;
    bad.qType = 4;
    result("badtype", trapInstall(&bad), &bad);
    result("remove", trapRemove(&rec), 0);
    result("again", trapRemove(&rec), 0);
    probeEnd();
    return 0;
}
