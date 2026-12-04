/*
 * Where the Window Manager's port leaves its pen, as Application Monitor
 * finds it: its Color QuickDraw NewPalette ($AA91) is LineTo on a Plus
 * (the trap number masked to nine bits), drawn from the pen in that port.
 *
 * * `pen` args the step: the WMgrPort's pnLoc (v,h), pnSize (v,h),
 *   pnMode, pnVis, whether thePort is it (`w`, else `-`); then its
 *   clipRgn and visRgn: each's size, then bbox (top,left,bottom,right).
 *   Steps, done in order: `windows` after InitGraf, InitFonts and
 *   InitWindows; `menus` after InitMenus; `dialogs` after TEInit,
 *   InitDialogs and InitCursor; `drawbar` after DrawMenuBar of a bar with
 *   one menu; `window` after a document window is shown, then disposed;
 *   `hilite` after HiliteMenu of the menu, then HiliteMenu(0).
 */

#include "probe.h"
#include <string.h>

static char early[2][120];

static void pen(const char *step);

static void keep(int i)
{
    GrafPtr wm, cur;
    char *p = early[i];

    GetWMgrPort(&wm);
    GetPort(&cur);
    p = probeNumber(p, wm->pnLoc.v);
    *p++ = ',';
    p = probeNumber(p, wm->pnLoc.h);
    *p++ = ' ';
    p = probeNumber(p, wm->pnSize.v);
    *p++ = ',';
    p = probeNumber(p, wm->pnSize.h);
    *p++ = ' ';
    p = probeNumber(p, wm->pnMode);
    *p++ = ' ';
    p = probeNumber(p, wm->pnVis);
    *p++ = ' ';
    *p++ = cur == wm ? 'w' : '-';
    {
        RgnHandle rs[2];
        short k;

        rs[0] = wm->clipRgn;
        rs[1] = wm->visRgn;
        for (k = 0; k < 2; k++) {
            *p++ = ' ';
            p = probeNumber(p, (*rs[k])->rgnSize);
            *p++ = ':';
            p = probeNumber(p, (*rs[k])->rgnBBox.top);
            *p++ = ',';
            p = probeNumber(p, (*rs[k])->rgnBBox.left);
            *p++ = ',';
            p = probeNumber(p, (*rs[k])->rgnBBox.bottom);
            *p++ = ',';
            p = probeNumber(p, (*rs[k])->rgnBBox.right);
        }
    }
    *p = '\0';
}

static void pen(const char *step)
{
    GrafPtr wm, cur;
    char *p = probeResult;

    GetWMgrPort(&wm);
    GetPort(&cur);
    p = probeNumber(p, wm->pnLoc.v);
    *p++ = ',';
    p = probeNumber(p, wm->pnLoc.h);
    *p++ = ' ';
    p = probeNumber(p, wm->pnSize.v);
    *p++ = ',';
    p = probeNumber(p, wm->pnSize.h);
    *p++ = ' ';
    p = probeNumber(p, wm->pnMode);
    *p++ = ' ';
    p = probeNumber(p, wm->pnVis);
    *p++ = ' ';
    *p++ = cur == wm ? 'w' : '-';
    {
        RgnHandle rs[2];
        short k;

        rs[0] = wm->clipRgn;
        rs[1] = wm->visRgn;
        for (k = 0; k < 2; k++) {
            *p++ = ' ';
            p = probeNumber(p, (*rs[k])->rgnSize);
            *p++ = ':';
            p = probeNumber(p, (*rs[k])->rgnBBox.top);
            *p++ = ',';
            p = probeNumber(p, (*rs[k])->rgnBBox.left);
            *p++ = ',';
            p = probeNumber(p, (*rs[k])->rgnBBox.bottom);
            *p++ = ',';
            p = probeNumber(p, (*rs[k])->rgnBBox.right);
        }
    }
    *p = '\0';
    probe("pen", step, probeResult);
}

int main(void)
{
    MenuHandle m;
    WindowPtr w;
    Rect r;

    InitGraf(&qd.thePort);
    InitFonts();
    InitWindows();
    keep(0);
    InitMenus();
    keep(1);
    TEInit();
    InitDialogs(0);
    InitCursor();
    HideCursor();
    probeOpen("\pwmgrpen.out");
    probe("pen", "windows", early[0]);
    probe("pen", "menus", early[1]);
    pen("dialogs");
    m = NewMenu(1, (ConstStr255Param)"\pFile");
    AppendMenu(m, (ConstStr255Param)"\pQuit");
    InsertMenu(m, 0);
    DrawMenuBar();
    pen("drawbar");
    SetRect(&r, 40, 60, 300, 200);
    w = NewWindow(0, &r, (ConstStr255Param)"\pW", true, documentProc, (WindowPtr)-1L, true, 0);
    DisposeWindow(w);
    pen("window");
    HiliteMenu(1);
    HiliteMenu(0);
    pen("hilite");
    probeEnd();
    return 0;
}
