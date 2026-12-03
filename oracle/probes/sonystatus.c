/*
 * The floppy driver's Status, as a program asks for a drive's (Vision,
 * booted from the hard disk, asks for drive 1's): `sonystatushd` is the
 * same from the SCSI hard disk.
 *
 * * `status` args the drive and csCode: the result, then csParam's first
 *   22 bytes in hex -- for csCode 8 the DrvSts record: track, write
 *   protect, disk in place, installed, sides; the queue link, an address
 *   of the Mac's, as `/1/` where it is set and `/0/` nil; then qType,
 *   dQDrive, dQRefNum, dQFSID, twoSideFmt, needsFlush, diskErrs.
 */

#include "probe.h"
#include <string.h>

#ifndef SONYSTATUS_OUT
#define SONYSTATUS_OUT "\psonystatus.out"
#endif

static void status(short drive, short code)
{
    CntrlParam pb;
    OSErr err;
    char *p;
    int i;

    memset(&pb, 0, sizeof pb);
    pb.ioCRefNum = -5;
    pb.ioVRefNum = drive;
    pb.csCode = code;
    err = PBStatusSync((ParmBlkPtr)&pb);
    p = probeNumber(probeArgs, drive);
    *p++ = ' ';
    probeNumber(p, code);
    p = probeNumber(probeResult, err);
    *p++ = ' ';
    for (i = 0; i < 6; i++)
        p = probeHex(p, ((unsigned char *)pb.csParam)[i], 2);
    *p++ = '/';
    *p++ = *(long *)((char *)pb.csParam + 6) ? '1' : '0';
    *p++ = '/';
    for (i = 10; i < 22; i++)
        p = probeHex(p, ((unsigned char *)pb.csParam)[i], 2);
    probe("status", probeArgs, probeResult);
}

int main(void)
{
    short drive;

    probeInitToolbox();
    probeOpen(SONYSTATUS_OUT);
    for (drive = 0; drive <= 3; drive++)
        status(drive, 8);
    status(1, 6);
    status(1, 9);
    status(1, 99);
    probeEnd();
    return 0;
}
