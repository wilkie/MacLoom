/*
 * A TE record's handle size: as TENew makes it, and after TESetText of
 * texts of 0 to 60 lines, going up and coming back down, and after TEKey
 * adds a line.
 *
 * Disk Copy's dialogs' TE records were 104 bytes on the Mac and 98 in
 * MacLoom, the heap's free space 682 bytes apart.
 *
 * * `size`: args the step (`new`, `set <n>` for a text of n lines,
 *   carriage returns between, `key`); the record's handle size, then
 *   nLines.
 */

#include "probe.h"

static char text[400];

static void show(const char *step, TEHandle te)
{
    char *p = probeResult;

    p = probeNumber(p, GetHandleSize((Handle)te));
    *p++ = ' ';
    p = probeNumber(p, (**te).nLines);
    *p = '\0';
    probe("size", step, probeResult);
}

static void set(TEHandle te, short lines)
{
    short i, n = 0;
    char *p;

    for (i = 0; i < lines; i++) {
        if (i > 0)
            text[n++] = '\r';
        text[n++] = 'a' + i % 26;
    }
    TESetText(text, n, te);
    p = probeArgs;
    *p++ = 's';
    *p++ = 'e';
    *p++ = 't';
    *p++ = ' ';
    p = probeNumber(p, lines);
    *p = '\0';
    show(probeArgs, te);
}

int main(void)
{
    static const short counts[] = { 0, 1, 2, 3, 4, 5, 8, 12, 20, 60, 20, 12, 5, 1, 0 };
    Rect r;
    TEHandle te;
    short i;

    probeInitToolbox();
    probeOpen("\ptesize.out");
    SetRect(&r, 10, 10, 200, 100);
    te = TENew(&r, &r);
    show("new", te);
    for (i = 0; i < (short)(sizeof counts / sizeof counts[0]); i++)
        set(te, counts[i]);
    set(te, 3);
    TEKey('\r', te);
    show("key", te);
    probeEnd();
    return 0;
}
