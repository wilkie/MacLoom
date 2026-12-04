/*
 * SelectWindow with an invisible window in front of the list, as
 * Animation Toolkit's Make-A-Scene window stays: which window it takes
 * as the active one to unhighlight.
 *
 * Windows, front to back: H (invisible), U, F (both shown). Each case
 * makes them afresh (NewWindow invisible, documentProc, F then U then H,
 * so H is in front; ShowWindow U, then F), the activate events taken,
 * CurActivate and CurDeactive cleared (a window at the address of one
 * gone would read as it), then its calls.
 *
 * * `sel` args the case: each window's `hilited` (H U F, 1/0), the list's
 *   order (letters front to back), then CurActivate and CurDeactive as
 *   window letters (`-` nil, `?` another), each before the events
 *   are taken.
 *   - `f`: SelectWindow(F); `u`: SelectWindow(U), the first shown;
 *   - `h`: SelectWindow(H), the invisible one.
 *   - `shown`: no call -- the state after the two ShowWindows.
 */

#include "probe.h"

static WindowPtr h, u, f;

static char letter(long w)
{
    w &= 0x00FFFFFF;
    if (w == 0)
        return '-';
    if (w == ((long)h & 0x00FFFFFF))
        return 'H';
    if (w == ((long)u & 0x00FFFFFF))
        return 'U';
    if (w == ((long)f & 0x00FFFFFF))
        return 'F';
    return '?';
}

static void drain(void)
{
    EventRecord e;

    while (GetNextEvent(updateMask | activMask, &e))
        if (e.what == updateEvt) {
            BeginUpdate((WindowPtr)e.message);
            EndUpdate((WindowPtr)e.message);
        }
}

static void run(const char *name, int which)
{
    Rect r;
    char *p = probeResult;
    WindowPeek w;

    SetRect(&r, 40, 60, 300, 200);
    f = NewWindow(0, &r, (ConstStringPtr)"\pF", false, documentProc, (WindowPtr)-1L, false, 0);
    SetRect(&r, 80, 100, 340, 240);
    u = NewWindow(0, &r, (ConstStringPtr)"\pU", false, documentProc, (WindowPtr)-1L, false, 0);
    SetRect(&r, 120, 140, 380, 280);
    h = NewWindow(0, &r, (ConstStringPtr)"\pH", false, documentProc, (WindowPtr)-1L, false, 0);
    ShowWindow(u);
    ShowWindow(f);
    drain();
    if (which) {
        *(long *)0x0A64 = 0;
        *(long *)0x0A68 = 0;
    }
    if (which == 1)
        SelectWindow(f);
    else if (which == 2)
        SelectWindow(u);
    else if (which == 3)
        SelectWindow(h);
    *p++ = ((WindowPeek)h)->hilited ? '1' : '0';
    *p++ = ((WindowPeek)u)->hilited ? '1' : '0';
    *p++ = ((WindowPeek)f)->hilited ? '1' : '0';
    *p++ = ' ';
    for (w = *(WindowPeek *)0x09D6; w; w = w->nextWindow)
        *p++ = letter((long)w);
    *p++ = ' ';
    *p++ = letter(*(long *)0x0A64);
    *p++ = letter(*(long *)0x0A68);
    *p = '\0';
    probe("sel", name, probeResult);
    drain();
    DisposeWindow(h);
    DisposeWindow(u);
    DisposeWindow(f);
    drain();
}

int main(void)
{
    probeInitToolbox();
    HideCursor();
    probeOpen("\pselecthidden.out");
    run("shown", 0);
    run("f", 1);
    run("u", 2);
    run("h", 3);
    probeEnd();
    return 0;
}
