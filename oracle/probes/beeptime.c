/*
 * How long SysBeep takes on the Plus under System 6.0.8, and how long a
 * program's quitting and launching take -- BirthAlert and ZipIt Drop Box
 * beep twice and return from main, again and again.
 *
 * * `beep` args the duration: the ticks from just before SysBeep to just
 *   after it, each case taken three times, `,` between -- a tick boundary
 *   waited for first.
 */

#include "probe.h"

static long waitTick(void)
{
    long t = TickCount();

    while (TickCount() == t)
        ;
    return t + 1;
}

int main(void)
{
    static const short durations[] = { 0, 1, 2, 10, 30, 60, 120 };
    unsigned i;
    int k;
    char *p;
    long t;

    probeInitToolbox();
    probeOpen("\pbeeptime.out");
    for (i = 0; i < sizeof durations / sizeof durations[0]; i++) {
        p = probeResult;
        for (k = 0; k < 3; k++) {
            if (k)
                *p++ = ',';
            t = waitTick();
            SysBeep(durations[i]);
            p = probeNumber(p, TickCount() - t);
        }
        probeNumber(probeArgs, durations[i]);
        probe("beep", probeArgs, probeResult);
    }
    probeEnd();
    return 0;
}
