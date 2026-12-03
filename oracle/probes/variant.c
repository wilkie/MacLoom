/*
 * GetCVariant ($A809) and GetWVariant ($A80A): a control's and a window's
 * variation code, for definitions with several, and the definition
 * procedure's high byte beside it (hex).
 *
 * * `control` args the procID: the variant, then the high byte.
 * * `window` args the procID: the variant, then the high byte.
 */

#include "probe.h"

static const short controls[] = {0, 1, 2, 8, 9, 16, 3, 15};
static const short windows[] = {0, 1, 2, 3, 4, 8, 12, 16, 7, 128 * 16 + 5};

int main(void)
{
    WindowPtr w;
    ControlHandle c;
    Rect r;
    short i;
    char *p;

    probeInitToolbox();
    probeOpen("\pvariant.out");
    SetRect(&r, 60, 80, 300, 200);
    w = NewWindow(0, &r, "\pV", false, 0, (WindowPtr)-1, false, 0);
    for (i = 0; i < (short)(sizeof controls / sizeof controls[0]); i++) {
        SetRect(&r, 10, 10, 100, 30);
        c = NewControl(w, &r, "\pC", false, 0, 0, 1, controls[i], 0);
        p = probeNumber(probeArgs, controls[i]);
        *p = '\0';
        p = probeNumber(probeResult, GetControlVariant(c));
        *p++ = ' ';
        p = probeHex(p, *(unsigned char *)&(**c).contrlDefProc, 2);
        *p = '\0';
        probe("control", probeArgs, probeResult);
        DisposeControl(c);
    }
    DisposeWindow(w);
    for (i = 0; i < (short)(sizeof windows / sizeof windows[0]); i++) {
        SetRect(&r, 60, 80, 300, 200);
        w = NewWindow(0, &r, "\pV", false, windows[i], (WindowPtr)-1, true, 0);
        p = probeNumber(probeArgs, windows[i]);
        *p = '\0';
        p = probeNumber(probeResult, GetWVariant(w));
        *p++ = ' ';
        p = probeHex(p, *(unsigned char *)&((WindowPeek)w)->windowDefProc, 2);
        *p = '\0';
        probe("window", probeArgs, probeResult);
        DisposeWindow(w);
    }
    probeEnd();
    return 0;
}
