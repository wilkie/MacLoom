/*
 * The boot volume's own blocks read through its driver: `_Read` with
 * ioRefNum the driver's (the VCB's `vcbDRefNum`) and ioVRefNum the drive
 * (`vcbDrvNum`), as 1st Aid HFS reads the boot blocks and the master
 * directory blocks. `drvreadhd` is the same from the SCSI hard disk.
 *
 * * `drive` args `refnum` or `drive`: the driver's reference number and
 *   the drive's number.
 * * `read` args the position (fsFromStart) and count: the result, the
 *   actual count, the position after (`ioPosOffset`), and the data's
 *   first 8 bytes and a sum of all of them (hex), a $5A-filled buffer
 *   before. At 0, 1024 (the master directory block), the alternate one
 *   (the volume's size, from the MDB, less 1024), the last block, a
 *   block past the end, 100 bytes, and 512 at 100.
 * * `mdb` args the offset in the master directory block, by 32: its bytes
 *   as the driver reads them (hex), after the boot has written it.
 */

#include "probe.h"

#ifndef DRVREAD_OUT
#define DRVREAD_OUT "\pdrvread.out"
#endif

static unsigned char buffer[1024];
static short refNum, drive;

static void readCase(long pos, long count)
{
    ParamBlockRec pb;
    char *p;
    unsigned long sum = 0;
    int i;

    for (i = 0; i < (int)sizeof buffer; i++)
        buffer[i] = 0x5A;
    pb.ioParam.ioCompletion = 0;
    pb.ioParam.ioRefNum = refNum;
    pb.ioParam.ioVRefNum = drive;
    pb.ioParam.ioBuffer = (Ptr)buffer;
    pb.ioParam.ioReqCount = count;
    pb.ioParam.ioPosMode = fsFromStart;
    pb.ioParam.ioPosOffset = pos;
    pb.ioParam.ioActCount = -7;
    PBReadSync(&pb);
    for (i = 0; i < (int)sizeof buffer; i++)
        sum += buffer[i];
    p = probeNumber(probeArgs, pos);
    *p++ = ' ';
    p = probeNumber(p, count);
    *p = '\0';
    p = probeNumber(probeResult, pb.ioParam.ioResult);
    *p++ = ' ';
    p = probeNumber(p, pb.ioParam.ioActCount);
    *p++ = ' ';
    p = probeNumber(p, pb.ioParam.ioPosOffset);
    *p++ = ' ';
    for (i = 0; i < 8; i++)
        p = probeHex(p, buffer[i], 2);
    *p++ = ' ';
    p = probeHex(p, sum, 8);
    *p = '\0';
    probe("read", probeArgs, probeResult);
}

int main(void)
{
    char *vcb;
    long size, blocks;

    probeInitToolbox();
    probeOpen(DRVREAD_OUT);
    vcb = *(char **)0x358;              /* VCBQHdr.qHead */
    drive = *(short *)(vcb + 72);       /* vcbDrvNum */
    refNum = *(short *)(vcb + 74);      /* vcbDRefNum */
    probeNumber(probeResult, refNum);
    probe("drive", "refnum", probeResult);
    probeNumber(probeResult, drive);
    probe("drive", "drive", probeResult);
    /* drNmAlBlks * drAlBlkSiz + drAlBlSt * 512 + 1024: the volume. */
    blocks = (long)*(unsigned short *)(vcb + 26) * *(long *)(vcb + 28);
    size = blocks + (long)*(unsigned short *)(vcb + 36) * 512 + 1024;
    readCase(0, 512);
    readCase(1024, 512);
    readCase(size - 1024, 512);
    readCase(size - 512, 512);
    readCase(size, 512);
    readCase(size - 512, 1024);
    readCase(0, 100);
    readCase(100, 512);
    readCase(1024, 512);
    {
        int at, i;
        char *p;

        for (at = 0; at < 512; at += 32) {
            p = probeNumber(probeArgs, at);
            *p = '\0';
            p = probeResult;
            for (i = 0; i < 32; i++)
                p = probeHex(p, buffer[at + i], 2);
            *p = '\0';
            probe("mdb", probeArgs, probeResult);
        }
    }
    probeEnd();
    return 0;
}
