/*
 * The ROM's serial drivers, .AIn, .AOut, .BIn and .BOut, with nothing on
 * the ports: opened by name, as ZTerm opens them, then the Control and
 * Status calls a terminal program makes before it reads.
 *
 * * `open` args the name: the result and the reference number.
 * * `control` args the driver and csCode: the result.
 * * `status` args the driver and csCode: the result, then csParam's first
 *   eight bytes in hex.
 * * `close` args the driver: the result.
 *
 * Not here: csCodes 11 (`SerSetBrk`), after which the Mac goes no
 * further, and 13 (`SerSetBaud`), which with a rate of 0 divides by it;
 * writes (`serialwrite`) -- set as this probe sets the port, a third byte
 * written never comes back; `Status` csCode 1, which the Device Manager answers
 * with the driver's DCE handle (`noErr`, $14B0 for `.AIn`), not the
 * driver (its status routine has only 2 and 8).
 */

#include "probe.h"
#include <string.h>

static short ain, aout, bin, bout;
static char buffer[1024];

static short openDriver(const char *name)
{
    ParamBlockRec pb;
    OSErr err;
    char *p;

    memset(&pb, 0, sizeof pb);
    pb.ioParam.ioNamePtr = (StringPtr)name;
    err = PBOpenSync(&pb);
    p = probeNumber(probeResult, err);
    *p++ = ' ';
    probeNumber(p, pb.ioParam.ioRefNum);
    probeEscape(probeArgs, name + 1);
    probeArgs[(unsigned char)name[0]] = 0;
    probe("open", probeArgs, probeResult);
    return err == 0 ? pb.ioParam.ioRefNum : 0;
}

static char *args(const char *driver, short code)
{
    char *p = probeArgs;
    strcpy(p, driver);
    p += strlen(p);
    *p++ = ' ';
    return probeNumber(p, code);
}

static void control(const char *driver, short ref, short code, const void *param, int size)
{
    CntrlParam pb;
    OSErr err;

    memset(&pb, 0, sizeof pb);
    pb.ioCRefNum = ref;
    pb.csCode = code;
    if (size)
        memcpy(pb.csParam, param, size);
    err = PBControlSync((ParmBlkPtr)&pb);
    args(driver, code);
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
    args(driver, code);
    p = probeNumber(probeResult, err);
    *p++ = ' ';
    for (i = 0; i < 8; i++)
        p = probeHex(p, ((unsigned char *)pb.csParam)[i], 2);
    probe("status", probeArgs, probeResult);
}

static void closeDriver(const char *driver, short ref)
{
    ParamBlockRec pb;
    OSErr err;

    memset(&pb, 0, sizeof pb);
    pb.ioParam.ioRefNum = ref;
    err = PBCloseSync(&pb);
    strcpy(probeArgs, driver);
    probeNumber(probeResult, err);
    probe("close", probeArgs, probeResult);
}

int main(void)
{
    short config = 0x4C0A; /* 9600 baud, 8 data bits, 1 stop bit, no parity */
    struct { Ptr p; short n; } buf;
    unsigned char hshake[10];

    probeInitToolbox();
    probeOpen("\pserialdrv.out");
    aout = openDriver("\p.AOut");
    ain = openDriver("\p.AIn");
    bout = openDriver("\p.BOut");
    bin = openDriver("\p.BIn");
    openDriver("\p.ain");
    openDriver("\p.AIn");
    openDriver("\p.CIn");

    status("ain", ain, 2);
    status("ain", ain, 8);
    status("aout", aout, 8);
    control("ain", ain, 8, &config, 2);
    control("aout", aout, 8, &config, 2);
    buf.p = buffer;
    buf.n = sizeof buffer;
    control("ain", ain, 9, &buf, 6);
    memset(hshake, 0, sizeof hshake);
    control("aout", aout, 10, hshake, 8);
    control("aout", aout, 14, hshake, 10);
    control("ain", ain, 10, hshake, 8);
    control("aout", aout, 12, 0, 0);
    control("ain", ain, 99, 0, 0);
    status("ain", ain, 2);
    status("ain", ain, 8);
    status("aout", aout, 2);
    status("ain", ain, 99);
    status("aout", aout, 2);
    control("bout", bout, 8, &config, 2);
    status("bin", bin, 2);

    closeDriver("ain", ain);
    closeDriver("aout", aout);
    status("ain", ain, 2);
    closeDriver("ain", ain);
    closeDriver("bin", bin);
    closeDriver("bout", bout);
    probeEnd();
    return 0;
}
