/*
 * The Resource Manager asked for what is not there: the handle (nil or
 * not) and ResError after Get1Resource, GetResource, GetNamedResource and
 * Get1NamedResource, with ResLoad true and false. ResError is set to
 * -1 by a call that fails (an OpenResFile of nothing) before each.
 *
 * * `spoil`: ResError after the failing OpenResFile.
 * * `missing` args the call and ResLoad (1 or 0): `nil` or `handle`,
 *   then ResError.
 */

#include "probe.h"

static void spoil(void)
{
    (void)OpenResFile("\pno such file at all");
}

static void spoiled(void)
{
    char *p;

    spoil();
    p = probeNumber(probeResult, ResError());
    *p = '\0';
    probe("spoil", "", probeResult);
}

static void show(const char *call, short load, Handle h)
{
    char *p = probeArgs;
    short err = ResError();

    while (*call)
        *p++ = *call++;
    *p++ = ' ';
    *p++ = load ? '1' : '0';
    *p = '\0';
    p = probeResult;
    {
        const char *s = h ? "handle " : "nil ";
        while (*s)
            *p++ = *s++;
    }
    p = probeNumber(p, err);
    *p = '\0';
    probe("missing", probeArgs, probeResult);
}

int main(void)
{
    short load;
    Handle h;

    probeInitToolbox();
    probeOpen("\presmissing.out");
    spoiled();
    for (load = 1; load >= 0; load--) {
        SetResLoad(load);
        spoil();
        h = Get1Resource('CCOD', -119);
        show("get1", load, h);
        spoil();
        h = GetResource('CCOD', -119);
        show("get", load, h);
        spoil();
        h = GetNamedResource('ALRT', (ConstStr255Param)"\pME: Error");
        show("named", load, h);
        spoil();
        h = Get1NamedResource('ALRT', (ConstStr255Param)"\pME: Error");
        show("named1", load, h);
        spoil();
        h = Get1Resource('zzzz', 5);
        show("get1type", load, h);
    }
    SetResLoad(true);
    probeEnd();
    return 0;
}
