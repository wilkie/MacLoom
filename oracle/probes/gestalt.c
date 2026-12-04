/*
 * Gestalt (`$A1AD`) on the Plus under System 6.0.8: every selector the
 * System 7 interfaces name that a System 6 program might ask, and some
 * that are not there.
 *
 * * `gestalt`: args the selector: its result, then its response (hex).
 */

#include "probe.h"

static const char *selectors[] = {
    "vers", "sysv", "mach", "proc", "fpu ", "mmu ", "qd  ", "ram ", "lram",
    "kbd ", "addr", "alis", "apple", "atlk", "bugz", "dict", "edtn", "font",
    "fs  ", "hdwr", "help", "icmp", "kbd ", "lmgr", "misc", "nlsv", "os  ",
    "pmgr", "ppc ", "rsrc", "scri", "serd", "snd ", "stdf", "tabl", "teat",
    "tsmv", "ugrp", "vm  ", "wma ", "xttt", "zzzz", "cbon", "qdrw", "fxfr",
    "te  ", "sysa", "tmgr", "pcmc", "ser ", "fold", "fndr", "expm", "cmnu", "mbar",
    "dlog", "ctbx", "evnt", "a/ux", "qtim",
};

int main(void)
{
    short i;

    probeInitToolbox();
    probeOpen("\pgestalt.out");
    for (i = 0; i < (short)(sizeof selectors / sizeof selectors[0]); i++) {
        const char *s = selectors[i];
        OSType sel = ((OSType)(unsigned char)s[0] << 24) | ((OSType)(unsigned char)s[1] << 16) |
                     ((OSType)(unsigned char)s[2] << 8) | (unsigned char)s[3];
        long response = 0x5A5A5A5A;
        OSErr err = Gestalt(sel, &response);
        char *p = probeNumber(probeResult, err);

        *p++ = ' ';
        probeHex(p, response, 8);
        probe("gestalt", s, probeResult);
    }
    probeEnd();
    return 0;
}
