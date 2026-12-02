/*
 * ModalDialog by a hand: a check box clicked, an edit field clicked into
 * and typed in -- letters, a digit, Backspace, Space -- Tab to the other
 * field, a shifted letter over its selection, and OK, on the hardware
 * (probe.h's timelines).
 *
 * * `hits`: every item ModalDialog answered, in order, comma-separated.
 * * `text`: GetIText of each edit item, args the item.
 * * `state`: editField, the TE record's selStart and selEnd, and the check
 *   box's value.
 * * `screen`: the whole screen, four records, once the current field's
 *   text is all selected (so no blinking caret is in it).
 */

#include "probe.h"

#define ROWS 342
#define ROW 64

static ProbeTimeline timeline;

static void step(short tick, short kind, short a, short b)
{
    ProbeStep *s = &timeline.steps[timeline.count++];

    s->tick = tick;
    s->kind = kind;
    s->a = a;
    s->b = b;
}

static void key(short tick, short k)
{
    step(tick, PROBE_KEY_DOWN, k, 0);
    step(tick + 3, PROBE_KEY_UP, k, 0);
}

static void screen(const char *name)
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
        while (*name)
            *p++ = *name++;
        name -= (p - probeArgs);
        *p++ = ':';
        probeNumber(p, first);
        probe("screen", probeArgs, probeResult);
    }
}

int main(void)
{
    DialogPtr d;
    DialogPeek dp;
    INTEGER item, type;
    Handle h;
    Rect r;
    Str255 text;
    short hits[32], n = 0, i, k;
    long started;
    char *p;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pdialogclick.out");

    d = GetNewDialog(128, 0, (WindowPtr)-1L);
    dp = (DialogPeek)d;

    step(2, PROBE_MOVE, 168, 110);   /* the check box */
    step(4, PROBE_DOWN, 0, 0);
    step(7, PROBE_UP, 0, 0);
    step(10, PROBE_MOVE, 198, 270);  /* into the empty field */
    step(12, PROBE_DOWN, 0, 0);
    step(15, PROBE_UP, 0, 0);
    key(18, PROBE_KEY_A);
    key(24, PROBE_KEY_Q);
    key(30, PROBE_KEY_1);
    key(36, PROBE_KEY_BACKSPACE);
    key(42, PROBE_KEY_SPACE);
    key(48, PROBE_KEY_TAB);
    step(54, PROBE_KEY_DOWN, PROBE_KEY_SHIFT, 0);
    key(56, PROBE_KEY_A);
    step(62, PROBE_KEY_UP, PROBE_KEY_SHIFT, 0);
    step(66, PROBE_MOVE, 256, 385);  /* OK */
    step(68, PROBE_DOWN, 0, 0);
    step(72, PROBE_UP, 0, 0);
    step(75, PROBE_MOVE, 330, 500);

    probeInputStart(&timeline);
    for (n = 0; n < 32; n++) {
        ModalDialog(0, &item);
        hits[n] = item;
        if (item == 3) {
            GetDialogItem(d, 3, &type, &h, &r);
            SetControlValue((ControlHandle)h, !GetControlValue((ControlHandle)h));
        }
        if (item == 1) {
            n++;
            break;
        }
    }
    started = TickCount();
    while (!probeInputDone(&timeline) && TickCount() < started + 300)
        ;

    p = probeResult;
    for (i = 0; i < n; i++) {
        if (i)
            *p++ = ',';
        p = probeNumber(p, hits[i]);
    }
    *p = '\0';
    probe("hits", "", probeResult);

    for (i = 4; i <= 5; i++) {
        GetDialogItem(d, i, &type, &h, &r);
        GetDialogItemText(h, text);
        p = probeResult;
        for (k = 1; k <= text[0]; k++)
            *p++ = text[k];
        *p = '\0';
        probeNumber(probeArgs, i);
        probe("text", probeArgs, probeResult);
    }

    GetDialogItem(d, 3, &type, &h, &r);
    p = probeNumber(probeResult, dp->editField);
    *p++ = ',';
    p = probeNumber(p, (*dp->textH)->selStart);
    *p++ = ',';
    p = probeNumber(p, (*dp->textH)->selEnd);
    *p++ = ',';
    probeNumber(p, GetControlValue((ControlHandle)h));
    probe("state", "", probeResult);

    SelectDialogItemText(d, dp->editField + 1, 0, 32767);
    screen("end");

    probeEnd();
    return 0;
}
