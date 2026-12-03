/*
 * The modem port as ZTerm sets it and writes to it, nothing on the port:
 * its Control calls in its order, with its parameters, then "ATE1 V1\r"
 * a byte at a time.
 *
 * * `control` args the driver and csCode: the result.
 * * `write` args the byte: the result and ioActCount.
 * * `run` args how many bytes, written one at a time from just after a
 *   tick: the ticks they took (the port holding some, each byte half a
 *   tick at 1200 baud).
 *
 * Set to 9600 or 57600 baud, the port on the oracle's Plus takes two bytes
 * and no more: a third written never comes back.
 * * `status` args the driver and csCode: the result, then csParam's first
 *   eight bytes in hex.
 */

#include "probe.h"
#include <string.h>

static char buffer[1024];

static short openDriver(const char *name)
{
    ParamBlockRec pb;

    memset(&pb, 0, sizeof pb);
    pb.ioParam.ioNamePtr = (StringPtr)name;
    PBOpenSync(&pb);
    return pb.ioParam.ioRefNum;
}

static void control(const char *driver, short ref, short code, const void *param, int size)
{
    CntrlParam pb;
    OSErr err;
    char *p;

    memset(&pb, 0, sizeof pb);
    pb.ioCRefNum = ref;
    pb.csCode = code;
    if (size)
        memcpy(pb.csParam, param, size);
    err = PBControlSync((ParmBlkPtr)&pb);
    strcpy(probeArgs, driver);
    p = probeArgs + strlen(probeArgs);
    *p++ = ' ';
    probeNumber(p, code);
    probeNumber(probeResult, err);
    probe("control", probeArgs, probeResult);
}

static void status(const char *driver, short ref, short code)
{
    CntrlParam pb;
    OSErr err;
    char *p;
    int i;

    memset(&pb, 0, sizeof pb);
    pb.ioCRefNum = ref;
    pb.csCode = code;
    err = PBStatusSync((ParmBlkPtr)&pb);
    strcpy(probeArgs, driver);
    p = probeArgs + strlen(probeArgs);
    *p++ = ' ';
    probeNumber(p, code);
    p = probeNumber(probeResult, err);
    *p++ = ' ';
    for (i = 0; i < 8; i++)
        p = probeHex(p, ((unsigned char *)pb.csParam)[i], 2);
    probe("status", probeArgs, probeResult);
}

static void writeByte(short ref, char c)
{
    ParamBlockRec pb;
    OSErr err;
    char *p;

    memset(&pb, 0, sizeof pb);
    pb.ioParam.ioRefNum = ref;
    pb.ioParam.ioBuffer = &c;
    pb.ioParam.ioReqCount = 1;
    err = PBWriteSync(&pb);
    probeNumber(probeArgs, (unsigned char)c);
    p = probeNumber(probeResult, err);
    *p++ = ' ';
    probeNumber(p, pb.ioParam.ioActCount);
    probe("write", probeArgs, probeResult);
}

static void run(short ref, int n)
{
    ParamBlockRec pb;
    char c = 'x';
    long t;
    int i;

    t = TickCount();
    while (TickCount() == t)
        ;
    t = TickCount();
    for (i = 0; i < n; i++) {
        memset(&pb, 0, sizeof pb);
        pb.ioParam.ioRefNum = ref;
        pb.ioParam.ioBuffer = &c;
        pb.ioParam.ioReqCount = 1;
        PBWriteSync(&pb);
    }
    probeNumber(probeArgs, n);
    probeNumber(probeResult, TickCount() - t);
    probe("run", probeArgs, probeResult);
}

int main(void)
{
    static const unsigned char hshake[10] = {1, 0, 0x11, 0x13, 0, 0, 1, 0, 0, 0};
    short config = 0x4C5E; /* 1200 baud, 8 data bits, 1 stop bit */
    struct { Ptr p; short n; } buf;
    const char *s = "ATE1 V1\r";
    short ain, aout;

    probeInitToolbox();
    probeOpen("\pserialwrite.out");
    aout = openDriver("\p.AOut");
    ain = openDriver("\p.AIn");
    control("ain", ain, 10, hshake, 8);
    control("aout", aout, 10, hshake, 8);
    control("aout", aout, 8, &config, 2);
    control("ain", ain, 8, &config, 2);
    buf.p = buffer;
    buf.n = sizeof buffer;
    control("ain", ain, 9, &buf, 6);
    control("aout", aout, 19014, 0, 0);
    control("aout", aout, 22, 0, 0);
    control("aout", aout, 14, hshake, 10);
    while (*s)
        writeByte(aout, *s++);
    run(aout, 40);
    run(aout, 2);
    run(aout, 10);
    run(aout, 200);
    run(aout, 1);
    run(aout, 3);
    run(aout, 4);
    status("aout", aout, 2);
    status("aout", aout, 8);
    probeEnd();
    return 0;
}
