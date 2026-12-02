/*
 * The File Manager's view of the boot volume, as a program starting up has
 * it: its default volume, the volume's description, the working
 * directories, the catalog folder by folder, a file opened and read, and
 * the errors for what is not there. All by parameter block.
 *
 * * `getvol`: PBGetVol: result, ioVRefNum, ioNamePtr's name.
 * * `vinfo:<case>`: PBHGetVInfo -- `default` (ioVRefNum 0), `index1`
 *   (ioVolIndex 1), `byref` (the default's ioVRefNum), `drive1` (1),
 *   `bad` (7): result, name, then the block from ioVRefNum (22) to its end
 *   (122) in hex, ioVLsMod nought (the disk is written afresh each
 *   recording).
 * * `wdinfo`: PBGetWDInfo of the default: result, ioVRefNum, ioWDProcID,
 *   ioWDVRefNum, ioWDDirID, name.
 * * `cat:<dir>:<index>`: PBGetCatInfo by index in a folder (the root, 2,
 *   and the System Folder), to the first error; -1 the folder itself:
 *   result, name, then the block from ioFRefNum (24) to 108 in hex, a
 *   folder's ioDrMdDat nought (the boot writes into the System Folder at
 *   the host's time).
 * * `named:<case>`: PBGetCatInfo by name (index 0), a name or a path.
 * * `read:<step>`: System's data fork opened (PBOpen, in its folder's
 *   working directory), GetEOF, Read, SetFPos, GetFPos, past the end,
 *   Close; and its resource fork's EOF (PBOpenRF).
 */

#include "probe.h"

static char *num(char *p, long n, char sep)
{
    p = probeNumber(p, n);
    *p++ = sep;
    return p;
}

static char *pname(char *p, const unsigned char *s)
{
    short i;

    for (i = 1; i <= s[0]; i++)
        *p++ = s[i];
    return p;
}

static char *hex(char *p, const unsigned char *b, short from, short to)
{
    short i;

    for (i = from; i < to; i++)
        p = probeHex(p, b[i], 2);
    return p;
}

static Str255 name;

static void vinfo(const char *which, short vref, short index)
{
    HParamBlockRec pb;
    char *p;
    short i;

    for (i = 0; i < (short)sizeof pb; i++)
        ((char *)&pb)[i] = 0;
    name[0] = 0;
    pb.volumeParam.ioNamePtr = name;
    pb.volumeParam.ioVRefNum = vref;
    pb.volumeParam.ioVolIndex = index;
    p = num(probeResult, PBHGetVInfoSync(&pb), ' ');
    /* ioVLsMod: the disk's date of writing, a new one each recording. */
    for (i = 34; i < 38; i++)
        ((unsigned char *)&pb)[i] = 0;
    p = pname(p, name);
    *p++ = ' ';
    p = hex(p, (unsigned char *)&pb, 22, 122);
    *p = '\0';
    p = probeArgs;
    *p++ = 'v'; *p++ = 'i'; *p++ = 'n'; *p++ = 'f'; *p++ = 'o'; *p++ = ':';
    while (*which)
        *p++ = *which++;
    *p = '\0';
    probe("vinfo", probeArgs, probeResult);
}

static short cat(const char *label, short vref, long dir, short index, const unsigned char *named, long *id)
{
    CInfoPBRec pb;
    OSErr err;
    char *p;
    short i;

    for (i = 0; i < (short)sizeof pb; i++)
        ((char *)&pb)[i] = 0;
    if (named) {
        for (i = 0; i <= named[0]; i++)
            name[i] = named[i];
    } else {
        name[0] = 0;
    }
    pb.hFileInfo.ioNamePtr = name;
    pb.hFileInfo.ioVRefNum = vref;
    pb.hFileInfo.ioDirID = dir;
    pb.hFileInfo.ioFDirIndex = index;
    err = PBGetCatInfoSync(&pb);
    /* A folder's ioDrMdDat: the boot writes into the System Folder, at the
       host's time. */
    if (pb.hFileInfo.ioFlAttrib & 0x10)
        for (i = 76; i < 80; i++)
            ((unsigned char *)&pb)[i] = 0;
    p = num(probeResult, err, ' ');
    p = pname(p, name);
    *p++ = ' ';
    p = hex(p, (unsigned char *)&pb, 24, 108);
    *p = '\0';
    probe("cat", label, probeResult);
    if (id)
        *id = (pb.hFileInfo.ioFlAttrib & 0x10) ? pb.dirInfo.ioDrDirID : 0;
    return err;
}

int main(void)
{
    ParamBlockRec pb;
    WDPBRec wd;
    short vref, sys_wd, err, refnum, i, index;
    long dir, folder;
    static unsigned char buffer[32];
    static char label[32];
    char *p;

    probeInitToolbox();
    probeOpen("\pfiles.out");

    for (i = 0; i < (short)sizeof pb; i++)
        ((char *)&pb)[i] = 0;
    name[0] = 0;
    pb.volumeParam.ioNamePtr = name;
    err = PBGetVolSync(&pb);
    sys_wd = pb.volumeParam.ioVRefNum;
    p = num(probeResult, err, ',');
    p = num(p, sys_wd, ',');
    *pname(p, name) = '\0';
    probe("getvol", "", probeResult);

    vinfo("default", 0, 0);
    vinfo("index1", 0, 1);
    vinfo("byref", sys_wd, 0);
    vinfo("drive1", 1, 0);
    vinfo("bad", 7, 0);

    for (i = 0; i < (short)sizeof wd; i++)
        ((char *)&wd)[i] = 0;
    name[0] = 0;
    wd.ioNamePtr = name;
    wd.ioVRefNum = sys_wd;
    err = PBGetWDInfoSync(&wd);
    p = num(probeResult, err, ',');
    p = num(p, wd.ioVRefNum, ',');
    p = num(p, wd.ioWDProcID, ',');
    p = num(p, wd.ioWDVRefNum, ',');
    p = num(p, wd.ioWDDirID, ',');
    *pname(p, name) = '\0';
    probe("wdinfo", "", probeResult);
    vref = wd.ioWDVRefNum;

    /* The root, then each folder in it, by index. */
    folder = 0;
    for (index = -1; index < 20; index++) {
        if (index == 0)
            continue;
        p = num(label, 2, ':');
        *num(p, index, '\0') = '\0';
        if (cat(label, vref, 2, index, 0, &dir) != 0 && index > 0)
            break;
        if (dir && index > 0)
            folder = dir;
    }
    for (index = -1; folder && index < 20; index++) {
        if (index == 0)
            continue;
        p = num(label, folder, ':');
        *num(p, index, '\0') = '\0';
        if (cat(label, vref, folder, index, 0, 0) != 0 && index > 0)
            break;
    }
    cat("named:System", sys_wd, 0, 0, (const unsigned char *)"\pSystem", 0);
    cat("named:path", vref, 0, 0, (const unsigned char *)"\pOracle:System Folder:Finder", 0);
    cat("named:folderpath", vref, 2, 0, (const unsigned char *)"\p:System Folder:System", 0);
    cat("named:missing", sys_wd, 0, 0, (const unsigned char *)"\pNo Such File", 0);
    cat("named:case", sys_wd, 0, 0, (const unsigned char *)"\pfINDER", 0);

    /* System's data fork, read. */
    for (i = 0; i < (short)sizeof pb; i++)
        ((char *)&pb)[i] = 0;
    pb.ioParam.ioNamePtr = (StringPtr)"\pSystem";
    pb.ioParam.ioVRefNum = sys_wd;
    pb.ioParam.ioPermssn = fsRdPerm;
    err = PBOpenSync(&pb);
    refnum = pb.ioParam.ioRefNum;
    p = num(probeResult, err, ',');
    *num(p, refnum > 0, '\0') = '\0';
    probe("read", "open", probeResult);

    pb.ioParam.ioRefNum = refnum;
    err = PBGetEOFSync(&pb);
    p = num(probeResult, err, ',');
    *num(p, (long)pb.ioParam.ioMisc, '\0') = '\0';
    probe("read", "eof", probeResult);

    pb.ioParam.ioBuffer = (Ptr)buffer;
    pb.ioParam.ioReqCount = 16;
    pb.ioParam.ioPosMode = fsFromStart;
    pb.ioParam.ioPosOffset = 0;
    err = PBReadSync(&pb);
    p = num(probeResult, err, ',');
    p = num(p, pb.ioParam.ioActCount, ',');
    p = num(p, pb.ioParam.ioPosOffset, ' ');
    *hex(p, buffer, 0, 16) = '\0';
    probe("read", "first16", probeResult);

    pb.ioParam.ioReqCount = 8;
    pb.ioParam.ioPosMode = fsFromMark;
    pb.ioParam.ioPosOffset = 100;
    err = PBReadSync(&pb);
    p = num(probeResult, err, ',');
    p = num(p, pb.ioParam.ioActCount, ',');
    p = num(p, pb.ioParam.ioPosOffset, ' ');
    *hex(p, buffer, 0, 8) = '\0';
    probe("read", "frommark", probeResult);

    pb.ioParam.ioPosMode = fsFromStart;
    pb.ioParam.ioPosOffset = 850;
    err = PBSetFPosSync(&pb);
    p = num(probeResult, err, ',');
    *num(p, pb.ioParam.ioPosOffset, '\0') = '\0';
    probe("read", "setfpos", probeResult);

    pb.ioParam.ioReqCount = 32;
    pb.ioParam.ioPosMode = fsAtMark;
    err = PBReadSync(&pb);
    p = num(probeResult, err, ',');
    p = num(p, pb.ioParam.ioActCount, ',');
    *num(p, pb.ioParam.ioPosOffset, '\0') = '\0';
    probe("read", "pastend", probeResult);

    err = PBGetFPosSync(&pb);
    p = num(probeResult, err, ',');
    *num(p, pb.ioParam.ioPosOffset, '\0') = '\0';
    probe("read", "getfpos", probeResult);

    pb.ioParam.ioPosMode = fsFromStart;
    pb.ioParam.ioPosOffset = 900;
    err = PBSetFPosSync(&pb);
    p = num(probeResult, err, ',');
    *num(p, pb.ioParam.ioPosOffset, '\0') = '\0';
    probe("read", "setpastend", probeResult);

    err = PBCloseSync(&pb);
    *num(probeResult, err, '\0') = '\0';
    probe("read", "close", probeResult);

    for (i = 0; i < (short)sizeof pb; i++)
        ((char *)&pb)[i] = 0;
    pb.ioParam.ioNamePtr = (StringPtr)"\pSystem";
    pb.ioParam.ioVRefNum = sys_wd;
    pb.ioParam.ioPermssn = fsRdPerm;
    err = PBOpenRFSync(&pb);
    p = num(probeResult, err, ',');
    refnum = pb.ioParam.ioRefNum;
    pb.ioParam.ioRefNum = refnum;
    PBGetEOFSync(&pb);
    *num(p, (long)pb.ioParam.ioMisc, '\0') = '\0';
    probe("read", "rsrceof", probeResult);
    PBCloseSync(&pb);

    for (i = 0; i < (short)sizeof pb; i++)
        ((char *)&pb)[i] = 0;
    pb.ioParam.ioNamePtr = (StringPtr)"\pNo Such File";
    pb.ioParam.ioVRefNum = sys_wd;
    err = PBOpenSync(&pb);
    *num(probeResult, err, '\0') = '\0';
    probe("read", "missing", probeResult);

    probeEnd();
    return 0;
}
