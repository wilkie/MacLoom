/*
 * SaveOld ($A90E) and DrawNew ($A90F), as Avid Cataloger's HyperCard
 * calls them: a window moved by hand between the two.
 *
 * Each case: window A (documentProc) at (40, 40, 300, 460), window B in
 * front of it at (80, 100, 160, 260); the updates got and ended; SaveOld(B);
 * B's structure and content regions offset by (dh, dv) and its portBits
 * bounds by the opposite (B moved, as MoveWindow does it inside); then
 * DrawNew(B, update).
 *
 * * `draw` args the case: A's and B's update regions' boxes (top left
 *   bottom right), then OldStructure and OldContent ($09E6, $09EA) after
 *   (`set`/`nil`), then the screen's checksum (each long added, rotated
 *   left by one first), in hex.
 *   - `update`: B moved (40, 30), update true; `noupdate`: false;
 *   - `still`: B not moved, update true;
 *   - `hidden`: B hidden first (HideWindow), moved, update true.
 */

#include "probe.h"
#include <string.h>

static char *box(char *p, RgnHandle r)
{
    Rect b = (*r)->rgnBBox;

    p = probeNumber(p, b.top);
    *p++ = ',';
    p = probeNumber(p, b.left);
    *p++ = ',';
    p = probeNumber(p, b.bottom);
    *p++ = ',';
    p = probeNumber(p, b.right);
    return p;
}

static unsigned long checksum(void)
{
    unsigned long *s = (unsigned long *)qd.screenBits.baseAddr;
    unsigned long sum = 0;
    long i;

    for (i = 0; i < 21888 / 4; i++)
        sum = ((sum << 1) | (sum >> 31)) + s[i];
    return sum;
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

static void run(const char *name, short dh, short dv, int update, int hide)
{
    WindowPtr a, b;
    WindowPeek pb;
    Rect r;
    char *p = probeResult;

    SetRect(&r, 40, 40, 460, 300);
    a = NewWindow(0, &r, (ConstStringPtr)"\pA", true, documentProc, (WindowPtr)-1L, false, 0);
    SetRect(&r, 100, 80, 260, 160);
    b = NewWindow(0, &r, (ConstStringPtr)"\pB", true, documentProc, (WindowPtr)-1L, false, 0);
    drain();
    pb = (WindowPeek)b;
    if (hide)
        HideWindow(b);
    SaveOld(pb);
    OffsetRgn(pb->strucRgn, dh, dv);
    OffsetRgn(pb->contRgn, dh, dv);
    OffsetRect(&b->portBits.bounds, -dh, -dv);
    DrawNew(pb, update);
    p = box(p, ((WindowPeek)a)->updateRgn);
    *p++ = ' ';
    p = box(p, pb->updateRgn);
    *p++ = ' ';
    strcpy(p, *(long *)0x09E6 ? "set " : "nil ");
    p += 4;
    strcpy(p, *(long *)0x09EA ? "set " : "nil ");
    p += 4;
    p = probeHex(p, checksum(), 8);
    *p = '\0';
    probe("draw", name, probeResult);
    DisposeWindow(b);
    DisposeWindow(a);
    drain();
}

int main(void)
{
    probeInitToolbox();
    HideCursor();
    probeOpen("\psaveold.out");
    run("update", 40, 30, 1, 0);
    run("noupdate", 40, 30, 0, 0);
    run("still", 0, 0, 1, 0);
    run("hidden", 40, 30, 1, 1);
    probeEnd();
    return 0;
}
