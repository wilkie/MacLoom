/*
 * PBSetCatInfo (HFSDispatch 10) on the boot volume, by name in the default
 * directory: a file's Finder info, dates and extended info set, a folder's
 * the same, and the errors -- a name not there, a folder by its ID and no
 * name, a file with ioFDirIndex set. Everything else in the block is set
 * to garbage, to see what is read.
 *
 * * `set:<step>`: the call's result, then the block from 24 to 108 after
 *   it (hex).
 * * `info:<step>`: PBGetCatInfo afterwards: result, the block from 24 to
 *   108 (hex).
 * * `tail` args `folder` or `file`: PBGetCatInfo of each, its block filled
 *   with $A5 first: bytes 96 to 112 after (hex) -- whether it writes past
 *   a DirInfo's 104 bytes, or a file's 108.
 */

#include "probe.h"

static Str255 name;

static void clear(void *pb, short size)
{
    short i;

    for (i = 0; i < size; i++)
        ((unsigned char *)pb)[i] = 0;
}

static void setname(const char *s)
{
    short i;

    for (i = 0; s[i]; i++)
        name[i + 1] = s[i];
    name[0] = i;
}

static void dump(const char *fn, const char *step, OSErr err, CInfoPBRec *pb)
{
    char *p = probeNumber(probeResult, err);
    short i;

    *p++ = ' ';
    for (i = 24; i < 108; i++)
        p = probeHex(p, ((unsigned char *)pb)[i], 2);
    *p = '\0';
    probe(fn, step, probeResult);
}

static void info(const char *step, const char *s, long dir)
{
    CInfoPBRec pb;

    clear(&pb, sizeof pb);
    setname(s);
    pb.hFileInfo.ioNamePtr = name;
    pb.hFileInfo.ioDirID = dir;
    dump("info", step, PBGetCatInfoSync(&pb), &pb);
}

/* The block filled: garbage, then the fields set. */
static void fillblock(CInfoPBRec *pb, const char *s, long dir, short index)
{
    short i;

    for (i = 24; i < 108; i++)
        ((unsigned char *)pb)[i] = 0xA0 + (i & 15);
    clear(pb, 24);
    setname(s);
    pb->hFileInfo.ioNamePtr = s ? name : 0;
    pb->hFileInfo.ioVRefNum = 0;
    pb->hFileInfo.ioFDirIndex = index;
    pb->hFileInfo.ioDirID = dir;
    for (i = 32; i < 48; i++)
        ((unsigned char *)pb)[i] = 0x10 + i;
    pb->hFileInfo.ioFlCrDat = 0x11111111;
    pb->hFileInfo.ioFlMdDat = 0x22222222;
    pb->hFileInfo.ioFlBkDat = 0x33333333;
    for (i = 84; i < 100; i++)
        ((unsigned char *)pb)[i] = 0x40 + i;
}

int main(void)
{
    CInfoPBRec pb;
    HParamBlockRec h;
    OSErr err;
    long folder;

    probeInitToolbox();
    probeOpen("\psetcat.out");

    clear(&h, sizeof h);
    h.fileParam.ioNamePtr = (StringPtr)"\pCat File";
    PBHCreateSync(&h);
    clear(&h, sizeof h);
    h.fileParam.ioNamePtr = (StringPtr)"\pCat Folder";
    PBDirCreateSync(&h);
    folder = h.fileParam.ioDirID;

    fillblock(&pb, "Cat File", 0, 0);
    err = PBSetCatInfoSync(&pb);
    dump("set", "file", err, &pb);
    info("file", "Cat File", 0);

    fillblock(&pb, "Cat Folder", 0, 0);
    err = PBSetCatInfoSync(&pb);
    dump("set", "folder", err, &pb);
    info("folder", "Cat Folder", 0);

    fillblock(&pb, "Nothing", 0, 0);
    err = PBSetCatInfoSync(&pb);
    dump("set", "missing", err, &pb);

    fillblock(&pb, "", folder, 0);
    err = PBSetCatInfoSync(&pb);
    dump("set", "byid", err, &pb);

    fillblock(&pb, "Cat File", 0, 1);
    pb.hFileInfo.ioFlCrDat = 0x44444444;
    err = PBSetCatInfoSync(&pb);
    dump("set", "indexed", err, &pb);
    info("indexed", "Cat File", 0);

    fillblock(&pb, "Cat File", 0, -1);
    pb.hFileInfo.ioFlCrDat = 0x55555555;
    err = PBSetCatInfoSync(&pb);
    dump("set", "negative", err, &pb);
    info("negative", "Cat File", 0);

    {
        static unsigned char big[128];
        static const char *names[] = { "Cat Folder", "Cat File" };
        static const char *steps[] = { "folder", "file" };
        short k, i;
        char *p;
        OSErr e;

        for (k = 0; k < 2; k++) {
            for (i = 0; i < 128; i++)
                big[i] = 0xA5;
            setname(names[k]);
            ((CInfoPBRec *)big)->hFileInfo.ioCompletion = 0;
            ((CInfoPBRec *)big)->hFileInfo.ioNamePtr = name;
            ((CInfoPBRec *)big)->hFileInfo.ioVRefNum = 0;
            ((CInfoPBRec *)big)->hFileInfo.ioFDirIndex = 0;
            ((CInfoPBRec *)big)->hFileInfo.ioDirID = 0;
            e = PBGetCatInfoSync((CInfoPBRec *)big);
            p = probeNumber(probeResult, e);
            *p++ = ' ';
            for (i = 96; i < 112; i++)
                p = probeHex(p, big[i], 2);
            *p = '\0';
            probe("tail", steps[k], probeResult);
        }
    }

    clear(&h, sizeof h);
    h.fileParam.ioNamePtr = (StringPtr)"\pCat File";
    PBHDeleteSync(&h);
    clear(&h, sizeof h);
    h.fileParam.ioNamePtr = (StringPtr)"\pCat Folder";
    PBHDeleteSync(&h);
    clear(&h, sizeof h);
    PBFlushVolSync((ParmBlkPtr)&h);
    probeEnd();
    return 0;
}
