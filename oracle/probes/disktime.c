/*
 * How long the boot disk's driver takes to read: `_Read` with ioRefNum the
 * driver's and ioVRefNum the drive (as `drvread`), each read timed in
 * ticks. `disktimehd` is the same from the SCSI hard disk.
 *
 * * `read` args the block (512 bytes) and how many: the result and the
 *   ticks it took. In this order: the first read since the boot, the same
 *   again, the next block, runs from block 0 of 12, 24, 48 and 96 blocks,
 *   single blocks far apart (a seek each), a run of 48 from each of the
 *   floppy's speed zones, and three runs of 96 again.
 */

#include "probe.h"

#ifndef DISKTIME_OUT
#define DISKTIME_OUT "\pdisktime.out"
#endif

static unsigned char buffer[96 * 512];
static short refNum, drive;

static void readCase(long block, long count)
{
    ParamBlockRec pb;
    long t;
    OSErr err;
    char *p;

    pb.ioParam.ioCompletion = 0;
    pb.ioParam.ioRefNum = refNum;
    pb.ioParam.ioVRefNum = drive;
    pb.ioParam.ioBuffer = (Ptr)buffer;
    pb.ioParam.ioReqCount = count * 512;
    pb.ioParam.ioPosMode = fsFromStart;
    pb.ioParam.ioPosOffset = block * 512;
    t = TickCount();
    err = PBReadSync(&pb);
    t = TickCount() - t;
    p = probeNumber(probeArgs, block);
    *p++ = ' ';
    probeNumber(p, count);
    p = probeNumber(probeResult, err);
    *p++ = ' ';
    probeNumber(p, t);
    probe("read", probeArgs, probeResult);
}

int main(void)
{
    char *vcb;
    static const long zones[] = {0, 400, 700, 1000, 1300, 1550};
    int i;

    probeInitToolbox();
    probeOpen(DISKTIME_OUT);
    vcb = *(char **)0x358;              /* VCBQHdr.qHead */
    drive = *(short *)(vcb + 72);       /* vcbDrvNum */
    refNum = *(short *)(vcb + 74);      /* vcbDRefNum */

    readCase(100, 1);
    readCase(100, 1);
    readCase(101, 1);
    readCase(0, 12);
    readCase(0, 24);
    readCase(0, 48);
    readCase(0, 96);
    readCase(0, 1);
    readCase(1590, 1);
    readCase(0, 1);
    readCase(800, 1);
    readCase(801, 1);
    readCase(0, 1);
    for (i = 0; i < (int)(sizeof zones / sizeof zones[0]); i++)
        readCase(zones[i], 48);
    readCase(0, 96);
    readCase(0, 96);
    readCase(500, 96);
    probeEnd();
    return 0;
}
