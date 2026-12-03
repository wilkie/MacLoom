/*
 * A program launched again by itself with the alternate screen and sound
 * buffers (`_Launch`, its configuration word -1), as Vanlandingham's glue
 * does: `CurPageOption` ($936) not negative, it launches its own name;
 * launched so, it is negative, and the program goes on. Then, before
 * anything else, the memory's globals as the launch left them.
 *
 * `global` args the global's name, its value (hex): `CurPageOption`
 * $936 (word), `BufPtr` $10C, `MemTop` $108, `ScrnBase` $824, `SoundBase`
 * $266, `CurrentA5` $904, `CurStackBase` $908, `ApplLimit` $130,
 * `HeapEnd` $114, `ApplZone` $2AA, and `vBufA` the VIA's register A
 * ($EFFFFE, byte) -- its page bits, $40 and $08; `screenBits` the base of
 * QuickDraw's
 * screen after InitGraf.
 *
 * `hook` args TextEdit's hook, `TEDoText` $A70 or `TERecal` $A74: as the
 * second run begins, the first having called TEInit before its launch,
 * `-1` or `set` (an address in the System heap, which MacLoom's layout
 * does not share); and after the second's TEInit, whether it is an even
 * address (`even`) or not.
 */

#include "probe.h"

static void launchSelf(void)
{
    static struct {
        unsigned char *name;
        short config;
    } block;
    Str255 name;
    short refNum;
    Handle h;

    GetAppParms(name, &refNum, &h);
    block.name = name;
    block.config = -1;
    {
        register void *a0 __asm__("a0") = &block;

        __asm__ volatile(".short 0xA9F2" : "+r"(a0) : : "d0", "d1", "d2", "a1", "cc", "memory");
    }
}

static void global(const char *name, unsigned long v, int digits)
{
    probeHex(probeResult, v, digits);
    probe("global", name, probeResult);
}

int main(void)
{
    unsigned char via;
    long sp, doText, recal;

    if (*(volatile short *)0x936 >= 0) {
        TEInit();
        launchSelf();
    }
    doText = *(volatile long *)0xA70;
    recal = *(volatile long *)0xA74;
    via = *(volatile unsigned char *)0xEFFFFEL;
    __asm__ volatile("move.l %%sp,%0" : "=d"(sp));
    probeInitToolbox();
    probeOpen("\paltscreen.out");
    global("CurPageOption", *(unsigned short *)0x936, 4);
    global("BufPtr", *(unsigned long *)0x10C, 8);
    global("MemTop", *(unsigned long *)0x108, 8);
    global("ScrnBase", *(unsigned long *)0x824, 8);
    global("SoundBase", *(unsigned long *)0x266, 8);
    global("CurrentA5", *(unsigned long *)0x904, 8);
    global("CurStackBase", *(unsigned long *)0x908, 8);
    global("ApplLimit", *(unsigned long *)0x130, 8);
    global("HeapEnd", *(unsigned long *)0x114, 8);
    global("ApplZone", *(unsigned long *)0x2AA, 8);
    global("vBufA", via & 0x48, 2);
    global("sp", sp, 8);
    global("screenBits", (unsigned long)qd.screenBits.baseAddr, 8);
    probe("hook", "TEDoText", doText == -1 ? "-1" : "set");
    probe("hook", "TERecal", recal == -1 ? "-1" : "set");
    probe("hook", "TEDoText", *(long *)0xA70 & 1 ? "odd" : "even");
    probe("hook", "TERecal", *(long *)0xA74 & 1 ? "odd" : "even");
    probeEnd();
    return 0;
}
