/*
 * The cursor across ExitToShell: the first launch (no marker file yet)
 * makes the marker, shows the cursor, hides it HIDES times -- here
 * twice, CrsrState -2 -- and quits; the oracle's shell is the probe again, its startup
 * application. The second launch finds the marker, deletes it, and
 * records.
 *
 * * `cursor` args the moment (`relaunch`, then after `InitGraf`,
 *   `InitWindows`, `InitCursor`): CrsrState ($8D0) and CrsrVis ($8CC).
 */

#include "probe.h"

#ifndef HIDES
#define HIDES 2
#define RELAUNCH_OUT "\pcrsrrelaunch.out"
#endif

static short level[4];
static unsigned char vis[4];
static short n;

static void take(void)
{
    level[n] = *(volatile short *)0x8D0;
    vis[n] = *(volatile unsigned char *)0x8CC;
    n++;
}

int main(void)
{
    static const char *const names[4] = { "relaunch", "InitGraf", "InitWindows", "InitCursor" };
    FInfo info;
    short i;
    char *p;

    if (GetFInfo((ConstStr255Param)"\pcrsr.mark", 0, &info) != noErr) {
        (void)Create((ConstStr255Param)"\pcrsr.mark", 0, 'PRBE', 'MARK');
        probeInitToolbox();
        for (i = 0; i < HIDES; i++)
            HideCursor();
        ExitToShell();
    }
    (void)FSDelete((ConstStr255Param)"\pcrsr.mark", 0);
    take();
    InitGraf(&qd.thePort);
    take();
    InitFonts();
    InitWindows();
    take();
    InitMenus();
    TEInit();
    InitDialogs(0);
    InitCursor();
    take();
    probeOpen(RELAUNCH_OUT);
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
