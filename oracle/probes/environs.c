/*
 * SysEnvirons: what a program is told of the machine and System it runs
 * on. Its record's 16 bytes in hex and its result, for versions 1 and 2.
 */

#include "probe.h"

static short environs(short version, unsigned char *rec)
{
    register long d0 asm("d0") = version;
    register unsigned char *a0 asm("a0") = rec;

    asm volatile(".short 0xA090" : "+r"(d0), "+r"(a0) : : "d1", "d2", "a1", "cc", "memory");
    return (short)d0;
}

int main(void)
{
    static unsigned char rec[16];
    short version, err, i;
    char *p;

    probeInitToolbox();
    probeOpen("\penvirons.out");

    for (version = 1; version <= 2; version++) {
        for (i = 0; i < 16; i++)
            rec[i] = 0xEE;
        err = environs(version, rec);
        p = probeNumber(probeResult, err);
        *p++ = ' ';
        for (i = 0; i < 16; i++)
            p = probeHex(p, rec[i], 2);
        *p = '\0';
        probeNumber(probeArgs, version);
        probe("sysenvirons", probeArgs, probeResult);
    }

    probeEnd();
    return 0;
}
