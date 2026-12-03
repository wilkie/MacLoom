/*
 * DelMenuItem ($A952): an item taken out of a menu made by AppendMenu.
 *
 * * `del` args the item deleted, in turn, from "A;B(;C;D;E(;F" (B and E
 *   disabled), menu 200: 2, then 0, then 9 (past the last), then 5 (the
 *   last), then 1. Each: the count (CountMItems), the enable flags (hex),
 *   the menu's width and height (hex), the handle's size, and the items'
 *   names, `/` between.
 */

#include "probe.h"
#include <string.h>

static MenuHandle menu;

static void show(const char *label)
{
    char *p = probeResult;
    short n = CountMItems(menu), i;
    Str255 name;

    p = probeNumber(p, n);
    *p++ = ' ';
    p = probeHex(p, (*menu)->enableFlags, 8);
    *p++ = ' ';
    p = probeHex(p, (unsigned short)(*menu)->menuWidth, 4);
    *p++ = ' ';
    p = probeHex(p, (unsigned short)(*menu)->menuHeight, 4);
    *p++ = ' ';
    p = probeNumber(p, GetHandleSize((Handle)menu));
    *p++ = ' ';
    for (i = 1; i <= n; i++) {
        GetMenuItemText(menu, i, name);
        memcpy(p, name + 1, name[0]);
        p += name[0];
        if (i < n)
            *p++ = '/';
    }
    *p = '\0';
    probe("del", label, probeResult);
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\pdelmenu.out");
    menu = NewMenu(200, "\pTest");
    AppendMenu(menu, "\pA;B(;C;D;E(;F");
    CalcMenuSize(menu);
    show("start");
    DeleteMenuItem(menu, 2);
    show("2");
    DeleteMenuItem(menu, 0);
    show("0");
    DeleteMenuItem(menu, 9);
    show("9");
    DeleteMenuItem(menu, 5);
    show("5");
    DeleteMenuItem(menu, 1);
    show("1");
    probeEnd();
    return 0;
}
