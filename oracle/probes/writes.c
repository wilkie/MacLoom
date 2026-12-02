/*
 * The File Manager writing to the boot volume: files created, written,
 * grown and shrunk, their forks' lengths as the catalog then has them --
 * the physical lengths the File Manager allocates -- renamed, deleted, a
 * folder made; and the errors on the way. All by parameter block, in the
 * default directory (the System Folder's working directory).
 *
 * * `op:<step>`: a call's result, and what it gives back (a refnum, a
 *   count, a mark, an ID), comma-separated.
 * * `info:<step>`: PBGetCatInfo of the file (or folder) afterwards: result,
 *   then the block from ioFRefNum (24) to 108 in hex -- its dates (72 to
 *   84) nought, the host's time -- and the volume's file count, folder count
 *   and free blocks.
 */

#include "probe.h"

static unsigned char data[1200];
static Str255 name;

static char *num(char *p, long n, char sep)
{
    p = probeNumber(p, n);
    *p++ = sep;
    return p;
}

static void clear(void *pb, short size)
{
    short i;

    for (i = 0; i < size; i++)
        ((char *)pb)[i] = 0;
}

static void op(const char *step, OSErr err, long a, long b)
{
    char *p = num(probeResult, err, ',');
    p = num(p, a, ',');
    probeNumber(p, b);
    probe("op", step, probeResult);
}

static void info(const char *step, const char *filename, long dir)
{
    CInfoPBRec pb;
    HParamBlockRec vol;
    OSErr err;
    char *p;
    short i;

    clear(&pb, sizeof pb);
    for (i = 0; filename[i]; i++)
        name[i + 1] = filename[i];
    name[0] = i;
    pb.hFileInfo.ioNamePtr = name;
    pb.hFileInfo.ioDirID = dir;
    err = PBGetCatInfoSync(&pb);
    for (i = 72; i < 84; i++)
        ((unsigned char *)&pb)[i] = 0;
    p = num(probeResult, err, ' ');
    for (i = 24; i < 108; i++)
        p = probeHex(p, ((unsigned char *)&pb)[i], 2);

    clear(&vol, sizeof vol);
    vol.volumeParam.ioVolIndex = 1;
    PBHGetVInfoSync(&vol);
    *p++ = ' ';
    p = num(p, vol.volumeParam.ioVFilCnt, ',');
    p = num(p, vol.volumeParam.ioVDirCnt, ',');
    probeNumber(p, vol.volumeParam.ioVFrBlk);
    probe("info", step, probeResult);
}

static OSErr create(const char *filename, long dir)
{
    HParamBlockRec pb;
    short i;

    clear(&pb, sizeof pb);
    for (i = 0; filename[i]; i++)
        name[i + 1] = filename[i];
    name[0] = i;
    pb.fileParam.ioNamePtr = name;
    pb.fileParam.ioDirID = dir;
    return PBHCreateSync(&pb);
}

static OSErr open_it(const char *filename, char perm, Boolean rsrc, short *refnum)
{
    ParamBlockRec pb;
    OSErr err;
    short i;

    clear(&pb, sizeof pb);
    for (i = 0; filename[i]; i++)
        name[i + 1] = filename[i];
    name[0] = i;
    pb.ioParam.ioNamePtr = name;
    pb.ioParam.ioPermssn = perm;
    err = rsrc ? PBOpenRFSync(&pb) : PBOpenSync(&pb);
    *refnum = pb.ioParam.ioRefNum;
    return err;
}

static void write_at(const char *step, short refnum, long count, short mode, long offset)
{
    ParamBlockRec pb;
    OSErr err;

    clear(&pb, sizeof pb);
    pb.ioParam.ioRefNum = refnum;
    pb.ioParam.ioBuffer = (Ptr)data;
    pb.ioParam.ioReqCount = count;
    pb.ioParam.ioPosMode = mode;
    pb.ioParam.ioPosOffset = offset;
    err = PBWriteSync(&pb);
    op(step, err, pb.ioParam.ioActCount, pb.ioParam.ioPosOffset);
}

static void set_eof(const char *step, short refnum, long length)
{
    ParamBlockRec pb;
    OSErr err;

    clear(&pb, sizeof pb);
    pb.ioParam.ioRefNum = refnum;
    pb.ioParam.ioMisc = (Ptr)length;
    err = PBSetEOFSync(&pb);
    op(step, err, length, 0);
}

static void close_it(const char *step, short refnum)
{
    ParamBlockRec pb;

    clear(&pb, sizeof pb);
    pb.ioParam.ioRefNum = refnum;
    op(step, PBCloseSync(&pb), 0, 0);
}

int main(void)
{
    ParamBlockRec pb;
    HParamBlockRec hpb;
    short ref, ref2, i;
    long folder;
    OSErr err;

    probeInitToolbox();
    probeOpen("\pwrites.out");

    for (i = 0; i < (short)sizeof data; i++)
        data[i] = 'A' + i % 26;

    info("before", "Probe", 0);

    op("create", create("Written", 0), 0, 0);
    op("createagain", create("Written", 0), 0, 0);
    info("created", "Written", 0);

    err = open_it("Written", fsRdWrPerm, false, &ref);
    op("open", err, ref > 0, 0);
    write_at("write100", ref, 100, fsAtMark, 0);
    info("after100", "Written", 0);
    write_at("write600", ref, 600, fsAtMark, 0);
    write_at("overwrite", ref, 10, fsFromStart, 50);
    write_at("frommark", ref, 20, fsFromMark, 5);
    write_at("fromeof", ref, 30, fsFromLEOF, 0);
    info("after730", "Written", 0);
    set_eof("grow", ref, 3000);
    info("grown", "Written", 0);
    set_eof("shrink", ref, 40);
    info("shrunk", "Written", 0);

    err = open_it("Written", fsRdPerm, false, &ref2);
    op("openread", err, ref2 > 0, 0);
    write_at("writereadonly", ref2, 4, fsFromStart, 0);
    close_it("closeread", ref2);

    clear(&pb, sizeof pb);
    pb.ioParam.ioNamePtr = (StringPtr)"\pWritten";
    op("deleteopen", PBDeleteSync(&pb), 0, 0);
    close_it("close", ref);

    err = open_it("Written", fsRdWrPerm, true, &ref);
    op("openrf", err, ref > 0, 0);
    write_at("writerf", ref, 256, fsAtMark, 0);
    close_it("closerf", ref);
    info("withrf", "Written", 0);

    clear(&pb, sizeof pb);
    pb.ioParam.ioNamePtr = (StringPtr)"\pWritten";
    pb.ioParam.ioMisc = (Ptr)"\pRenamed";
    op("rename", PBRenameSync(&pb), 0, 0);
    info("renamed", "Renamed", 0);
    info("oldname", "Written", 0);

    clear(&pb, sizeof pb);
    pb.ioParam.ioNamePtr = (StringPtr)"\pRenamed";
    op("delete", PBDeleteSync(&pb), 0, 0);
    info("deleted", "Renamed", 0);
    clear(&pb, sizeof pb);
    pb.ioParam.ioNamePtr = (StringPtr)"\pRenamed";
    op("deleteagain", PBDeleteSync(&pb), 0, 0);

    clear(&hpb, sizeof hpb);
    hpb.fileParam.ioNamePtr = (StringPtr)"\pNew Folder";
    hpb.fileParam.ioDirID = 0;
    err = PBDirCreateSync(&hpb);
    folder = hpb.fileParam.ioDirID;
    op("dircreate", err, folder, 0);
    info("folder", "New Folder", 0);
    op("createinside", create("Inside", folder), 0, 0);
    info("inside", "Inside", folder);

    clear(&pb, sizeof pb);
    op("flushvol", PBFlushVolSync(&pb), 0, 0);

    probeEnd();
    return 0;
}
