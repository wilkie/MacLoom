/*
 * GetFileInfo with ioFDirIndex at 0 or below: the name looked up, a
 * folder's as a file's? "FN Neg" holds "f" (a file) and "g" (a folder).
 * The block is 108 bytes of $EE, the call's fields set.
 *
 * Each record's args are the call, the index and the name given (a dash
 * for none); its result is the result, the name in the block after,
 * ioFlAttrib and ioFlNum/ioDirID (hex).
 *
 * * `h` PBHGetFInfo ($A20C), ioDirID the volume's root (2) or "FN Neg".
 * * `p` PBGetFInfo ($A00C), ioVRefNum 0: the default, the volume's root.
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

static void set(const char *s)
{
    short len = 0;

    while (s[len])
        len++;
    name[0] = len;
    for (len = 0; s[len]; len++)
        name[len + 1] = s[len];
}

static long make(const char *s, long folder, int dir)
{
    HParamBlockRec h;
    unsigned char n[16];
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
    return h.fileParam.ioDirID;
}

static void show(const char *fn, short index, const char *given, OSErr err)
{
    char *p = probeResult;
    char *a = probeArgs;
    short i;

    p = probeNumber(p, err);
    *p++ = ' ';
    for (i = 1; i <= name[0] && i < 32; i++)
        *p++ = name[i];
    *p++ = ' ';
    p = probeHex(p, block[30], 2);
    *p++ = ' ';
    for (i = 48; i < 52; i++)
        p = probeHex(p, block[i], 2);
    *p = '\0';
    a = probeNumber(a, index);
    *a++ = ' ';
    while (*given)
        *a++ = *given++;
    *a = '\0';
    probe(fn, probeArgs, probeResult);
}

static void h(short index, const char *given, long dir)
{
    OSErr err;

    blank();
    if (given[0] != '-')
        set(given);
    ((HParamBlockRec *)block)->fileParam.ioNamePtr = name;
    ((HParamBlockRec *)block)->fileParam.ioFDirIndex = index;
    ((HParamBlockRec *)block)->fileParam.ioDirID = dir;
    err = PBHGetFInfoSync((HParmBlkPtr)block);
    show("h", index, given, err);
}

static void p(short index, const char *given)
{
    OSErr err;

    blank();
    if (given[0] != '-')
        set(given);
    ((ParamBlockRec *)block)->fileParam.ioNamePtr = name;
    ((ParamBlockRec *)block)->fileParam.ioVRefNum = 0;
    ((ParamBlockRec *)block)->fileParam.ioFDirIndex = index;
    err = PBGetFInfoSync((ParmBlkPtr)block);
    show("p", index, given, err);
}

int main(void)
{
    long folder;

    probeInitToolbox();
    probeOpen("\pfinfoneg.out");

    folder = make("FN Neg", 2, 1);
    make("f", folder, 0);
    make("g", folder, 1);

    h(0, "FN Neg", 2);
    h(-1, "FN Neg", 2);
    h(-1, "f", folder);
    h(-1, "g", folder);
    h(-1, "-", folder);
    h(-1, "-", 2);
    h(-2, "f", folder);
    h(0, "g", folder);
    p(0, "FN Neg");
    p(-1, "FN Neg");
    p(-1, "-");
    p(-1, "FN Neg:f");
    probeEnd();
    return 0;
}
