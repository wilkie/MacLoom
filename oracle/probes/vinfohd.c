/*
 * A volume's sizes as the File Manager gives them, by the call before HFS
 * (`GetVolInfo`, $A007) and by HFS's (`HGetVInfo`, $A207): recorded from
 * the hard disk (record.mjs --disk hd), whose free blocks are more than a
 * signed word holds -- Mechanical Anarchy multiplies `ioVFrBlk`, read as
 * one, by `ioVAlBlkSiz` to see whether its file fits.
 *
 * * `vinfo` args the call: `ioVNmAlBlks`, `ioVAlBlkSiz`, `ioVClpSiz`,
 *   `ioAlBlSt`, `ioVFrBlk`, unsigned, comma-separated; then the result.
 */

#include "probe.h"
#include <string.h>

static void ask(const char *call, Boolean hfs)
{
    HParamBlockRec pb;
    OSErr err;
    char *p;

    memset(&pb, 0, sizeof pb);
    pb.volumeParam.ioVolIndex = 0;
    pb.volumeParam.ioVRefNum = 0;
    if (hfs)
        err = PBHGetVInfoSync(&pb);
    else
        err = PBGetVInfoSync((ParmBlkPtr)&pb);
    p = probeNumber(probeResult, (unsigned short)pb.volumeParam.ioVNmAlBlks);
    *p++ = ',';
    p = probeNumber(p, pb.volumeParam.ioVAlBlkSiz);
    *p++ = ',';
    p = probeNumber(p, pb.volumeParam.ioVClpSiz);
    *p++ = ',';
    p = probeNumber(p, (unsigned short)pb.volumeParam.ioAlBlSt);
    *p++ = ',';
    p = probeNumber(p, (unsigned short)pb.volumeParam.ioVFrBlk);
    *p++ = ',';
    probeNumber(p, err);
    probe("vinfo", call, probeResult);
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\pvinfohd.out");
    ask("GetVolInfo", false);
    ask("HGetVInfo", true);
    probeEnd();
    return 0;
}
