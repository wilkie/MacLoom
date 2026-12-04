/*
 * A document window's grow box as the window in front of it goes: Apple
 * Personal Diagnostics' guide draws its window's grow icon while its
 * splash dialog is in front, disposes of the dialog, and never draws it
 * again -- its window record a locked handle's block, the pointer with
 * the handle's flags in its high byte ($8002E682).
 *
 * Each case: window A (zoomDocProc, a size box) at (40, 40, 200, 300),
 * then B in front of it at (60, 60, 120, 200); DrawGrowIcon(A) while B is
 * in front; then DisposeWindow(B).
 *
 * * `grow` args the case: A's grow box rows, global 184 to 199, bytes 35
 *   to 37, in hex, `/` between; then A's hilited byte, CurActivate's
 *   ($0A64) high byte and whether it is A's pointer (`a`, `m` the pointer
 *   masked, `-` other), and the activate event GetNextEvent gives (`none`,
 *   or `on`/`off` and `a`/`m`/`-` its window); CurActivate after it, so,
 *   and CurDeactive ($0A68), `b` B's address; then the box again after
 *   that event, A's grow icon drawn on it if one came (as a program
 *   does).
 *   - `plain`: A's storage the Memory Manager's own pointer;
 *   - `flagged`: A's storage that pointer with its high bit set;
 *   - `newwin`: A's storage nil (NewWindow's own).
 */

#include "probe.h"
#include <string.h>

static char *box(char *p)
{
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    short y, x;

    for (y = 184; y < 200; y++) {
        if (y > 184)
            *p++ = '/';
        for (x = 35; x < 38; x++)
            p = probeHex(p, base[y * 64 + x], 2);
    }
    return p;
}

static char which(long v, WindowPtr a)
{
    if (v == (long)a)
        return 'a';
    if ((v & 0x00FFFFFFL) == ((long)a & 0x00FFFFFFL))
        return 'm';
    return '-';
}

static void run(const char *name, int storage)
{
    WindowPtr a, b;
    Rect r;
    Ptr p0 = 0;
    char *p = probeResult;
    EventRecord e;
    unsigned long cur;

    SetRect(&r, 40, 40, 300, 200);
    if (storage) {
        p0 = NewPtr(sizeof(WindowRecord));
        if (storage == 2)
            p0 = (Ptr)((long)p0 | 0x80000000L);
    }
    a = NewWindow(p0, &r, (ConstStringPtr)"\pA", true, 8, (WindowPtr)-1L, true, 0);
    SetRect(&r, 60, 60, 200, 120);
    b = NewWindow(0, &r, (ConstStringPtr)"\pB", true, documentProc, (WindowPtr)-1L, true, 0);
    while (GetNextEvent(activMask | updateMask, &e)) {
        if (e.what == updateEvt) {
            BeginUpdate((WindowPtr)e.message);
            EndUpdate((WindowPtr)e.message);
        }
    }
    SetPort(a);
    DrawGrowIcon(a);
    DisposeWindow(b);
    p = box(p);
    *p++ = ' ';
    p = probeNumber(p, ((WindowPeek)a)->hilited);
    *p++ = ' ';
    cur = *(unsigned long *)0x0A64;
    p = probeHex(p, cur >> 24, 2);
    *p++ = which(cur, a);
    *p++ = ' ';
    if (GetNextEvent(activMask, &e)) {
        strcpy(p, (e.modifiers & activeFlag) ? "on" : "off");
        p += strlen(p);
        *p++ = which(e.message, a);
        if ((e.modifiers & activeFlag) && which(e.message, a) != '-') {
            SetPort(a);
            DrawGrowIcon(a);
        }
    } else {
        strcpy(p, "none");
        p += 4;
    }
    /* After it: CurActivate and CurDeactive ($0A68), high byte and whose. */
    *p++ = ' ';
    cur = *(unsigned long *)0x0A64;
    p = probeHex(p, cur >> 24, 2);
    *p++ = which(cur, a);
    *p++ = ',';
    cur = *(unsigned long *)0x0A68;
    p = probeHex(p, cur >> 24, 2);
    *p++ = (cur & 0x00FFFFFFL) == ((long)b & 0x00FFFFFFL) ? 'b' : which(cur, a);
    *p++ = ' ';
    p = box(p);
    *p = '\0';
    probe("grow", name, probeResult);
    while (GetNextEvent(activMask | updateMask, &e)) {
        if (e.what == updateEvt) {
            BeginUpdate((WindowPtr)e.message);
            EndUpdate((WindowPtr)e.message);
        }
    }
    if (p0) {
        CloseWindow(a);
        DisposePtr((Ptr)((long)p0 & 0x00FFFFFFL));
    } else {
        DisposeWindow(a);
    }
}

int main(void)
{
    probeInitToolbox();
    HideCursor();
    probeOpen("\pgrowactive.out");
    run("plain", 1);
    run("flagged", 2);
    run("newwin", 0);
    probeEnd();
    return 0;
}
