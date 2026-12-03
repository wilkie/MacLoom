/*
 * ModalDialog and a program's patches: whether it calls GetNextEvent
 * ($A970) and SystemTask ($A9B4) through the trap table, so that a patch
 * of either runs. Each is patched with a routine that counts its calls and
 * goes on to the original; the dialog's filter answers item 1 at once.
 *
 * * `first`: at the filter's first call, the patches' counts (GetNextEvent,
 *   SystemTask), the mask GetNextEvent was given (hex), and whether the
 *   filter's event is the record GetNextEvent filled (`same`, `other`).
 * * `hit`: ModalDialog's item.
 */

#include "probe.h"

static unsigned long getTool(unsigned long n)
{
    register unsigned long d0 __asm__("d0") = n;
    register unsigned long a0 __asm__("a0");

    __asm__ volatile(".short 0xA746" : "=r"(a0), "+r"(d0) : : "d1", "d2", "a1", "cc", "memory");
    return a0;
}

static void setTool(unsigned long n, void *address)
{
    register unsigned long d0 __asm__("d0") = n;
    register void *a0 __asm__("a0") = address;

    __asm__ volatile(".short 0xA647" : "+r"(a0), "+r"(d0) : : "d1", "d2", "a1", "cc", "memory");
}

static pascal Boolean (*gneOriginal)(short, EventRecord *);
static pascal void (*taskOriginal)(void);
static short gneCount, taskCount, gneMask;
static EventRecord *gneRecord;

static pascal Boolean gnePatch(short mask, EventRecord *e)
{
    gneCount++;
    gneMask = mask;
    gneRecord = e;
    return gneOriginal(mask, e);
}

static pascal void taskPatch(void)
{
    taskCount++;
    taskOriginal();
}

static pascal Boolean filter(DialogPtr d, EventRecord *e, short *item)
{
    char *p = probeNumber(probeResult, gneCount);

    (void)d;
    *p++ = ' ';
    p = probeNumber(p, taskCount);
    *p++ = ' ';
    p = probeHex(p, (unsigned short)gneMask, 4);
    *p++ = ' ';
    {
        const char *s = e == gneRecord ? "same" : "other";
        while (*s)
            *p++ = *s++;
    }
    *p = '\0';
    probe("first", "", probeResult);
    *item = 1;
    return true;
}

int main(void)
{
    DialogPtr d;
    short hit;
    char *p;

    probeInitToolbox();
    probeOpen("\pmdpatch.out");
    d = GetNewDialog(128, 0, (WindowPtr)-1);
    gneOriginal = (void *)getTool(0xA970);
    taskOriginal = (void *)getTool(0xA9B4);
    setTool(0xA970, (void *)gnePatch);
    setTool(0xA9B4, (void *)taskPatch);
    ModalDialog((ModalFilterProcPtr)filter, &hit);
    setTool(0xA970, (void *)gneOriginal);
    setTool(0xA9B4, (void *)taskOriginal);
    DisposeDialog(d);
    p = probeNumber(probeResult, hit);
    *p = '\0';
    probe("hit", "", probeResult);
    probeEnd();
    return 0;
}
