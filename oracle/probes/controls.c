/*
 * The Control Manager: buttons, check boxes, radio buttons and scroll bars,
 * as the System's definition procedures -- CDEF 0 and 1 -- draw them and
 * find their parts.
 *
 * * `screen`: the whole screen, as the `windows` probe records it -- four
 *   records, args `<step>:<first row>`. Steps: `drawn` after every control
 *   is made, visible; `hilite` after parts are highlighted; `inactive` after
 *   every control is made inactive (255); `values` after values are set,
 *   some out of range; `moved` after moving, sizing, hiding and retitling.
 * * `ctl`: a control's record -- contrlRect, contrlVis, contrlHilite,
 *   contrlValue, contrlMin, contrlMax -- args `<step>:<index>`.
 * * `test`: TestControl of a control at a point (local), args
 *   `<index>:<v>,<h>`; `find`: FindControl's part and the index of the
 *   control it found (-1 for none), args `<v>,<h>`.
 */

#include "probe.h"

#define ROWS 342
#define ROW 64
#define COUNT 12

static ControlHandle ctls[COUNT];

static void screen(const char *step)
{
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    short part, y, x;
    char *p;

    for (part = 0; part < 4; part++) {
        short first = part * 86, last = first + 86;

        if (last > ROWS)
            last = ROWS;
        p = probeResult;
        for (y = first; y < last; y++) {
            if (y > first)
                *p++ = '/';
            for (x = 0; x < ROW; x++)
                p = probeHex(p, base[y * ROW + x], 2);
        }
        *p = '\0';
        p = probeArgs;
        while (*step)
            *p++ = *step++;
        step -= (p - probeArgs);
        *p++ = ':';
        probeNumber(p, first);
        probe("screen", probeArgs, probeResult);
    }
}

static char *num(char *p, short n, char sep)
{
    p = probeNumber(p, n);
    *p++ = sep;
    return p;
}

static void records(const char *step)
{
    short i;
    char *p;
    ControlPtr c;

    for (i = 0; i < COUNT; i++) {
        c = *ctls[i];
        p = probeResult;
        p = num(p, c->contrlRect.top, ':');
        p = num(p, c->contrlRect.left, ':');
        p = num(p, c->contrlRect.bottom, ':');
        p = num(p, c->contrlRect.right, ' ');
        p = num(p, c->contrlVis, ',');
        p = num(p, c->contrlHilite, ',');
        p = num(p, c->contrlValue, ',');
        p = num(p, c->contrlMin, ',');
        p = probeNumber(p, c->contrlMax);
        *p = '\0';
        p = probeArgs;
        while (*step)
            *p++ = *step++;
        step -= (p - probeArgs);
        *p++ = ':';
        probeNumber(p, i);
        probe("ctl", probeArgs, probeResult);
    }
}

static ControlHandle make(WindowPtr w, short top, short left, short bottom, short right,
                          const char *title, short value, short min, short max, short proc)
{
    Rect r;

    SetRect(&r, left, top, right, bottom);
    return NewControl(w, &r, (ConstStringPtr)title, true, value, min, max, proc, 0);
}

static void test(short i, short v, short h)
{
    Point pt;
    char *p;

    pt.v = v;
    pt.h = h;
    p = num(probeArgs, i, ':');
    p = num(p, v, ',');
    probeNumber(p, h);
    probeNumber(probeResult, TestControl(ctls[i], pt));
    probe("test", probeArgs, probeResult);
}

static void find(WindowPtr w, short v, short h)
{
    ControlHandle which;
    Point pt;
    short part, i, index = -1;
    char *p;

    pt.v = v;
    pt.h = h;
    part = FindControl(pt, w, &which);
    for (i = 0; i < COUNT; i++)
        if (which == ctls[i])
            index = i;
    p = num(probeArgs, v, ',');
    probeNumber(p, h);
    p = num(probeResult, part, ',');
    probeNumber(p, index);
    probe("find", probeArgs, probeResult);
}

int main(void)
{
    WindowPtr w;
    Rect bounds;
    short i;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pcontrols.out");

    SetRect(&bounds, 20, 40, 480, 320);
    w = NewWindow(0, &bounds, (ConstStringPtr)"\pControls", true, 2, (WindowPtr)-1L, false, 0);
    SetPort(w);

    ctls[0] = make(w, 10, 10, 30, 80, "\pOK", 0, 0, 1, pushButProc);
    ctls[1] = make(w, 10, 90, 30, 190, "\pCancel", 0, 0, 1, pushButProc);
    ctls[2] = make(w, 40, 10, 56, 140, "\pCheck Box", 0, 0, 1, checkBoxProc);
    ctls[3] = make(w, 60, 10, 76, 140, "\pChecked", 1, 0, 1, checkBoxProc);
    ctls[4] = make(w, 80, 10, 96, 140, "\pRadio", 0, 0, 1, radioButProc);
    ctls[5] = make(w, 100, 10, 116, 140, "\pChosen", 1, 0, 1, radioButProc);
    ctls[6] = make(w, 10, 250, 190, 266, "\p", 30, 0, 100, scrollBarProc);
    ctls[7] = make(w, 200, 10, 216, 240, "\p", 0, 0, 10, scrollBarProc);
    ctls[8] = make(w, 10, 280, 150, 296, "\p", 150, 0, 100, scrollBarProc);
    ctls[9] = make(w, 10, 310, 150, 326, "\p", 5, 0, 0, scrollBarProc);
    ctls[10] = make(w, 130, 10, 150, 140, "\pLong button title here", 0, 0, 1, pushButProc);
    ctls[11] = make(w, 160, 10, 176, 140, "\pCheck", 2, 0, 2, checkBoxProc);
    records("made");
    screen("drawn");

    for (i = 0; i < COUNT; i++) {
        test(i, (*ctls[i])->contrlRect.top + 5, (*ctls[i])->contrlRect.left + 5);
        test(i, (*ctls[i])->contrlRect.top - 1, (*ctls[i])->contrlRect.left);
    }
    /* A scroll bar's parts, along it. */
    for (i = 10; i < 190; i += 7)
        test(6, i, 258);
    for (i = 10; i < 240; i += 9)
        test(7, 208, i);
    find(w, 15, 20);
    find(w, 45, 20);
    find(w, 100, 258);
    find(w, 15, 258);
    find(w, 5, 5);
    find(w, 205, 20);

    HiliteControl(ctls[0], inButton);
    HiliteControl(ctls[2], inCheckBox);
    HiliteControl(ctls[4], inCheckBox);
    HiliteControl(ctls[6], inUpButton);
    HiliteControl(ctls[7], inPageDown);
    HiliteControl(ctls[8], inThumb);
    records("hilite");
    screen("hilite");

    for (i = 0; i < COUNT; i++)
        HiliteControl(ctls[i], 255);
    records("inactive");
    screen("inactive");
    find(w, 15, 20);
    test(0, 15, 20);

    for (i = 0; i < COUNT; i++)
        HiliteControl(ctls[i], 0);
    SetControlValue(ctls[6], 75);
    SetControlValue(ctls[7], 20);
    SetControlValue(ctls[8], -5);
    SetControlMaximum(ctls[9], 50);
    SetControlValue(ctls[9], 25);
    SetControlValue(ctls[2], 1);
    SetControlValue(ctls[5], 0);
    SetControlMinimum(ctls[11], 1);
    records("values");
    screen("values");

    MoveControl(ctls[0], 200, 250);
    SizeControl(ctls[1], 60, 30);
    HideControl(ctls[3]);
    SetControlTitle(ctls[4], (ConstStringPtr)"\pRetitled");
    SizeControl(ctls[7], 120, 16);
    records("moved");
    screen("moved");

    probeEnd();
    return 0;
}
