/*
 * The Dialog Manager: a dialog from its DLOG and DITL, every kind of item,
 * drawn; ModalDialog's events, ended by a filter and by the Return key; an
 * alert from its ALRT.
 *
 * * `screen`: the whole screen, four records, args `<step>:<first row>`.
 *   Steps: `drawn` after GetNewDialog, SelIText of item 4 and DrawDialog;
 *   `settext` after SetIText of item 9; `modal` from inside ModalDialog,
 *   the filter's first null event; `gone` after DisposDialog; `alert` from
 *   inside StopAlert, its filter's first null event; `after` after it.
 * * `item`: GetDItem of each item, args the item: its type, its rect, and
 *   for a text item its text (GetIText).
 * * `dlg`: the dialog record's editField, editOpen and aDefItem, and its
 *   TE record's selStart and selEnd; args the step.
 * * `events`: the event kinds ModalDialog's (or the alert's) filter was
 *   given, in order, to the first null; args `modal` or `alert`.
 * * `hit`: the item ModalDialog or the alert answered; args `modal`,
 *   `return` (a Return key posted first, no filter), `alert`.
 */

#include "probe.h"

#define ROWS 342
#define ROW 64

static char seen[64];
static short nseen;
static const char *capture;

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

/* Notes each event; at the first null, the screen, and item 1. */
static pascal Boolean filter(DialogPtr d, EventRecord *e, INTEGER *item)
{
    (void)d;
    if (nseen < 60) {
        seen[nseen++] = 'a' + e->what;
    }
    if (e->what == nullEvent) {
        seen[nseen] = '\0';
        screen(capture);
        *item = 1;
        return true;
    }
    return false;
}

static void post(short code, long message)
{
    register long d0 asm("d0") = message;
    register long a0 asm("a0") = code;

    asm volatile(".short 0xA02F" : "+r"(d0), "+r"(a0) : : "d1", "d2", "a1", "cc", "memory");
}

static void dlg(DialogPeek d, const char *step)
{
    char *p = probeResult;
    TEPtr t = *d->textH;

    p = probeNumber(p, d->editField);
    *p++ = ',';
    p = probeNumber(p, d->editOpen);
    *p++ = ',';
    p = probeNumber(p, d->aDefItem);
    *p++ = ',';
    p = probeNumber(p, t->selStart);
    *p++ = ',';
    probeNumber(p, t->selEnd);
    probe("dlg", step, probeResult);
}

int main(void)
{
    DialogPtr d;
    INTEGER item, type;
    Handle h;
    Rect r;
    Str255 text;
    short i, n;
    char *p;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pdialogs.out");

    ParamText((ConstStringPtr)"\pfirst", (ConstStringPtr)"\psecond", (ConstStringPtr)"", (ConstStringPtr)"");
    d = GetNewDialog(128, 0, (WindowPtr)-1L);
    dlg((DialogPeek)d, "new");
    SelectDialogItemText(d, 4, 0, 32767);
    DrawDialog(d);
    dlg((DialogPeek)d, "drawn");
    screen("drawn");

    for (i = 1; i <= 10; i++) {
        GetDialogItem(d, i, &type, &h, &r);
        p = probeNumber(probeResult, type);
        *p++ = ' ';
        p = probeNumber(p, r.top);
        *p++ = ':';
        p = probeNumber(p, r.left);
        *p++ = ':';
        p = probeNumber(p, r.bottom);
        *p++ = ':';
        p = probeNumber(p, r.right);
        if ((type & 0x7F) == statText || (type & 0x7F) == editText) {
            GetDialogItemText(h, text);
            *p++ = ' ';
            for (n = 1; n <= text[0]; n++)
                *p++ = text[n];
        }
        *p = '\0';
        probeNumber(probeArgs, i);
        probe("item", probeArgs, probeResult);
    }

    GetDialogItem(d, 9, &type, &h, &r);
    SetDialogItemText(h, (ConstStringPtr)"\pChanged");
    screen("settext");

    capture = "modal";
    nseen = 0;
    ModalDialog((ModalFilterUPP)filter, &item);
    probe("events", "modal", seen);
    probeNumber(probeResult, item);
    probe("hit", "modal", probeResult);
    dlg((DialogPeek)d, "modal");

    post(keyDown, 0x240D);
    ModalDialog(0, &item);
    probeNumber(probeResult, item);
    probe("hit", "return", probeResult);

    DisposeDialog(d);
    screen("gone");

    capture = "alert";
    nseen = 0;
    item = StopAlert(129, (ModalFilterUPP)filter);
    probe("events", "alert", seen);
    probeNumber(probeResult, item);
    probe("hit", "alert", probeResult);
    screen("after");

    probeEnd();
    return 0;
}
