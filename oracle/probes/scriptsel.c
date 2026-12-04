/*
 * _ScriptUtil's selector $8204FFF8 (-8, a long's parameter, a word's
 * result): InitDateCache(theCache): OSErr, as Avid Cataloger and Beyond
 * Cyberpunk's HyperCard call it. A DateCacheRecord is 512 bytes (256
 * words, hidden).
 *
 * * `raw` args the case: the word left in the result's room (filled with
 *   $5A5A first), the stack's change, then whether the record (filled
 *   with the case's byte first) was written (`written`/`untouched`) and
 *   the 16 bytes beyond it (`same`/`changed`). Its contents -- the
 *   clock's date and time, the day and month names in capitals, "PM" and
 *   "AM", addresses in the caller's stack -- are the Script Manager's own
 *   and change with the time; not shown.
 *   - `a5`: filled with $A5; `zero`: with nought.
 */

#include "probe.h"
#include <string.h>

unsigned char rawBuffer[528];
unsigned short rawResult;
long rawMoved;
long rawSaved;
long rawParam;
static char out[100];

static void raw(const char *name, int fill)
{
    char *p;
    short i;

    for (i = 0; i < 528; i++)
        rawBuffer[i] = fill;
    rawParam = (long)rawBuffer;
    __asm__ volatile(
        "move.l %%sp,rawSaved\n\t"
        "move.w #0x5A5A,-(%%sp)\n\t"
        "move.l rawParam,-(%%sp)\n\t"
        "move.l #0x8204FFF8,-(%%sp)\n\t"
        ".short 0xA8B5\n\t"
        "move.w (%%sp)+,rawResult\n\t"
        "move.l rawSaved,%%d0\n\t"
        "sub.l %%sp,%%d0\n\t"
        "move.l %%d0,rawMoved\n\t"
        : : : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
    p = probeHex(out, rawResult, 4);
    *p++ = ' ';
    p = probeNumber(p, rawMoved);
    {
        short written = 0, changed = 0;

        for (i = 0; i < 512; i++)
            if (rawBuffer[i] != (unsigned char)fill)
                written = 1;
        for (i = 512; i < 528; i++)
            if (rawBuffer[i] != (unsigned char)fill)
                changed = 1;
        strcpy(p, written ? " written" : " untouched");
        p += strlen(p);
        strcpy(p, changed ? " changed" : " same");
    }
    probe("raw", name, out);
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\pscriptsel.out");
    raw("a5", 0xA5);
    raw("zero", 0);
    probeEnd();
    return 0;
}
