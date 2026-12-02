/*
 * FindDItem ($A984): which item a point in a dialog is in -- BBEdit asks
 * it of its Standard File dialog's clicks. The dialog (finditem.r): One
 * (10,10)-(30,80), Two (20,50)-(60,120) under it, disabled; a user item
 * (70,10)-(90,80); an empty one at (100,10)-(100,80); a button, hidden by
 * HideDItem before the second pass; an edit text (150,200)-(170,300).
 *
 * * `find` args `<pass>:<v>,<h>`, pass `shown` or `hidden` (item 5
 *   hidden): FindDItem's result -- the item's number less one, -1 for
 *   none.
 */

#include "probe.h"

static const short points[][2] = {
    { 10, 10 }, { 29, 79 }, { 30, 79 }, { 29, 80 }, { 9, 10 }, { 25, 60 },
    { 25, 100 }, { 59, 119 }, { 60, 60 }, { 80, 40 }, { 100, 40 }, { 99, 40 },
    { 130, 40 }, { 160, 250 }, { 150, 200 }, { 0, 0 }, { -5, -5 }, { 300, 300 },
};

static void pass(DialogPtr d, const char *name)
{
    unsigned i;
    char *a;
    Point pt;

    for (i = 0; i < sizeof points / sizeof points[0]; i++) {
        a = probeArgs;
        while (*name)
            *a++ = *name++;
        name -= a - probeArgs;
        *a++ = ':';
        a = probeNumber(a, points[i][0]);
        *a++ = ',';
        probeNumber(a, points[i][1]);
        pt.v = points[i][0];
        pt.h = points[i][1];
        probeNumber(probeResult, FindDialogItem(d, pt));
        probe("find", probeArgs, probeResult);
    }
}

int main(void)
{
    DialogPtr d;

    probeInitToolbox();
    probeOpen("\pfinditem.out");
    d = GetNewDialog(128, 0, (WindowPtr)-1L);
    pass(d, "shown");
    HideDialogItem(d, 5);
    pass(d, "hidden");
    DisposeDialog(d);
    probeEnd();
    return 0;
}
