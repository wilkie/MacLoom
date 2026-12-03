/*
 * GetItemStyle ($A941): what it writes where its VAR chStyle points --
 * byte or word -- for an item given a style, one left plain, and an item
 * past the menu's last. The four bytes there are $A5 before.
 *
 * * `style` args the item: the four bytes after, in hex.
 */

#include "probe.h"

static void get(MenuHandle m, short item)
{
    unsigned char out[4];
    char *p;
    short k;

    for (k = 0; k < 4; k++)
        out[k] = 0xA5;
    GetItemStyle(m, item, (void *)out);
    p = probeNumber(probeArgs, item);
    *p = '\0';
    p = probeResult;
    for (k = 0; k < 4; k++)
        p = probeHex(p, out[k], 2);
    *p = '\0';
    probe("style", probeArgs, probeResult);
}

int main(void)
{
    MenuHandle m;

    probeInitToolbox();
    probeOpen("\pitemstyle.out");
    m = NewMenu(200, "\pStyles");
    AppendMenu(m, "\pPlain;Bold;Odd");
    SetItemStyle(m, 2, bold | underline);
    SetItemStyle(m, 3, 0xA3);
    get(m, 1);
    get(m, 2);
    get(m, 3);
    get(m, 9);
    get(m, 0);
    DisposeMenu(m);
    probeEnd();
    return 0;
}
