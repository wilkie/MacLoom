/*
 * The ROM's Sound Driver, .Sound, as NetTrek opens it: by name, then a
 * Control call of csCode 2.
 *
 * * `open` args the try: the result and the reference number.
 * * `control` args the csCode: the result (only 2: on the Mac a Control
 *   of csCode 1 never comes back).
 * * `status` args the csCode: the result.
 */

#include "probe.h"
#include <string.h>

static short refNum;

static void openSound(const char *try, const char *name)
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
    probe("open", try, probeResult);
    if (err == 0)
        refNum = pb.ioParam.ioRefNum;
}

static void call(const char *fn, short code, int control)
{
    CntrlParam pb;
    OSErr err;

    memset(&pb, 0, sizeof pb);
    pb.ioCRefNum = refNum;
    pb.csCode = code;
    err = control ? PBControlSync((ParmBlkPtr)&pb) : PBStatusSync((ParmBlkPtr)&pb);
    probeNumber(probeArgs, code);
    probeNumber(probeResult, err);
    probe(fn, probeArgs, probeResult);
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\psounddrv.out");
    openSound("first", "\p.Sound");
    openSound("again", "\p.Sound");
    openSound("case", "\p.sound");
    openSound("none", "\p.NoSuchDriver");
    call("control", 2, 1);
    call("status", 2, 0);
    probeEnd();
    return 0;
}
