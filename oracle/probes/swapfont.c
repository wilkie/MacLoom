/*
 * FMSwapFont ($A901), as Avid Cataloger's HyperCard calls it -- through
 * JSwapFont ($08E0), with an FMInput of the port's font, size and face,
 * numer and denom (1, 1) -- and reads numer and denom back.
 *
 * * `swap` args the case: the FMOutput's fields -- errNum; fontHandle as
 *   its resource (type and ID, by GetResInfo; `none` nil); boldPixels,
 *   italicPixels, ulOffset, ulShadow, ulThick, shadowPixels, extra,
 *   ascent, descent, widMax, leading, unused (bytes, signed); numer (v,h)
 *   and denom (v,h) -- then `lm` if the answer is FOutError ($0998), and
 *   `jsf` if JSwapFont is FMSwapFont's trap address.
 * * `table`: the Font Manager's style table in low memory, $09B6 to
 *   $09CD, in hex -- for each style bit an output field, what is added to
 *   it, and what to extra; then underlining's three bytes.
 *   Cases are named family-size-face (face in decimal), then:
 *   - `n` the FMInput's needBits true; `x2` numer (2, 2); `fs` scaling
 *     disabled (SetFScaleDisable(true)) for the call -- none, for now:
 *     Geneva 13 so came from 12, unscaled (numer 1), its ascent 13 and
 *     widMax 16; Times 72 numer 4, ascent 14, descent 5, widMax 18, its
 *     handle Times 12's.
 */

#include "probe.h"
#include <string.h>

static void swap(short family, short size, short face, int need, int x2, int fs)
{
    FMInput in;
    FMOutPtr out;
    char *p = probeArgs;
    ResType type;
    short id;
    Str255 name;

    p = probeNumber(p, family);
    *p++ = '-';
    p = probeNumber(p, size);
    *p++ = '-';
    p = probeNumber(p, face);
    if (need)
        *p++ = 'n';
    if (x2)
        *p++ = 'x', *p++ = '2';
    if (fs)
        *p++ = 'f', *p++ = 's';
    *p = '\0';

    in.family = family;
    in.size = size;
    in.face = face;
    in.needBits = need;
    in.device = 0;
    in.numer.v = in.numer.h = x2 ? 2 : 1;
    in.denom.v = in.denom.h = 1;
    if (fs)
        SetFScaleDisable(true);
    out = FMSwapFont(&in);
    if (fs)
        SetFScaleDisable(false);

    p = probeNumber(probeResult, out->errNum);
    *p++ = ' ';
    if (out->fontHandle) {
        GetResInfo(out->fontHandle, &id, &type, name);
        if (ResError()) {
            strcpy(p, "nores");
            p += 5;
        } else {
            memcpy(p, &type, 4);
            p += 4;
            p = probeNumber(p, id);
        }
    } else {
        strcpy(p, "none");
        p += 4;
    }
    {
        signed char *b = (signed char *)out + 6;
        short i;

        for (i = 0; i < 12; i++) {
            *p++ = i ? ',' : ' ';
            p = probeNumber(p, b[i]);
        }
    }
    *p++ = ' ';
    p = probeNumber(p, out->numer.v);
    *p++ = ',';
    p = probeNumber(p, out->numer.h);
    *p++ = '/';
    p = probeNumber(p, out->denom.v);
    *p++ = ',';
    p = probeNumber(p, out->denom.h);
    if ((long)out == 0x998L)
        strcpy(p, " lm"), p += 3;
    if (*(long *)0x08E0 == (long)NGetTrapAddress(0xA901, kToolboxTrapType))
        strcpy(p, " jsf"), p += 4;
    *p = '\0';
    probe("swap", probeArgs, probeResult);
}

int main(void)
{
    static const short faces[] = {0, 1, 2, 4, 8, 16, 32, 64, 31};
    short i;

    probeInitToolbox();
    probeOpen("\pswapfont.out");
    {
        char *p = probeResult;

        for (i = 0; i < 24; i++)
            p = probeHex(p, ((unsigned char *)0x09B6)[i], 2);
        *p = '\0';
        probe("table", "", probeResult);
    }
    for (i = 0; i < (short)(sizeof faces / sizeof faces[0]); i++)
        swap(3, 12, faces[i], 0, 0, 0);
    swap(3, 9, 0, 0, 0, 0);
    swap(3, 13, 0, 0, 0, 0);
    swap(3, 24, 0, 0, 0, 0);
    swap(3, 24, 1, 0, 0, 0);
    swap(0, 0, 0, 0, 0, 0);
    swap(0, 12, 1, 0, 0, 0);
    swap(1, 0, 0, 0, 0, 0);
    swap(2, 12, 0, 0, 0, 0);
    swap(4, 9, 0, 0, 0, 0);
    swap(20, 72, 0, 0, 0, 0);
    swap(999, 12, 0, 0, 0, 0);
    swap(3, 12, 0, 0, 1, 0);
    swap(3, 12, 0, 1, 0, 0);
    swap(3, 12, 1, 1, 0, 0);
    probeEnd();
    return 0;
}
