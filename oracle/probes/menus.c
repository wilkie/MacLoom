/*
 * The Menu Manager: menus made from item strings, the menu bar drawn and
 * highlighted, keyboard equivalents, and each menu as its definition
 * procedure -- the System's MDEF 0 -- sizes and draws it.
 *
 * * `bar`: the menu bar, the screen's top 20 rows in hex joined by `/`,
 *   args the step: `init` after the Init calls, `drawn` after DrawMenuBar,
 *   `hilite<id>` after HiliteMenu, `key` after MenuKey('Q'), `off` after
 *   HiliteMenu(0).
 * * `menu`: a menu's record in hex, but for menuProc (an address): menuID,
 *   menuWidth, menuHeight, then enableFlags and menuData; args its ID.
 * * `list`: the menu list (MenuList): its first three words, then each
 *   menu's left edge -- not the handles.
 * * `key`: MenuKey of a character, in hex; args the character.
 * * `draw`: a menu drawn by its MDEF at (40, 30) -- mSizeMsg, then the rect
 *   erased and mDrawMsg, as MenuSelect does -- the rect's rows in hex, from
 *   the byte holding its left edge to the byte holding its right; args the
 *   menu's ID.
 */

#include "probe.h"

#define ROW 64

static void bar(const char *step)
{
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    short y, x;
    char *p = probeResult;

    for (y = 0; y < 20; y++) {
        if (y)
            *p++ = '/';
        for (x = 0; x < ROW; x++)
            p = probeHex(p, base[y * ROW + x], 2);
    }
    *p = '\0';
    probe("bar", step, probeResult);
}

static void record(MenuHandle m)
{
    unsigned char *b = (unsigned char *)*m;
    long size = GetHandleSize((Handle)m), i;
    char *p = probeResult;

    for (i = 0; i < size; i++)
        if (i < 6 || i >= 10)
            p = probeHex(p, b[i], 2);
    *p = '\0';
    probeNumber(probeArgs, (*m)->menuID);
    probe("menu", probeArgs, probeResult);
}

static void list(void)
{
    short *l = *(short **)*(Handle *)0x0A1C;
    short count = l[0] / 6, i;
    char *p = probeResult;

    for (i = 0; i < 3; i++) {
        p = probeNumber(p, l[i]);
        *p++ = ',';
    }
    for (i = 1; i <= count; i++) {
        p = probeNumber(p, l[i * 3 + 2]);
        *p++ = i < count ? ',' : '\0';
    }
    *p = '\0';
    probe("list", "", probeResult);
}

static void key(char c)
{
    char args[2] = { c, 0 };

    probeHex(probeResult, MenuKey(c), 8)[0] = '\0';
    probe("key", args, probeResult);
}

static void draw(MenuHandle m)
{
    unsigned char *base = (unsigned char *)qd.screenBits.baseAddr;
    Handle proc = (*m)->menuProc;
    MenuDefProcPtr mdef;
    Rect r;
    Point hit = { 0, 0 };
    short item = 0, y, x;
    char *p = probeResult;
    GrafPtr wmgr;

    GetWMgrPort(&wmgr);
    SetPort(wmgr);
    HLock(proc);
    mdef = (MenuDefProcPtr)*proc;
    SetRect(&r, 30, 40, 30, 40);
    mdef(mSizeMsg, m, &r, hit, &item);
    SetRect(&r, 30, 40, 30 + (*m)->menuWidth, 40 + (*m)->menuHeight);
    EraseRect(&r);
    mdef(mDrawMsg, m, &r, hit, &item);
    HUnlock(proc);

    for (y = r.top; y < r.bottom; y++) {
        if (y > r.top)
            *p++ = '/';
        for (x = r.left / 8; x <= (r.right - 1) / 8; x++)
            p = probeHex(p, base[y * ROW + x], 2);
    }
    *p = '\0';
    probeNumber(probeArgs, (*m)->menuID);
    probe("draw", probeArgs, probeResult);
}

int main(void)
{
    static unsigned char apple[] = "\p\024";
    MenuHandle a, f, e, s;

    probeInitToolbox();
    HideCursor();
    probeOpen("\pmenus.out");
    bar("init");

    a = NewMenu(128, apple);
    AppendMenu(a, "\pAbout Probe\311;(-");
    AppendResMenu(a, 'DRVR');
    f = NewMenu(129, "\pFile");
    AppendMenu(f, "\pNew/N;Open\311/O;(-;Close/W;Save/S;(Save As\311;(-;Quit/Q");
    e = NewMenu(130, "\pEdit");
    AppendMenu(e, "\p(Undo/Z;(-;Cut/X;Copy/C;Paste/V;Clear");
    s = NewMenu(131, "\pStyle");
    AppendMenu(s, "\pPlain;Bold<B;Italic<I;Underline<U;Outline<O;Shadow<S;!\022Checked;^1Icon");
    DisableItem(e, 4);
    CheckItem(s, 1, true);
    SetItemStyle(s, 1, bold);
    InsertMenu(a, 0);
    InsertMenu(f, 0);
    InsertMenu(e, 0);
    InsertMenu(s, 0);
    DrawMenuBar();
    bar("drawn");

    record(a);
    record(f);
    record(e);
    record(s);
    list();

    HiliteMenu(129);
    bar("hilite129");
    HiliteMenu(131);
    bar("hilite131");
    HiliteMenu(0);
    bar("off");

    key('Q');
    bar("key");
    HiliteMenu(0);
    key('q');
    HiliteMenu(0);
    key('V');
    HiliteMenu(0);
    key('Z');
    key('B');
    HiliteMenu(0);
    key('K');

    draw(f);
    draw(e);
    draw(s);
    draw(a);

    probeEnd();
    return 0;
}
