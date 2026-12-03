/*
 * The cursor as a program finds it at launch, the startup application
 * after the boot, and after each of the managers' Init calls: CrsrState
 * ($8D0, the hide level, 0 shown) and CrsrVis ($8CC, drawn or not).
 *
 * * `cursor` args the moment (`launch`, `InitGraf`, `InitFonts`,
 *   `InitWindows`, `InitMenus`, `TEInit`, `InitDialogs`, `InitCursor`,
 *   `hide2show1`, `show`): the level and CrsrVis.
 */

#include "probe.h"

#ifndef CRSR_OUT
#define CRSR_OUT "\pcrsrlaunch.out"
#endif

static short level[10];
static unsigned char vis[10];
static short n;

static void take(void)
{
    level[n] = *(volatile short *)0x8D0;
    vis[n] = *(volatile unsigned char *)0x8CC;
    n++;
}

int main(void)
{
    static const char *const names[10] = { "launch", "InitGraf", "InitFonts", "InitWindows",
        "InitMenus", "TEInit", "InitDialogs", "InitCursor", "hide2show1", "show" };
    short i;
    char *p;

    take();
    InitGraf(&qd.thePort);
    take();
    InitFonts();
    take();
    InitWindows();
    take();
    InitMenus();
    take();
    TEInit();
    take();
    InitDialogs(0);
    take();
    InitCursor();
    take();
    HideCursor();
    HideCursor();
    ShowCursor();
    take();
    ShowCursor();
    take();
    probeOpen(CRSR_OUT);
    for (i = 0; i < n; i++) {
        p = probeNumber(probeResult, level[i]);
        *p++ = ' ';
        p = probeNumber(p, vis[i]);
        *p = '\0';
        probe("cursor", names[i], probeResult);
    }
    probeEnd();
    return 0;
}
