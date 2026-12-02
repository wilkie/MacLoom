/*
 * TextEdit drawing a record: TEUpdate, TEActivate's caret, TESetSelect's
 * highlight (on one line and across lines), TEDeactivate, TESetJust, and
 * the text changed by TEKey, TEDelete and TEInsert. TEIdle is never called,
 * so the caret does not blink.
 *
 * * `screen`: the window's rows (40 to 220 of the screen, whole rows in
 *   hex, `/`), args the step.
 * * `te`: selStart, selEnd, teLength, nLines and the text, args the step.
 */

#include "probe.h"

#define ROW 64

static WindowPtr w;
static TEHandle te;

static void snap(const char *step)
{
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    short y, x, i;
    char *p = probeResult;
    TEPtr t = *te;
    char *text = *t->hText;

    for (y = 40; y < 220; y++) {
        if (y > 40)
            *p++ = '/';
        for (x = 0; x < ROW; x++)
            p = probeHex(p, base[y * ROW + x], 2);
    }
    *p = '\0';
    probe("screen", step, probeResult);

    p = probeNumber(probeResult, t->selStart);
    *p++ = ',';
    p = probeNumber(p, t->selEnd);
    *p++ = ',';
    p = probeNumber(p, t->teLength);
    *p++ = ',';
    p = probeNumber(p, t->nLines);
    *p++ = ' ';
    for (i = 0; i < t->teLength; i++)
        *p++ = text[i] == '\r' ? '|' : text[i];
    *p = '\0';
    probe("te", step, probeResult);
}

int main(void)
{
    static const char text[] = "TextEdit draws this text in its record, wrapping at the edge.\rA second paragraph.";
    Rect bounds, dest;

    probeInitToolbox();
    HideCursor();
    probeOpen("\ptedisplay.out");

    SetRect(&bounds, 40, 60, 300, 200);
    w = NewWindow(0, &bounds, (ConstStringPtr)"\pText", true, 4, (WindowPtr)-1L, false, 0);
    SetPort(w);
    TextFont(0);
    SetRect(&dest, 8, 8, 200, 130);
    te = TENew(&dest, &dest);
    TESetText((Ptr)text, sizeof text - 1, te);
    TEUpdate(&w->portRect, te);
    snap("update");

    TEActivate(te);
    snap("activate");

    TESetSelect(0, 8, te);
    snap("select");

    TESetSelect(20, 70, te);
    snap("across");

    TESetSelect(5, 5, te);
    snap("caret");

    TEDeactivate(te);
    snap("deactivate");

    TEActivate(te);
    TEKey('X', te);
    TEKey('y', te);
    snap("typed");

    TEKey(8, te);
    snap("backspace");

    TESetSelect(0, 4, te);
    TEDelete(te);
    snap("delete");

    TEInsert("New ", 4, te);
    snap("insert");

    TESetAlignment(teJustCenter, te);
    EraseRect(&w->portRect);
    TEUpdate(&w->portRect, te);
    snap("center");

    probeEnd();
    return 0;
}
