/*
 * A dialog's CNTL items: where each control goes, and with what of its
 * CNTL. The items' rectangles are not their CNTLs' (dlgcntl.r).
 *
 * * `rect` args the item: the control's rectangle (top left bottom
 *   right), then its value, minimum, maximum and reference.
 */

#include "probe.h"

int main(void)
{
    DialogPtr d;
    short k, kind;
    Handle h;
    Rect r;
    ControlHandle c;
    char *p;

    probeInitToolbox();
    probeOpen("\pdlgcntl.out");
    d = GetNewDialog(128, 0, (WindowPtr)-1);
    for (k = 1; k <= 2; k++) {
        GetDialogItem(d, k, &kind, &h, &r);
        c = (ControlHandle)h;
        p = probeNumber(probeArgs, k);
        *p = '\0';
        p = probeNumber(probeResult, (**c).contrlRect.top);
        *p++ = ' ';
        p = probeNumber(p, (**c).contrlRect.left);
        *p++ = ' ';
        p = probeNumber(p, (**c).contrlRect.bottom);
        *p++ = ' ';
        p = probeNumber(p, (**c).contrlRect.right);
        *p++ = ' ';
        p = probeNumber(p, (**c).contrlValue);
        *p++ = ' ';
        p = probeNumber(p, (**c).contrlMin);
        *p++ = ' ';
        p = probeNumber(p, (**c).contrlMax);
        *p++ = ' ';
        p = probeNumber(p, (**c).contrlRfCon);
        *p = '\0';
        probe("rect", probeArgs, probeResult);
    }
    DisposeDialog(d);
    probeEnd();
    return 0;
}
