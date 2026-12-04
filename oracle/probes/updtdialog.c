/*
 * UpdtDialog ($A978), as Adobe FrameReader's installer calls it: the
 * items an update region meets drawn again.
 *
 * A dialog (NewDialog, documentProc, at (60, 60, 260, 360)) of five
 * items: 1 a button (10, 10, 30, 80) "OK"; 2 static text (40, 10, 56,
 * 150) "Static"; 3 a user item (60, 10, 80, 80); 4 a user item (100, 200,
 * 120, 260); 5 edit text (130, 10, 146, 150) "Edit". The user items'
 * procedure notes its calls. Each case: the dialog drawn (DrawDialog), its
 * port erased, the calls forgotten, then UpdtDialog with a region.
 *
 * * `updt` args the case: the user item calls (item numbers, in order,
 *   `-` none), then each item's black pixels in its rect, `,` between.
 *   - `top`: the region (0, 0, 85, 100); `edge`: (122, 200, 124, 260),
 *     two below item 4; `far`: (122, 270, 124, 300), right of it too;
 *   - `all`: the port's rect; `textonly`: (44, 20, 50, 60), inside item 2.
 */

#include "probe.h"
#include <string.h>

static DialogPtr d;
static char calls[40];
static char *cp;

static pascal void userProc(WindowPtr w, short item)
{
    if (cp - calls < 30)
        cp = probeNumber(cp, item);
}

static unsigned char ditl[200];
static short n;

static void w16(unsigned v)
{
    ditl[n++] = v >> 8;
    ditl[n++] = v;
}

static void item(short top, short left, short bottom, short right, unsigned char type, const char *text)
{
    short len = strlen(text);

    w16(0);
    w16(0);
    w16(top);
    w16(left);
    w16(bottom);
    w16(right);
    ditl[n++] = type;
    ditl[n++] = len;
    memcpy(ditl + n, text, len);
    n += len;
    if (n & 1)
        n++;
}

static const Rect rects[5] = {
    {10, 10, 30, 80}, {40, 10, 56, 150}, {60, 10, 80, 80},
    {100, 200, 120, 260}, {130, 10, 146, 150},
};

static long ink(const Rect *r)
{
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    Point o;
    short x, y;
    long count = 0;

    o.h = 0;
    o.v = 0;
    LocalToGlobal(&o);
    for (y = r->top; y < r->bottom; y++)
        for (x = r->left; x < r->right; x++) {
            short gx = o.h + x, gy = o.v + y;
            if (base[gy * 64 + (gx >> 3)] & (0x80 >> (gx & 7)))
                count++;
        }
    return count;
}

static void run(const char *name, short top, short left, short bottom, short right)
{
    RgnHandle rgn = NewRgn();
    Rect r;
    char *p = probeResult;
    short i;

    SetPort(d);
    DrawDialog(d);
    EraseRect(&d->portRect);
    cp = calls;
    SetRect(&r, left, top, right, bottom);
    RectRgn(rgn, &r);
    UpdateDialog(d, rgn);
    DisposeRgn(rgn);
    *cp = '\0';
    if (cp == calls)
        *p++ = '-';
    strcpy(p, calls);
    p += strlen(p);
    for (i = 0; i < 5; i++) {
        *p++ = i ? ',' : ' ';
        p = probeNumber(p, ink(&rects[i]));
    }
    probe("updt", name, probeResult);
}

int main(void)
{
    Handle items;
    Rect bounds;
    short type, i;
    Handle h;
    Rect r;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pupdtdialog.out");
    n = 0;
    w16(4);
    item(10, 10, 30, 80, ctrlItem + btnCtrl, "OK");
    item(40, 10, 56, 150, statText, "Static");
    item(60, 10, 80, 80, userItem, "");
    item(100, 200, 120, 260, userItem, "");
    item(130, 10, 146, 150, editText, "Edit");
    items = NewHandle(n);
    memcpy(*items, ditl, n);
    SetRect(&bounds, 60, 60, 360, 260);
    d = NewDialog(0, &bounds, (ConstStringPtr)"\pUpdt", true, documentProc, (WindowPtr)-1L, false, 0, items);
    for (i = 3; i <= 4; i++) {
        GetDialogItem(d, i, &type, &h, &r);
        SetDialogItem(d, i, type, (Handle)userProc, &r);
    }
    run("top", 0, 0, 85, 100);
    run("edge", 122, 200, 124, 260);
    run("far", 122, 270, 124, 300);
    run("all", d->portRect.top, d->portRect.left, d->portRect.bottom, d->portRect.right);
    run("textonly", 44, 20, 50, 60);
    probeEnd();
    return 0;
}
