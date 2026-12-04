/*
 * NewHandle and NewPtr asked for more than there could be, as Animation
 * Toolkit asks NewHandle for -11424 bytes: the answer and MemErr.
 *
 * * `handle` and `ptr` args the size, in hex: `nil` or `set` (the handle
 *   or pointer), then MemErr.
 *   (FreeMem after a refusal is left out: the Mac's zone grows and is
 *   compacted as it tries, by amounts MacLoom's heap does not keep.)
 */

#include "probe.h"

static void ask(int handle, unsigned long size)
{
    void *got;
    char *p;
    register long d0 asm("d0") = size;
    register void *a0 asm("a0");
    OSErr err;

    if (handle)
        __asm__ volatile(".short 0xA122" : "+r"(d0), "=r"(a0) : : "d1", "d2", "a1", "cc", "memory");
    else
        __asm__ volatile(".short 0xA11E" : "+r"(d0), "=r"(a0) : : "d1", "d2", "a1", "cc", "memory");
    got = a0;
    err = MemError();
    probeHex(probeArgs, size, 8);
    p = probeResult;
    if (got) {
        *p++ = 's'; *p++ = 'e'; *p++ = 't';
    } else {
        *p++ = 'n'; *p++ = 'i'; *p++ = 'l';
    }
    *p++ = ' ';
    p = probeNumber(p, err);
    *p = '\0';
    probe(handle ? "handle" : "ptr", probeArgs, probeResult);
    if (got) {
        if (handle)
            DisposeHandle((Handle)got);
        else
            DisposePtr((Ptr)got);
    }
}

int main(void)
{
    static const unsigned long sizes[] = {
        0xFFFFD360UL, 0xFFFFFFFFUL, 0x80000000UL, 0x01000010UL,
        0x00800000UL, 0x007FFFF0UL, 0x00400000UL, 0x00000010UL,
    };
    unsigned i;

    probeInitToolbox();
    probeOpen("\phugealloc.out");
    for (i = 0; i < sizeof sizes / sizeof sizes[0]; i++) {
        ask(1, sizes[i]);
        ask(0, sizes[i]);
    }
    probeEnd();
    return 0;
}
