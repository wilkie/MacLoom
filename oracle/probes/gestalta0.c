/*
 * Gestalt ($A1AD) with a selector it does not know: what A0 holds after,
 * for different values put in A0 before -- whether the response is left
 * as it was, or set.
 *
 * * `a0` args the A0 before (hex), the selector: D0 after, A0 after
 *   (hex).
 */

#include "probe.h"

unsigned long inA0, outA0, outD0, sel;

static void call(void)
{
    __asm__ volatile(
        "move.l inA0,%%a0\n\t"
        "move.l sel,%%d0\n\t"
        ".short 0xA1AD\n\t"
        "move.l %%a0,outA0\n\t"
        "move.l %%d0,outD0\n\t"
        : : : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
}

static void one(unsigned long a0, unsigned long s, const char *name)
{
    char *p;

    inA0 = a0;
    sel = s;
    call();
    p = probeHex(probeArgs, a0, 8);
    *p++ = ' ';
    while (*name)
        *p++ = *name++;
    *p = '\0';
    p = probeNumber(probeResult, (short)outD0);
    *p++ = ' ';
    p = probeHex(p, outA0, 8);
    *p = '\0';
    probe("a0", probeArgs, probeResult);
}

int main(void)
{
    probeInitToolbox();
#ifndef GESTALTA0_OUT
#define GESTALTA0_OUT "\pgestalta0.out"
#endif
    probeOpen(GESTALTA0_OUT);
    one(0x00000000, 'os  ', "os");
    one(0x12345678, 'os  ', "os");
    one(0x003F0000, 'os  ', "os");
    one(0x00000001, 'drag', "drag");
    one(0xFFFFFFFF, 'zzzz', "zzzz");
    one(0x12345678, 'sysv', "sysv");
    probeEnd();
    return 0;
}
