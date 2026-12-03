/*
 * An alert's stages when none draws a box: what Alert answers, how
 * `ACount` ($A9A) moves, and how long each call takes, its beeps sounded
 * through `DABeeper` ($A9C).
 *
 * The ALRT's stages (alertstage.r), first to fourth: no box and sounds 2,
 * 0, 1, 0 (Rez lists them fourth to first).
 *
 * * `beeper`: DABeeper after InitDialogs, `rom` where it is in ROM ($40
 *   0000 to $50 0000), else hex.
 * * `alert` args the call (1 to 5): Alert's answer, ACount after and the
 *   ticks it took.
 * * `proc` args the call: with ErrorSound(a procedure of the probe's), the
 *   sound it was called with (-1, not called), Alert's answer, ACount.
 */

#include "probe.h"

static short heard = -1;

/* What ResetAlrtStage does (glue, not a trap): no alert last shown. */
static void resetStage(void)
{
    *(short *)0xA98 = -1;
    *(short *)0xA9A = 0;
}

static pascal void sound(short n)
{
    heard = n;
}

static void alert(const char *fn, short k, int withProc)
{
    long before = TickCount();
    short hit = Alert(130, 0);
    long took = TickCount() - before;
    char *p = probeNumber(probeArgs, k);

    *p = '\0';
    p = probeResult;
    if (withProc) {
        p = probeNumber(p, heard);
        *p++ = ' ';
    }
    p = probeNumber(p, hit);
    *p++ = ' ';
    p = probeNumber(p, *(short *)0xA9A);
    if (!withProc) {
        *p++ = ' ';
        p = probeNumber(p, took);
    }
    *p = '\0';
    probe(fn, probeArgs, probeResult);
}

int main(void)
{
    unsigned long beeper;
    char *p;
    short k;

    probeInitToolbox();
    probeOpen("\palertstage.out");
    beeper = *(unsigned long *)0xA9C;
    if (beeper >= 0x400000 && beeper < 0x500000) {
        probe("beeper", "", "rom");
    } else {
        p = probeHex(probeResult, beeper, 8);
        *p = '\0';
        probe("beeper", "", probeResult);
    }
    /* Read in first: the floppy's time is not the alert's. */
    (void)GetResource('ALRT', 130);
    /* And a beep first: the first after a while takes a tick more. */
    SysBeep(0);
    resetStage();
    for (k = 1; k <= 5; k++)
        alert("alert", k, 0);
    resetStage();
    ErrorSound(sound);
    for (k = 1; k <= 4; k++) {
        heard = -1;
        alert("proc", k, 1);
    }
    ErrorSound((SoundProcPtr)beeper);
    probeEnd();
    return 0;
}
