/*
 * AppleTalk's driver, .MPP, on a Plus alone on its network -- as NetTrek
 * opens it, reads its address and looks for opponents.
 *
 * * `portB` args the step: PortBUse ($291), in hex (`before`, `after`
 *   the open).
 * * `open` args the try: the result and the reference number.
 * * `abus` args the step: whether ABusVars ($2D8) is set (`set` 0 or 1);
 *   `node` whether its byte at 0 is a node, 1 to 254 (the
 *   driver picks one at random: 80 and 9 in two runs); `net` its word at 26.
 * * `control` args the call: the result.
 * * `lookupName` args interval,count (sync): the result, the entities
 *   found (`numGotten`), and the ticks it took.
 */

#include "probe.h"
#include <string.h>

static short refNum;

static long low(long address)
{
    volatile unsigned char *p = (volatile unsigned char *)address;

    __asm__("" : "+a"(p));
    return ((long)p[0] << 24) | ((long)p[1] << 16) | ((long)p[2] << 8) | p[3];
}

static unsigned char lowByte(long address)
{
    volatile unsigned char *p = (volatile unsigned char *)address;

    __asm__("" : "+a"(p));
    return *p;
}

static void record(const char *fn, const char *args, long a, long b, int two)
{
    char *p = probeNumber(probeResult, a);

    if (two) {
        *p++ = ' ';
        p = probeNumber(p, b);
    }
    *p = '\0';
    probe(fn, args, probeResult);
}

static void openMPP(const char *try)
{
    ParamBlockRec pb;
    OSErr err;

    memset(&pb, 0, sizeof pb);
    pb.ioParam.ioNamePtr = (StringPtr) "\p.MPP";
    err = PBOpenSync(&pb);
    record("open", try, err, pb.ioParam.ioRefNum, 1);
    refNum = pb.ioParam.ioRefNum;
}

static void hexByte(const char *fn, const char *args, unsigned char b)
{
    char *p = probeHex(probeResult, b, 2);

    *p = '\0';
    probe(fn, args, probeResult);
}

static unsigned char entity[64];
static char buffer[512];
static CntrlParam apb;
static volatile long completedAt;
static volatile long completedA0, completedD0;

static void setLookup(CntrlParam *pb, int interval, int count)
{
    memset(pb, 0, sizeof *pb);
    pb->ioCRefNum = refNum;
    pb->csCode = 251; /* lookupName */
    ((unsigned char *)pb->csParam)[0] = interval; /* 8-tick units */
    ((unsigned char *)pb->csParam)[1] = count;
    *(long *)((char *)pb->csParam + 2) = (long)entity;
    *(long *)((char *)pb->csParam + 6) = (long)buffer;
    *(short *)((char *)pb->csParam + 10) = sizeof buffer;
    *(short *)((char *)pb->csParam + 12) = 10;
}

/* `lookupName` args interval,count: the result, numGotten, the ticks. */
static void lookup(const char *name, int interval, int count)
{
    CntrlParam pb;
    long start;
    OSErr err;
    char *p;

    setLookup(&pb, interval, count);
    start = TickCount();
    err = PBControlSync((ParmBlkPtr)&pb);
    p = probeNumber(probeResult, err);
    *p++ = ' ';
    p = probeNumber(p, *(short *)((char *)pb.csParam + 14));
    *p++ = ' ';
    probeNumber(p, TickCount() - start);
    probe("lookupName", name, probeResult);
}

/* The completion routine: A0 the block, D0 the result. */
static void completion(void)
{
    long a0, d0;

    __asm__ volatile("move.l %%a0,%0\n\tmove.l %%d0,%1" : "=g"(a0), "=g"(d0));
    completedA0 = a0;
    completedD0 = d0;
    completedAt = TickCount();
}

/*
 * `async` args the step: `result` the call's own result and ioResult just
 * after it; `done` the ticks until ioResult was no longer positive, and
 * the ticks until the completion routine ran; `routine` whether its A0
 * was the block, and its D0.
 */
static void asyncLookup(void)
{
    long start, doneAt;
    OSErr err;
    char *p;

    setLookup(&apb, 4, 3);
    apb.ioCompletion = (ProcPtr)completion;
    completedAt = 0;
    start = TickCount();
    err = PBControlAsync((ParmBlkPtr)&apb);
    p = probeNumber(probeResult, err);
    *p++ = ' ';
    probeNumber(p, apb.ioResult);
    probe("async", "result", probeResult);
    while (apb.ioResult > 0 && TickCount() - start < 2000)
        ;
    doneAt = TickCount();
    while (completedAt == 0 && TickCount() - start < 2000)
        ;
    p = probeNumber(probeResult, doneAt - start);
    *p++ = ' ';
    probeNumber(p, completedAt ? completedAt - start : -1);
    probe("async", "done", probeResult);
    p = probeNumber(probeResult, completedA0 == (long)&apb);
    *p++ = ' ';
    probeNumber(p, (short)completedD0);
    probe("async", "routine", probeResult);
}

int main(void)
{
    CntrlParam pb;
    unsigned char *e = entity;
    long abus;
    OSErr err;

    probeInitToolbox();
    probeOpen("\pmpp.out");
    hexByte("portB", "before", lowByte(0x291));
    record("abus", "before", low(0x2D8) != 0, 0, 0);
    openMPP("first");
    hexByte("portB", "after", lowByte(0x291));
    abus = low(0x2D8);
    record("abus", "set", abus != 0, 0, 0);
    if (abus) {
        /* A node the driver picks at random: whether it is one (1 to
         * 254). */
        record("abus", "node", lowByte(abus) >= 1 && lowByte(abus) <= 254, 0, 0);
        record("abus", "net", (lowByte(abus + 26) << 8) | lowByte(abus + 27), 0, 0);
    }
    openMPP("again");

    memset(&pb, 0, sizeof pb);
    pb.ioCRefNum = refNum;
    pb.csCode = 249; /* loadNBP */
    err = PBControlSync((ParmBlkPtr)&pb);
    record("control", "loadNBP", err, 0, 0);

    /* "=:NetTrek@*" */
    *e++ = 1; *e++ = '=';
    *e++ = 7; memcpy(e, "NetTrek", 7); e += 7;
    *e++ = 1; *e++ = '*';
    lookup("2,3", 2, 3);
    lookup("1,1", 1, 1);
    lookup("1,4", 1, 4);
    lookup("4,2", 4, 2);
    lookup("8,5", 8, 5);
    asyncLookup();
    probeEnd();
    return 0;
}
