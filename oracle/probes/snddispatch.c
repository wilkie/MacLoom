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
    probeEnd();
    return 0;
}
