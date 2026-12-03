/*
 * SoundDispatch ($A800) with the system beep's selectors, as glue makes
 * them and as a program's glue got them wrong: room for an OSErr result
 * ($5555) and one word argument pushed, the selector in D0, the trap.
 *
 * * `call` args the selector (hex): D0 after (but for the Sound Manager's
 *   own, selector $xxxx0008), how far the stack moved
 *   (bytes popped; negative, pushed), and the three words then on top of
 *   it (hex).
 *   - 011C0008: `SndSetSysBeepState(0)`; 001C0008, the same without its
 *     argument count, as AutoMask's Krack Notes calls it;
 *   - 02180008: `SndGetSysBeepState(&state)`, its argument the address of
 *     a word, recorded after;
 *   - 011C0008 of 2 and of -1, states not 0 or 1;
 *   - 00000000, the dispatcher's own version of the manager in its word
 *     argument, nought for itself -- as Apple's Patch Bay calls it, with
 *     4, for the MIDI Manager's;
 *     00000004 and 00010004, the MIDI Manager's version and another of
 *     its routines; 00000018, another manager's -- none installed.
 *
 * A selector of the Sound Manager's past its table ($00200008 is
 * SndPlayDoubleBuffer, which wants a channel) takes the Mac down: the
 * dispatcher's table has no bounds.
 */

#include "probe.h"

static short state;
static unsigned long gSel, gD0;
static long gMoved;
static unsigned short gArg, gW[3];
static short *gPtr;
static unsigned short *gWp = gW;

static void call(unsigned long selector, unsigned short arg1, int pointer)
{
    char *p;


    state = 0x7777;
    gSel = selector;
    gArg = arg1;
    gPtr = pointer ? &state : 0;
    __asm__ volatile("move.l %%sp,%%d3\n\t"
                     "move.l #0x11112222,-(%%sp)\n\t"
                     "move.l #0x33334444,-(%%sp)\n\t"
                     "move.w #0x5555,-(%%sp)\n\t"
                     "move.l %1,%%d0\n\t"
                     "beq.s 1f\n\t"
                     "move.l %%d0,-(%%sp)\n\t"
                     "bra.s 2f\n"
                     "1:\tmove.w %2,-(%%sp)\n"
                     "2:\tmove.l %%sp,%%d4\n\t"
                     "move.l %3,%%d0\n\t"
                     ".short 0xA800\n\t"
                     "move.l %%d0,%4\n\t"
                     "move.l %%sp,%%d0\n\t"
                     "sub.l %%d4,%%d0\n\t"
                     "move.l %%d0,%5\n\t"
                     "move.l %0,%%a0\n\t"
                     "move.w (%%sp),(%%a0)\n\t"
                     "move.w 2(%%sp),2(%%a0)\n\t"
                     "move.w 4(%%sp),4(%%a0)\n\t"
                     "move.l %%d3,%%sp"
                     :
                     : "m"(gWp), "m"(gPtr), "m"(gArg), "m"(gSel), "m"(gD0), "m"(gMoved)
                     : "d0", "d1", "d2", "d3", "d4", "a0", "a1", "cc", "memory");
    p = probeHex(probeArgs, selector, 8);
    *p = '\0';
    /* D0 after the Sound Manager's own routines is an address of its
       globals' handle, not recorded; after the dispatcher's, the selector
       swapped, or nought. */
    p = probeResult;
    if ((selector & 0xFFFF) != 8) {
        p = probeHex(p, gD0, 8);
        *p++ = ' ';
    }
    p = probeNumber(p, gMoved);
    *p++ = ' ';
    p = probeHex(p, gW[0], 4);
    *p++ = ' ';
    p = probeHex(p, gW[1], 4);
    *p++ = ' ';
    p = probeHex(p, gW[2], 4);
    if (pointer) {
        *p++ = ' ';
        p = probeHex(p, (unsigned short)state, 4);
    }
    *p = '\0';
    probe("call", probeArgs, probeResult);
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\psndbeep.out");
    call(0x02180008, 0, 1);
    call(0x011C0008, 0, 0);
    call(0x02180008, 0, 1);
    call(0x001C0008, 0, 0);
    call(0x02180008, 0, 1);
    call(0x011C0008, 1, 0);
    call(0x02180008, 0, 1);
    call(0x011C0008, 0, 0);
    call(0x011C0008, 2, 0);
    call(0x011C0008, 0xFFFF, 0);
    call(0x00000000, 0, 0);
    call(0x00000000, 4, 0);
    call(0x00000000, 40, 0);
    call(0x00000004, 0, 0);
    call(0x00010004, 0, 0);
    call(0x00000018, 0, 0);
    probeEnd();
    return 0;
}
