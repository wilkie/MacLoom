/*
 * The dialog's own TextEdit record (`textH`): what the Dialog Manager
 * leaves in it as it makes a dialog, draws it, and sets its texts -- which
 * programs read, to measure a text by its lines.
 *
 * * `te` args `<dialog>:<step>`, dialog `shown` (DLOG 128, visible) or
 *   `hidden` (130, not): the record's hText (`item<n>` where it is item n's
 *   handle, `own` where it is none of them), teLength, destRect, viewRect,
 *   nLines, lineHeight, fontAscent, selStart, selEnd, just, txFont, txSize
 *   -- the rects as top,left,bottom,right. Steps: `new` after GetNewDialog;
 *   `drawn` after DrawDialog; `set2` after SetIText of item 2 (static)
 *   with a longer text; `set4` after SetIText of item 4 (static);
 *   `cal` after TECalText of the record; `sel3` after SelIText of item 3,
 *   0 to 3; `set5` after SetIText of item 5 (edit); `set3` after SetIText
 *   of item 3, the edit item the record holds, to a longer text.
 * * `te` args `statics:<step>`: DLOG 131, hidden, no edit item -- `new`;
 *   `set2`, `set3` after SetIText of its static items 2 and 3; `cal` after
 *   TECalText.
 * * `te` args `edits:new`: DLOG 132, two edit items, the first narrow.
 */

#include "probe.h"

static char *num(char *p, long n, char sep)
{
    p = probeNumber(p, n);
    *p++ = sep;
    return p;
}

static char *rect(char *p, const Rect *r, char sep)
{
    p = num(p, r->top, ',');
    p = num(p, r->left, ',');
    p = num(p, r->bottom, ',');
    return num(p, r->right, sep);
}

/* The current dialog's items. */
static short nitems = 5;

static void te(DialogPtr d, const char *which, const char *step)
{
    TEHandle t = ((DialogPeek)d)->textH;
    TEPtr r = *t;
    char *p = probeResult, args[24], *q = args;
    short i, k;
    Handle h;
    Rect box;

    for (i = 1; i <= nitems; i++) {
        GetDialogItem(d, i, &k, &h, &box);
        if (h == r->hText)
            break;
    }
    if (i <= nitems) {
        const char *s = "item";
        while (*s)
            *p++ = *s++;
        p = num(p, i, ' ');
    } else {
        const char *s = "own ";
        while (*s)
            *p++ = *s++;
    }
    p = num(p, r->teLength, ' ');
    p = rect(p, &r->destRect, ' ');
    p = rect(p, &r->viewRect, ' ');
    p = num(p, r->nLines, ' ');
    p = num(p, r->lineHeight, ' ');
    p = num(p, r->fontAscent, ' ');
    p = num(p, r->selStart, ' ');
    p = num(p, r->selEnd, ' ');
    p = num(p, r->just, ' ');
    p = num(p, r->txFont, ' ');
    p = probeNumber(p, r->txSize);
    while (*which)
        *q++ = *which++;
    *q++ = ':';
    while (*step)
        *q++ = *step++;
    *q = '\0';
    probe("te", args, probeResult);
}

static void run(short id, const char *which)
{
    DialogPtr d = GetNewDialog(id, 0, (WindowPtr)-1L);
    short k;
    Handle h;
    Rect box;

    te(d, which, "new");
    if (id == 128) {
        DrawDialog(d);
        te(d, which, "drawn");
    }
    GetDialogItem(d, 2, &k, &h, &box);
    SetDialogItemText(h, "\pThe software to be installed requires a newer System, which is not on this computer.");
    te(d, which, "set2");
    GetDialogItem(d, 4, &k, &h, &box);
    SetDialogItemText(h, "\pOther");
    te(d, which, "set4");
    TECalText(((DialogPeek)d)->textH);
    te(d, which, "cal");
    SelectDialogItemText(d, 3, 0, 3);
    te(d, which, "sel3");
    GetDialogItem(d, 5, &k, &h, &box);
    SetDialogItemText(h, "\pTyped");
    te(d, which, "set5");
    GetDialogItem(d, 3, &k, &h, &box);
    SetDialogItemText(h, "\pA longer text");
    te(d, which, "set3");
    DisposeDialog(d);
}

static void statics(void)
{
    DialogPtr d;
    short k;
    Handle h;
    Rect box;

    nitems = 4;
    d = GetNewDialog(131, 0, (WindowPtr)-1L);
    te(d, "statics", "new");
    GetDialogItem(d, 2, &k, &h, &box);
    SetDialogItemText(h, "\pThe software to be installed requires a newer System, which is not on this computer.");
    te(d, "statics", "set2");
    GetDialogItem(d, 3, &k, &h, &box);
    SetDialogItemText(h, "\pOther");
    te(d, "statics", "set3");
    TECalText(((DialogPeek)d)->textH);
    te(d, "statics", "cal");
    DisposeDialog(d);

    nitems = 3;
    d = GetNewDialog(132, 0, (WindowPtr)-1L);
    te(d, "edits", "new");
    DisposeDialog(d);
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\pdlgte.out");
    run(128, "shown");
    run(130, "hidden");
    statics();
    probeEnd();
    return 0;
}
