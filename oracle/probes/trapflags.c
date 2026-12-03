/*
 * The trap dispatcher and the Trap Manager's flag bits.
 *
 * * `table` args a number: which table `GetTrapAddress` with bit 10 set
 *   and bit 9 clear ($A546) reads for it -- `os` where it gives what
 *   GetOSTrapAddress does, `tool` where GetToolTrapAddress, `both` where
 *   the two agree, `neither`.
 * * `d1` args a D1 and a number: the original GetTrapAddress, called by
 *   its address with that D1 (as a patch calls it), and which table it
 *   read, so.
 * * `patch` args `a0kept` or `a0result`: StripAddress ($A055, or $A155,
 *   A0 a result) patched with a routine that records what it sees and sets
 *   D0 to $8000, A0, A1, D1, D2 and A2 to markers: D1, D2's word and
 *   whether A2 is the routine, at entry; the longs on the stack above its
 *   return up to the caller's PC (hex; `PC`; of the spare word and the
 *   SR, the SR); then after the trap D0, A0, A1, D1, D2, A2 and the
 *   condition codes (hex).
 * * `ptrsize` args a step: SetPtrSize's D0 and MemErr, then GetPtrSize.
 */

#include "probe.h"

unsigned long seen[12];
unsigned long after[7];
short useA155;

static unsigned long getTrap(unsigned short word, unsigned long n)
{
    register unsigned long d0 __asm__("d0") = n;
    register unsigned long a0 __asm__("a0");

    if (word == 0xA546)
        __asm__ volatile(".short 0xA546" : "=r"(a0), "+r"(d0) : : "d1", "d2", "a1", "cc", "memory");
    else if (word == 0xA746)
        __asm__ volatile(".short 0xA746" : "=r"(a0), "+r"(d0) : : "d1", "d2", "a1", "cc", "memory");
    else
        __asm__ volatile(".short 0xA346" : "=r"(a0), "+r"(d0) : : "d1", "d2", "a1", "cc", "memory");
    return a0;
}

static void setTrap(unsigned short word, unsigned long n, unsigned long address)
{
    register unsigned long d0 __asm__("d0") = n;
    register unsigned long a0 __asm__("a0") = address;

    if (word == 0xA247)
        __asm__ volatile(".short 0xA247" : "+r"(a0), "+r"(d0) : : "d1", "d2", "a1", "cc", "memory");
    else
        __asm__ volatile(".short 0xA647" : "+r"(a0), "+r"(d0) : : "d1", "d2", "a1", "cc", "memory");
}

static const char *which(unsigned long got, unsigned long n)
{
    unsigned long os = getTrap(0xA346, n), tool = getTrap(0xA746, n);

    if (got == os && got == tool)
        return "both";
    if (got == os)
        return "os";
    if (got == tool)
        return "tool";
    return "neither";
}

static void table(unsigned long n)
{
    char *p = probeHex(probeArgs, n, 4);

    *p = '\0';
    p = probeResult;
    {
        const char *s = which(getTrap(0xA546, n), n);
        while (*s)
            *p++ = *s++;
    }
    *p = '\0';
    probe("table", probeArgs, probeResult);
}

static unsigned long original;

static unsigned long viaD1(unsigned long d1, unsigned long n)
{
    register unsigned long d0 __asm__("d0") = n;
    register unsigned long r1 __asm__("d1") = d1;
    register unsigned long a0 __asm__("a0");
    register unsigned long a1 __asm__("a1") = original;

    __asm__ volatile("jsr (%3)" : "=r"(a0), "+r"(d0), "+r"(r1) : "a"(a1) : "d2", "cc", "memory");
    return a0;
}

static void d1(unsigned long d1v, unsigned long n)
{
    char *p = probeHex(probeArgs, d1v, 4);
    const char *s;

    *p++ = ' ';
    p = probeHex(p, n, 4);
    *p = '\0';
    s = which(viaD1(d1v, n), n);
    p = probeResult;
    while (*s)
        *p++ = *s++;
    *p = '\0';
    probe("d1", probeArgs, probeResult);
}

/* The patch: records, then returns with markers. */
extern void patchRoutine(void);
__asm__(".text\n"
        "patchRoutine:\n\t"
        "lea seen,%a0\n\t"
        "move.l %d1,(%a0)+\n\t"
        "move.l %d2,(%a0)+\n\t"
        "move.l %a2,(%a0)+\n\t"
        "move.l 4(%sp),(%a0)+\n\t"
        "move.l 8(%sp),(%a0)+\n\t"
        "move.l 12(%sp),(%a0)+\n\t"
        "move.l 16(%sp),(%a0)+\n\t"
        "move.l 20(%sp),(%a0)+\n\t"
        "move.l 24(%sp),(%a0)+\n\t"
        "move.l 28(%sp),(%a0)+\n\t"
        "move.l 32(%sp),(%a0)+\n\t"
        "move.l #0x00008000,%d0\n\t"
        "move.l #0x50505050,%a0\n\t"
        "move.l #0x51515151,%a1\n\t"
        "move.l #0x61616161,%d1\n\t"
        "move.l #0x62626262,%d2\n\t"
        "move.l #0x52525252,%a2\n\t"
        "rts\n");

static void callPatched(int a0result)
{
    __asm__ volatile("movem.l %%d2/%%a2,-(%%sp)\n\t"
                     "move.l #0x11111111,%%d1\n\t"
                     "move.l #0x22222222,%%d2\n\t"
                     "move.l #0x30303030,%%a0\n\t"
                     "move.l #0x31313131,%%a1\n\t"
                     "move.l #0x32323232,%%a2\n\t"
                     "moveq #0,%%d0\n\t"
                     "tst.w useA155\n\t"
                     "bne.s 1f\n\t"
                     ".short 0xA055\n\t"
                     "bra.s 2f\n"
                     "1:\t.short 0xA155\n"
                     "2:\tmove %%sr,-(%%sp)\n\t"
                     "move.l %%a2,-(%%sp)\n\t"
                     "lea after,%%a2\n\t"
                     "move.l %%d0,(%%a2)+\n\t"
                     "move.l %%a0,(%%a2)+\n\t"
                     "move.l %%a1,(%%a2)+\n\t"
                     "move.l %%d1,(%%a2)+\n\t"
                     "move.l %%d2,(%%a2)+\n\t"
                     "move.l (%%sp)+,(%%a2)+\n\t"
                     "clr.l (%%a2)\n\t"
                     "move.w (%%sp)+,2(%%a2)\n\t"
                     "movem.l (%%sp)+,%%d2/%%a2"
                     :
                     :
                     : "d0", "d1", "a0", "a1", "cc", "memory");
}

static void patch(const char *name, int a0result)
{
    unsigned long old = getTrap(0xA346, 0x55);
    char *p;
    int i;

    setTrap(0xA247, 0x55, (unsigned long)patchRoutine);
    useA155 = a0result;
    callPatched(a0result);
    setTrap(0xA247, 0x55, old);
    p = probeHex(probeResult, seen[0], 8);
    *p++ = ' ';
    p = probeHex(p, seen[1] & 0xFFFF, 4);
    *p++ = ' ';
    *p++ = seen[2] == (unsigned long)patchRoutine ? 'y' : 'n';
    /* The frame up to the caller's PC, which reads `PC` where it is in
       callPatched (where the probe's code is loaded varies). */
    for (i = 3; i < (a0result ? 9 : 10); i++) {
        *p++ = ' ';
        if (seen[i] >= (unsigned long)callPatched && seen[i] < (unsigned long)patch)
            *p++ = 'P', *p++ = 'C';
        else if (i == (a0result ? 7 : 8))
            /* The spare word the dispatcher makes (SUBQ #2) is whatever
               was there: the SR alone. */
            p = probeHex(p, seen[i] & 0xFFFF, 4);
        else
            p = probeHex(p, seen[i], 8);
    }
    *p++ = ' ';
    *p++ = '|';
    for (i = 0; i < 7; i++) {
        *p++ = ' ';
        p = probeHex(p, i == 6 ? after[i] & 0x1F : after[i], i == 6 ? 2 : 8);
    }
    *p = '\0';
    probe("patch", name, probeResult);
}

static void ptrsize(const char *step, Ptr ptr, long size)
{
    long d0;
    char *p;

    {
        register Ptr a0 __asm__("a0") = ptr;
        register long r0 __asm__("d0") = size;
        __asm__ volatile(".short 0xA020" : "+r"(r0) : "r"(a0) : "d1", "d2", "a1", "cc", "memory");
        d0 = r0;
    }
    p = probeNumber(probeResult, d0);
    *p++ = ' ';
    p = probeNumber(p, MemError());
    *p++ = ' ';
    p = probeNumber(p, GetPtrSize(ptr));
    *p = '\0';
    probe("ptrsize", step, probeResult);
}

int main(void)
{
    static const unsigned short numbers[] = {
        0xA823, 0xA822, 0xA846, 0xA0EC, 0xA04F, 0xA050, 0xA054, 0xA055,
        0xA057, 0xA058, 0xA9A0, 0x0023, 0x01A0, 0xA0FF, 0xA100
    };
    unsigned int i;
    Ptr a, b;

    probeInitToolbox();
    probeOpen("\ptrapflags.out");
    for (i = 0; i < sizeof numbers / sizeof numbers[0]; i++)
        table(numbers[i]);

    original = getTrap(0xA346, 0x46);
    d1(0xA746, 0x0023);
    d1(0xA346, 0x0023);
    d1(0xA146, 0x0023);
    d1(0xA546, 0x0023);
    d1(0x0000, 0x00EC);
    d1(0xA346, 0xA9A0);

    patch("a0kept", 0);
    patch("a0result", 1);

    a = NewPtr(100);
    b = NewPtr(100);
    ptrsize("shrink", a, 40);
    ptrsize("regrow", a, 100);
    ptrsize("grow", a, 200);
    ptrsize("growlast", b, 400);
    ptrsize("huge", b, 0x7FFFFF);
    ptrsize("zero", b, 0);
    DisposePtr(b);
    DisposePtr(a);
    probeEnd();
    return 0;
}
