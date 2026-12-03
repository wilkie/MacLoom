/*
 * The boot disk's driver, timed over many reads, ticks being coarse:
 * `disktime2hd` is the same from the SCSI hard disk.
 *
 * * `same` args the block: the ticks 20 reads of that one block take, one
 *   at a time (each waits for it to come round again, on a floppy).
 * * `alt` args two blocks: the ticks 20 single reads take, the two by
 *   turns (a seek each, where they are on different tracks).
 * * `seq` args the first block and how many: the ticks reading them one
 *   block a call, in order, takes.
 * * `cold` args the block: one read's ticks, after a read far away.
 */

#include "probe.h"

#ifndef DISKTIME2_OUT
#define DISKTIME2_OUT "\pdisktime2.out"
#endif

static unsigned char buffer[512];
static short refNum, drive;

static void readBlock(long block)
{
    ParamBlockRec pb;

    pb.ioParam.ioCompletion = 0;
    pb.ioParam.ioRefNum = refNum;
    pb.ioParam.ioVRefNum = drive;
    pb.ioParam.ioBuffer = (Ptr)buffer;
    pb.ioParam.ioReqCount = 512;
    pb.ioParam.ioPosMode = fsFromStart;
    pb.ioParam.ioPosOffset = block * 512;
    PBReadSync(&pb);
}

static void record(const char *fn, long a, long b, long ticks)
{
    char *p = probeNumber(probeArgs, a);
    if (b >= 0) {
        *p++ = ' ';
        probeNumber(p, b);
    }
    probeNumber(probeResult, ticks);
    probe(fn, probeArgs, probeResult);
}

static void same(long block)
{
    long t;
    int i;

    readBlock(block);
    t = TickCount();
    for (i = 0; i < 20; i++)
        readBlock(block);
    record("same", block, -1, TickCount() - t);
}

static void alt(long a, long b)
{
    long t;
    int i;

    readBlock(b);
    t = TickCount();
    for (i = 0; i < 10; i++) {
        readBlock(a);
        readBlock(b);
    }
    record("alt", a, b, TickCount() - t);
}

static void seq(long first, long n)
{
    long t;
    long i;

    readBlock(first > 800 ? 0 : 1599);
    t = TickCount();
    for (i = 0; i < n; i++)
        readBlock(first + i);
    record("seq", first, n, TickCount() - t);
}

static void cold(long block)
{
    long t;

    readBlock(block > 800 ? 0 : 1599);
    t = TickCount();
    readBlock(block);
    record("cold", block, -1, TickCount() - t);
}

int main(void)
{
    char *vcb;

    probeInitToolbox();
    probeOpen(DISKTIME2_OUT);
    vcb = *(char **)0x358;              /* VCBQHdr.qHead */
    drive = *(short *)(vcb + 72);       /* vcbDrvNum */
    refNum = *(short *)(vcb + 74);      /* vcbDRefNum */

    same(100);
    same(500);
    same(900);
    same(1200);
    same(1500);
    alt(100, 101);
    alt(100, 112);
    alt(100, 124);
    alt(100, 220);
    alt(100, 340);
    alt(500, 700);
    alt(100, 500);
    alt(100, 1500);
    seq(0, 48);
    seq(400, 44);
    seq(1400, 32);
    cold(300);
    cold(301);
    cold(1300);
    cold(50);
    probeEnd();
    return 0;
}
