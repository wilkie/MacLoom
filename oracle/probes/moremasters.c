/*
 * MoreMasters: the master pointers it adds, and the order NewHandle gives
 * them out in -- AutoLaunch Pro calls it four times as it starts.
 *
 * * `free`: what FreeMem falls by across one MoreMasters, and MemErr.
 * * `next` args the step: a new handle's master pointer less the one
 *   before it (in hex, signed), after the steps the args name.
 * * `reuse`: a handle disposed of, and the next new handle's master
 *   pointer less the disposed one's.
 */

#include "probe.h"

static long last;

static void step(const char *what)
{
    Handle h = NewHandle(4);
    long d = (long)h - last;
    char *p = probeResult;

    if (d < 0) {
        *p++ = '-';
        d = -d;
    }
    p = probeHex(p, d, 6);
    *p = '\0';
    probe("next", what, probeResult);
    last = (long)h;
}

int main(void)
{
    long before;
    Handle a, b;
    char *p;

    probeInitToolbox();
    probeOpen("\pmoremasters.out");

    last = (long)NewHandle(4);
    step("plain 1");
    step("plain 2");

    before = FreeMem();
    MoreMasters();
    p = probeResult;
    p = probeNumber(p, before - FreeMem());
    *p++ = ' ';
    p = probeNumber(p, MemError());
    *p = '\0';
    probe("free", "", probeResult);

    step("after 1");
    step("after 2");
    step("after 3");
    MoreMasters();
    MoreMasters();
    step("after two more 1");
    step("after two more 2");

    a = NewHandle(4);
    b = NewHandle(4);
    DisposeHandle(a);
    last = (long)a;
    step("reuse a");
    DisposeHandle(b);
    last = (long)b;
    step("reuse b");
    probeEnd();
    return 0;
}
