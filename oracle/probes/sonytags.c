/*
 * The floppy driver's tags, as Animation Toolkit's copy protection reads
 * them: Control csCode 8 (SetTagBuffer) with a buffer, a Read of block 33
 * from drive 1, Control csCode 8 with nil.
 *
 * * `tags` args the step: the result; then, after the read, the tag
 *   buffer's 12 bytes and `BufTgFNum` ($02FC)'s 12, in hex, and the
 *   read's count.
 *   - `set`: Control 8, the buffer; `read`: the Read, 512 bytes at
 *     16896; `clear`: Control 8, nil; `again`: the Read once more, the
 *     buffer refilled with $AA first (not to be written now);
 *   - `ctl5`, `ctl9`, `ctl99`: Control csCodes 5, 9, 99, csParam nought.
 */

#include "probe.h"
#include <string.h>

static unsigned char tags[12];
static unsigned char block[512];

static void control(const char *name, short code, long param)
{
    CntrlParam pb;
    OSErr err;

    memset(&pb, 0, sizeof pb);
    pb.ioCRefNum = -5;
    pb.ioVRefNum = 1;
    pb.csCode = code;
    *(long *)pb.csParam = param;
    err = PBControlSync((ParmBlkPtr)&pb);
    probeNumber(probeResult, err);
    probe("tags", name, probeResult);
}

static void readblock(const char *name)
{
    ParamBlockRec pb;
    OSErr err;
    char *p;
    int i;

    memset(&pb, 0, sizeof pb);
    pb.ioParam.ioRefNum = -5;
    pb.ioParam.ioVRefNum = 1;
    pb.ioParam.ioBuffer = (Ptr)block;
    pb.ioParam.ioReqCount = 512;
    pb.ioParam.ioPosMode = fsFromStart;
    pb.ioParam.ioPosOffset = 16896;
    err = PBReadSync(&pb);
    p = probeNumber(probeResult, err);
    *p++ = ' ';
    for (i = 0; i < 12; i++)
        p = probeHex(p, tags[i], 2);
    *p++ = ' ';
    for (i = 0; i < 12; i++)
        p = probeHex(p, ((unsigned char *)0x02FC)[i], 2);
    *p++ = ' ';
    probeNumber(p, pb.ioParam.ioActCount);
    probe("tags", name, probeResult);
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\psonytags.out");
    memset(tags, 0xAA, sizeof tags);
    memset((void *)0x02FC, 0x55, 12);
    control("set", 8, (long)tags);
    readblock("read");
    control("clear", 8, 0);
    memset(tags, 0xAA, sizeof tags);
    readblock("again");
    control("ctl5", 5, 0);
    control("ctl9", 9, 0);
    control("ctl99", 99, 0);
    probeEnd();
    return 0;
}
