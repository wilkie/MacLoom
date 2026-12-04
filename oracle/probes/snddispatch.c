/*
 * The Sound Manager's selector trap, `SoundDispatch` ($A800), which System
 * 6.0.8 installs on the Plus (the `trapsurv` probe: tool $000 in RAM). Each
 * call is made as a program's glue makes it -- room for the result and the
 * arguments on the stack, the selector in D0, the trap -- and its answer
 * recorded, in hex.
 *
 * * `version` args the routine: its NumVersion.
 *   - `sndmanager`: `SndSoundManagerVersion`, selector $000C0008;
 *   - `mace`: `MACEVersion`, $00000010;
 *   - `spb`: `SPBVersion`, $00000014.
 * * `spbgetindexeddevice` args the index: its OSErr, then the name's length
 *   and the icon handle's being nil or not -- `SPBGetIndexedDevice`,
 *   $05140014, as Super Munchers calls it.
 * * `spbopendevice` args the name (`nil`, `empty`, `builtin` for
 *   "Built-in") and the permission (`r` 0, `w` 1): its OSErr, then the
 *   reference number given back, in hex (set to $12345678 before), then
 *   how far the stack moved, past its result, besides (0 balanced) --
 *   `SPBOpenDevice`, $05180014, as Acta 7 calls it.
 */

#include "probe.h"

static unsigned long version(unsigned long selector)
{
    unsigned long result;

    __asm__ volatile("clr.l -(%%sp)\n\t"
                     "move.l %1,%%d0\n\t"
                     ".short 0xA800\n\t"
                     "move.l (%%sp)+,%0"
                     : "=d"(result)
                     : "d"(selector)
                     : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
    return result;
}

static short getIndexedDevice(short index, unsigned char *name, void **icon)
{
    short result;

    __asm__ volatile("clr.w -(%%sp)\n\t"
                     "move.w %1,-(%%sp)\n\t"
                     "move.l %2,-(%%sp)\n\t"
                     "move.l %3,-(%%sp)\n\t"
                     "move.l #0x05140014,%%d0\n\t"
                     ".short 0xA800\n\t"
                     "move.w (%%sp)+,%0"
                     : "=d"(result)
                     : "d"(index), "a"(name), "a"(icon)
                     : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
    return result;
}

static short openDevice(const unsigned char *name, short permission, long *refnum, long *moved)
{
    short result;
    long before, after;

    __asm__ volatile("move.l %%sp,%1\n\t"
                     "clr.w -(%%sp)\n\t"
                     "move.l %3,-(%%sp)\n\t"
                     "move.w %4,-(%%sp)\n\t"
                     "move.l %5,-(%%sp)\n\t"
                     "move.l #0x05180014,%%d0\n\t"
                     ".short 0xA800\n\t"
                     "move.w (%%sp)+,%0\n\t"
                     "move.l %%sp,%2\n\t"
                     "move.l %1,%%sp"
                     : "=d"(result), "=&d"(before), "=&d"(after)
                     : "a"(name), "d"(permission), "a"(refnum)
                     : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
    *moved = after - before;
    return result;
}

static void open1(const char *label, const unsigned char *name, short permission)
{
    long refnum = 0x12345678L, moved;
    short err = openDevice(name, permission, &refnum, &moved);
    char *p;

    p = probeResult;
    p = probeNumber(p, err);
    *p++ = ',';
    p = probeHex(p, refnum, 8);
    *p++ = ',';
    probeNumber(p, moved);
    probe("spbopendevice", label, probeResult);
}

static void recordVersion(const char *name, unsigned long selector)
{
    probeHex(probeResult, version(selector), 8);
    probe("version", name, probeResult);
}

int main(void)
{
    static unsigned char name[256];
    void *icon;
    short i, err;
    char *p;

    probeInitToolbox();
    probeOpen("\psnddispatch.out");
    recordVersion("sndmanager", 0x000C0008L);
    recordVersion("mace", 0x00000010L);
    recordVersion("spb", 0x00000014L);
    for (i = 1; i <= 2; i++) {
        name[0] = 0;
        icon = 0;
        err = getIndexedDevice(i, name, &icon);
        probeNumber(probeArgs, i);
        p = probeNumber(probeResult, err);
        *p++ = ',';
        p = probeNumber(p, name[0]);
        *p++ = ',';
        *p++ = icon ? '1' : '0';
        *p = '\0';
        probe("spbgetindexeddevice", probeArgs, probeResult);
    }
    open1("nil-r", 0, 0);
    open1("empty-r", (const unsigned char *)"\p", 0);
    open1("builtin-r", (const unsigned char *)"\pBuilt-in", 0);
    open1("nil-w", 0, 1);
    probeEnd();
    return 0;
}
