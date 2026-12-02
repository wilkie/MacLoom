/*
 * PBHGetVolParms (`_HFSDispatch` 48) on the boot volume: its result, the
 * count given back, and the buffer (32 bytes, hex, $5A where untouched).
 *
 * * `volparms`: args the count asked: result, actual count, buffer.
 * * `selector` args the selector: `_HFSDispatch` with a selector System 7
 *   added -- 26 `PBHOpenDF`, 27 `PBHOpenRF`, 20 `PBCreateFileIDRef`, 63 --
 *   on the probe's own file (by name, in the default directory): the
 *   result, and ioRefNum after ($5A5A where untouched).
 */

#include "probe.h"

int main(void)
{
    static const long counts[] = {32, 14, 6};
    short c, i;

    probeInitToolbox();
    probeOpen("\pvolparms.out");
    for (c = 0; c < 3; c++) {
        HParamBlockRec pb;
        unsigned char buf[32];
        OSErr err;
        char *p;
        char args[12];

        for (i = 0; i < (short)sizeof pb; i++)
            ((char *)&pb)[i] = 0;
        for (i = 0; i < 32; i++)
            buf[i] = 0x5A;
        pb.ioParam.ioVRefNum = -1;
        pb.ioParam.ioBuffer = (Ptr)buf;
        pb.ioParam.ioReqCount = counts[c];
        pb.ioParam.ioActCount = 0x5A5A5A5A;
        err = PBHGetVolParmsSync(&pb);
        p = probeNumber(probeResult, err);
        *p++ = ' ';
        p = probeHex(p, pb.ioParam.ioActCount, 8);
        *p++ = ' ';
        for (i = 0; i < 32; i++)
            p = probeHex(p, buf[i], 2);
        probeNumber(args, counts[c]);
        probe("volparms", args, probeResult);
    }
    {
        static const short selectors[] = {26, 27, 20, 63};
        for (c = 0; c < 4; c++) {
            HParamBlockRec pb;
            long err;
            char *p;
            char args[12];

            for (i = 0; i < (short)sizeof pb; i++)
                ((char *)&pb)[i] = 0;
            pb.ioParam.ioNamePtr = (StringPtr)"\pProbe";
            pb.ioParam.ioRefNum = 0x5A5A;
            pb.ioParam.ioPermssn = 1;
            {
                register long d0 asm("d0") = selectors[c];
                register void *a0 asm("a0") = &pb;
                asm volatile(".short 0xA260" : "+r"(d0), "+r"(a0) : : "d1", "d2", "a1", "cc", "memory");
                err = d0;
            }
            p = probeNumber(probeResult, (short)err);
            *p++ = ' ';
            probeHex(p, (unsigned short)pb.ioParam.ioRefNum, 4);
            probeNumber(args, selectors[c]);
            probe("selector", args, probeResult);
        }
    }
    probeEnd();
    return 0;
}
