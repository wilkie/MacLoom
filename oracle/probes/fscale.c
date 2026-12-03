/*
 * SetFScaleDisable ($A834): the low memory it sets -- FScaleDisable
 * ($A63) and the word after it, and LastSpExtra ($B4C), which a change of
 * font scaling would reset -- in hex.
 *
 * * `before`: the three before any call.
 * * `set` args the Boolean (0 or 1): the three after.
 * * `fract` args the Boolean: SetFractEnable ($A814) -- FractEnable
 *   ($BF4), the byte after it, and LastSpExtra.
 */

#include "probe.h"

static void show(const char *fn, const char *args)
{
    char *p = probeHex(probeResult, *(unsigned char *)0xA63, 2);

    *p++ = ' ';
    p = probeHex(p, *(unsigned char *)0xA64, 2);
    *p++ = ' ';
    p = probeHex(p, *(unsigned long *)0xB4C, 8);
    *p = '\0';
    probe(fn, args, probeResult);
}

static void fract(const char *args)
{
    char *p = probeHex(probeResult, *(unsigned char *)0xBF4, 2);

    *p++ = ' ';
    p = probeHex(p, *(unsigned char *)0xBF5, 2);
    *p++ = ' ';
    p = probeHex(p, *(unsigned long *)0xB4C, 8);
    *p = '\0';
    probe("fract", args, probeResult);
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\pfscale.out");
    show("before", "");
    SetFScaleDisable(true);
    show("set", "1");
    *(unsigned long *)0xB4C = 0x12345678;
    SetFScaleDisable(true);
    show("set", "1 again");
    SetFScaleDisable(false);
    show("set", "0");
    *(unsigned long *)0xB4C = 0x12345678;
    SetFractEnable(true);
    fract("1");
    *(unsigned long *)0xB4C = 0x12345678;
    SetFractEnable(true);
    fract("1 again");
    SetFractEnable(false);
    fract("0");
    probeEnd();
    return 0;
}
