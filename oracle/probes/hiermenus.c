/*
 * Hierarchical menus in the menu list (InsertMenu with beforeID -1), as
 * 3Wiz puts in four that its menu bar does not show.
 *
 * * `list` args the step: the menu list's bytes (GetMenuBar's copy of
 *   `MenuList`), in hex, each handle replaced by the menu's ID in
 *   brackets; and its size.
 *   - `bar`: menus 128 and 129 inserted (beforeID 0);
 *   - `hier`: then 200 and 201 inserted with beforeID -1;
 *   - `again`: then 200 inserted again with -1, and 129 with -1;
 *   - `deleted`: then DeleteMenu(200);
 *   - `cleared`: then ClearMenuBar.
 * * `handle` args the ID: whether GetMenuHandle finds it (after `again`).
 * * `screen`: the menu bar's rows (0 to 19, bytes 0 to 31) in hex, `/`
 *   between, after DrawMenuBar at `again`.
 */

#include "probe.h"
#include <string.h>

static MenuHandle menus[4];
static const short ids[4] = { 128, 129, 200, 201 };

static void listStep(const char *step)
{
    Handle list = GetMenuBar();
    long size = GetHandleSize(list);
    unsigned char *b = (unsigned char *)*list;
    char *p = probeResult;
    long i;
    int k;

    for (i = 0; i < size; i++) {
        if (i + 4 <= size) {
            unsigned long v = ((unsigned long)b[i] << 24) | ((unsigned long)b[i + 1] << 16)
                | ((unsigned long)b[i + 2] << 8) | b[i + 3];

            /* Read byte by byte: an odd address's long is an address
             * error on the 68000. */
            for (k = 0; k < 4; k++)
                if (menus[k] && v == (unsigned long)menus[k])
                    break;
            if (k < 4) {
                *p++ = '[';
                p = probeNumber(p, ids[k]);
                *p++ = ']';
                i += 3;
                continue;
            }
        }
        p = probeHex(p, b[i], 2);
    }
    *p++ = ' ';
    probeNumber(p, size);
    probe("list", step, probeResult);
    DisposeHandle(list);
}

int main(void)
{
    static const char *const titles[4] = { "\pAlpha", "\pBeta", "\pGamma", "\pDelta" };
    unsigned char *base;
    char *p;
    int i, x, y;

    probeInitToolbox();
    HideCursor();
    probeOpen("\phiermenus.out");
    ClearMenuBar();
    for (i = 0; i < 4; i++) {
        menus[i] = NewMenu(ids[i], (ConstStr255Param)titles[i]);
        AppendMenu(menus[i], "\pOne;Two");
    }
    InsertMenu(menus[0], 0);
    InsertMenu(menus[1], 0);
    listStep("bar");
    InsertMenu(menus[2], -1);
    InsertMenu(menus[3], -1);
    listStep("hier");
    InsertMenu(menus[2], -1);
    InsertMenu(menus[1], -1);
    listStep("again");
    for (i = 0; i < 4; i++) {
        probeNumber(probeArgs, ids[i]);
        probeResult[0] = GetMenuHandle(ids[i]) == menus[i] ? '1' : '0';
        probeResult[1] = '\0';
        probe("handle", probeArgs, probeResult);
    }
    DrawMenuBar();
    base = (unsigned char *)qd.screenBits.baseAddr;
    p = probeResult;
    for (y = 0; y < 20; y++) {
        if (y)
            *p++ = '/';
        for (x = 0; x < 32; x++)
            p = probeHex(p, base[y * 64 + x], 2);
    }
    *p = '\0';
    probe("screen", "bar", probeResult);
    DeleteMenu(200);
    listStep("deleted");
    ClearMenuBar();
    listStep("cleared");
    probeEnd();
    return 0;
}
