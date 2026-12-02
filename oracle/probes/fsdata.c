/*
 * The File Manager's structures in memory, as a booted Plus has them, read
 * directly -- as Standard File and other programs read them: the volume
 * control block, the drive queue's elements (and the four bytes of flags
 * before each), the file control blocks in use, the working directory
 * control blocks.
 *
 * * `lowmem`: DrvQHdr, VCBQHdr, DefVCBPtr, FCBSPtr, WDCBsPtr, SFSaveDisk,
 *   CurDirStore, BootDrive -- in hex. Addresses are the Mac's own and differ
 *   from MacLoom's: they are recorded, not compared (see `vcb` etc.).
 * * `vcb`: the default volume's VCB, its 178 bytes in hex; nought its
 *   qLink, vcbLsMod (the disk's date of writing, new each recording), and
 *   its pointers vcbMAdr (80), vcbBufAdr (84) and vcbCtlBuf (168).
 * * `drive:<n>`: each drive queue element: its four flag bytes, then qType,
 *   dQDrive, dQRefNum, dQFSID, dQDrvSz, dQDrvSz2.
 * * `fcbs`: the FCB buffer's length word and each FCB in use: refnum, then
 *   its 94 bytes in hex, fcbVPtr and fcbBfAdr nought.
 * * `wdcbs`: the WDCB table's length word and each WDCB in use: refnum
 *   ($8000 + its offset) and its 16 bytes, wdVCBPtr nought.
 */

#include "probe.h"

#ifndef FSDATA_OUT
#define FSDATA_OUT "\pfsdata.out"
#endif

static char *hex(char *p, const unsigned char *b, long from, long to)
{
    long i;

    for (i = from; i < to; i++)
        p = probeHex(p, b[i], 2);
    return p;
}

static unsigned char copy[256];

int main(void)
{
    unsigned char *lm = (unsigned char *)0;
    unsigned char *vcb, *q, *fcbs, *wdcbs;
    short len, i, n;
    char *p;

    probeInitToolbox();
    probeOpen(FSDATA_OUT);

    __asm__("" : "+a"(lm));
    p = probeResult;
    p = hex(p, lm, 0x308, 0x312);
    *p++ = ' ';
    p = hex(p, lm, 0x356, 0x360);
    *p++ = ' ';
    p = hex(p, lm, 0x352, 0x356);
    *p++ = ' ';
    p = hex(p, lm, 0x34E, 0x352);
    *p++ = ' ';
    p = hex(p, lm, 0x372, 0x376);
    *p++ = ' ';
    p = hex(p, lm, 0x214, 0x216);
    *p++ = ' ';
    p = hex(p, lm, 0x398, 0x39C);
    *p++ = ' ';
    p = hex(p, lm, 0x210, 0x212);
    *p = '\0';
    probe("lowmem", "", probeResult);

    vcb = *(unsigned char **)(lm + 0x352);
    for (i = 0; i < 178; i++)
        copy[i] = vcb[i];
    /* qLink, vcbLsMod (the disk's date of writing, a new one each
       recording), and the pointers: vcbMAdr, vcbBufAdr, vcbCtlBuf. */
    for (i = 0; i < 4; i++)
        copy[i] = 0;
    for (i = 14; i < 18; i++)
        copy[i] = 0;
    for (i = 80; i < 88; i++)
        copy[i] = 0;
    for (i = 168; i < 172; i++)
        copy[i] = 0;
    *hex(probeResult, copy, 0, 178) = '\0';
    probe("vcb", "", probeResult);

    q = *(unsigned char **)(lm + 0x308 + 2);
    for (n = 1; q && n < 8; n++) {
        p = hex(probeResult, q - 4, 0, 4);
        *p++ = ' ';
        *hex(p, q, 4, 16) = '\0';
        probeNumber(probeArgs, n);
        probe("drive", probeArgs, probeResult);
        q = *(unsigned char **)q;
    }

    fcbs = *(unsigned char **)(lm + 0x34E);
    len = *(short *)fcbs;
    p = probeNumber(probeResult, len);
    for (i = 2; i + 94 <= len; i += 94) {
        if (*(long *)(fcbs + i) == 0)
            continue;
        for (n = 0; n < 94; n++)
            copy[n] = fcbs[i + n];
        for (n = 20; n < 24; n++)
            copy[n] = 0; /* fcbVPtr */
        for (n = 24; n < 28; n++)
            copy[n] = 0; /* fcbBfAdr */
        *p++ = ' ';
        p = probeNumber(p, i);
        *p++ = ':';
        p = hex(p, copy, 0, 94);
    }
    *p = '\0';
    probe("fcbs", "", probeResult);

    wdcbs = *(unsigned char **)(lm + 0x372);
    len = *(short *)wdcbs;
    p = probeNumber(probeResult, len);
    for (i = 2; i + 16 <= len; i += 16) {
        if (*(long *)(wdcbs + i) == 0)
            continue;
        for (n = 0; n < 16; n++)
            copy[n] = wdcbs[i + n];
        for (n = 0; n < 4; n++)
            copy[n] = 0; /* wdVCBPtr */
        *p++ = ' ';
        p = probeHex(p, 0x8000 + i, 4);
        *p++ = ':';
        p = hex(p, copy, 0, 16);
    }
    *p = '\0';
    probe("wdcbs", "", probeResult);

    probeEnd();
    return 0;
}
