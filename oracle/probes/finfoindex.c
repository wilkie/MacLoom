/*
 * GetFileInfo by index in a folder of files and folders interleaved:
 * "FI Index" holds "a" (folder), "b" (file), "c" (folder), "d" (file),
 * "e" (folder). The block is 108 bytes of $EE, the call's fields set.
 *
 * * `hindex` args the index (1 to 4): PBHGetFInfo ($A20C) with the
 *   folder's ioDirID -- the result, the name, ioFlAttrib (hex), and the
 *   bytes 80 to 107 (hex), whether written.
 * * `wdindex` args the index: PBGetFInfo ($A00C) with a working directory
 *   on the folder as ioVRefNum, as `hindex`.
 * * `hcat` args the index: PBGetCatInfo by the same index, for the order:
 *   the result and the name.
 */

#include "probe.h"

static unsigned char name[64];
static unsigned char block[108];

static void blank(void)
{
    short i;

    for (i = 0; i < 108; i++)
        block[i] = 0xEE;
    for (i = 0; i < 24; i++)
        block[i] = 0;
    for (i = 0; i < 64; i++)
        name[i] = 0;
}

static void make(const char *s, long folder, int dir)
{
    HParamBlockRec h;
    unsigned char n[8];
    short i, len = 0;

    while (s[len])
        len++;
    n[0] = len;
    for (i = 0; i < len; i++)
        n[i + 1] = s[i];
    for (i = 0; i < (short)sizeof h; i++)
        ((char *)&h)[i] = 0;
    h.fileParam.ioNamePtr = n;
    h.fileParam.ioDirID = folder;
    if (dir)
        PBDirCreateSync(&h);
    else
        PBHCreateSync(&h);
}

static void show(const char *fn, short index, OSErr err, int full)
{
    char *p = probeResult;
    short i;

    p = probeNumber(p, err);
    *p++ = ' ';
    for (i = 1; i <= name[0] && i < 32; i++)
        *p++ = name[i];
    if (full) {
        *p++ = ' ';
        p = probeHex(p, block[30], 2);
        *p++ = ' ';
        for (i = 80; i < 108; i++)
            p = probeHex(p, block[i], 2);
    }
    *p = '\0';
    probeNumber(probeArgs, index);
    probe(fn, probeArgs, probeResult);
}

int main(void)
{
    HParamBlockRec h;
    WDPBRec wd;
    long folder;
    short index, vref;
    OSErr err;

    probeInitToolbox();
    probeOpen("\pfinfoindex.out");

    for (index = 0; index < (short)sizeof h; index++)
        ((char *)&h)[index] = 0;
    h.fileParam.ioNamePtr = (StringPtr)"\pFI Index";
    PBDirCreateSync(&h);
    folder = h.fileParam.ioDirID;
    make("a", folder, 1);
    make("b", folder, 0);
    make("c", folder, 1);
    make("d", folder, 0);
    make("e", folder, 1);

    for (index = 0; index < (short)sizeof wd; index++)
        ((char *)&wd)[index] = 0;
    wd.ioWDDirID = folder;
    wd.ioWDProcID = 'PRBE';
    PBOpenWDSync(&wd);
    vref = wd.ioVRefNum;

    for (index = 1; index <= 4; index++) {
        blank();
        ((HParamBlockRec *)block)->fileParam.ioNamePtr = name;
        ((HParamBlockRec *)block)->fileParam.ioFDirIndex = index;
        ((HParamBlockRec *)block)->fileParam.ioDirID = folder;
        err = PBHGetFInfoSync((HParmBlkPtr)block);
        show("hindex", index, err, 1);
    }
    for (index = 1; index <= 4; index++) {
        blank();
        ((ParamBlockRec *)block)->fileParam.ioNamePtr = name;
        ((ParamBlockRec *)block)->fileParam.ioVRefNum = vref;
        ((ParamBlockRec *)block)->fileParam.ioFDirIndex = index;
        err = PBGetFInfoSync((ParmBlkPtr)block);
        show("wdindex", index, err, 1);
    }
    for (index = 1; index <= 6; index++) {
        blank();
        ((CInfoPBRec *)block)->hFileInfo.ioNamePtr = name;
        ((CInfoPBRec *)block)->hFileInfo.ioFDirIndex = index;
        ((CInfoPBRec *)block)->hFileInfo.ioDirID = folder;
        err = PBGetCatInfoSync((CInfoPBPtr)block);
        show("hcat", index, err, 0);
    }
    probeEnd();
    return 0;
}
