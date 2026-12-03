/*
 * CopyBits in every transfer mode, 0 to 127, on the Plus: its classic
 * QuickDraw has no arithmetic modes (32 to 39), no hilite (50), no
 * ditherCopy (64) -- ZipIt's picture draws its pixmap in `transparent`
 * (36), which the Mac shows as the image, not inverted.
 *
 * `mode` args the mode: CopyBits of a one-row source $CC (11001100) onto a
 * destination $AA (10101010), eight pixels -- each pairing of source and
 * destination bits twice -- the destination byte after (hex).
 */

#include "probe.h"

int main(void)
{
    static unsigned char src[2], dst[2];
    BitMap s, d;
    Rect r;
    short mode;

    probeInitToolbox();
    probeOpen("\pcopymodes.out");
    SetRect(&r, 0, 0, 8, 1);
    s.baseAddr = (Ptr)src;
    s.rowBytes = 2;
    s.bounds = r;
    s.bounds.right = 16;
    d = s;
    d.baseAddr = (Ptr)dst;
    for (mode = 0; mode < 128; mode++) {
        src[0] = 0xCC;
        dst[0] = 0xAA;
        CopyBits(&s, &d, &r, &r, mode, 0);
        probeNumber(probeArgs, mode);
        probeHex(probeResult, dst[0], 2);
        probe("mode", probeArgs, probeResult);
    }
    probeEnd();
    return 0;
}
