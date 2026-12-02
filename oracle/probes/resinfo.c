/*
 * SetResInfo ($A9A9) and MaxSizeRsrc ($A821), which ZTerm and Analytica
 * call. A resource file made for the probe, 'TEST' 128 "One" added to it
 * (eight bytes), then:
 *
 * * `info` args the step: GetResInfo's ID and name, ResError after the
 *   step, and whether GetResource finds 'TEST' 128, 129 and 130 (1 or 0),
 *   `,` between.
 *   - `added`: as added;
 *   - `renamed`: SetResInfo(h, 129, "Two");
 *   - `nil`: SetResInfo(h, 130, nil);
 *   - `protected`: resProtected set, SetResInfo(h, 131, "Three");
 *   - `stranger`: SetResInfo of a handle no resource's (its ResError).
 * * `size` args the case: MaxSizeRsrc and SizeResource, ResError after
 *   each, `,` between.
 *   - `added`: the added resource; `grown`: its handle grown to 20;
 *   - `system`: the System's 'CURS' 1; `stranger`: a handle no
 *     resource's.
 */

#include "probe.h"
#include <Resources.h>

/* Not in Retro68's headers: the trap itself, room for the result pushed,
 * then the handle. */
static long MaxSizeRsrcTrap(Handle h)
{
    long r;

    __asm__ volatile("clr.l -(%%sp)\n\tmove.l %1,-(%%sp)\n\t.short 0xA821\n\tmove.l (%%sp)+,%0"
                     : "=d"(r) : "r"(h) : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
    return r;
}

static Handle h;

static char *num(char *p, long n)
{
    p = probeNumber(p, n);
    *p++ = ',';
    return p;
}

static void info(const char *step)
{
    short id = 0;
    ResType t;
    Str255 name;
    short err = ResError();
    char *p = probeResult;
    int i, k;
    Handle g;

    name[0] = 0;
    GetResInfo(h, &id, &t, name);
    p = num(p, id);
    for (i = 1; i <= name[0]; i++)
        *p++ = name[i];
    *p++ = ',';
    p = num(p, err);
    for (k = 128; k <= 130; k++) {
        SetResLoad(false);
        g = Get1Resource('TEST', k);
        SetResLoad(true);
        *p++ = g ? '1' : '0';
    }
    *p = '\0';
    probe("info", step, probeResult);
}

static void size(const char *name, Handle r)
{
    char *p = probeResult;
    long m, s;
    short e1, e2;

    m = MaxSizeRsrcTrap(r);
    e1 = ResError();
    s = GetResourceSizeOnDisk(r);
    e2 = ResError();
    p = num(p, m);
    p = num(p, e1);
    p = num(p, s);
    probeNumber(p, e2);
    probe("size", name, probeResult);
}

int main(void)
{
    short ref, saved;
    Handle stranger;

    probeInitToolbox();
    probeOpen("\presinfo.out");
    saved = CurResFile();
    CreateResFile("\pResInfo");
    ref = OpenResFile("\pResInfo");
    UseResFile(ref);
    h = NewHandle(8);
    AddResource(h, 'TEST', 128, "\pOne");
    info("added");
    size("added", h);
    SetHandleSize(h, 20);
    size("grown", h);
    SetResInfo(h, 129, "\pTwo");
    info("renamed");
    SetResInfo(h, 130, 0);
    info("nil");
    SetResAttrs(h, resProtected);
    SetResInfo(h, 131, "\pThree");
    info("protected");
    SetResAttrs(h, 0);
    stranger = NewHandle(4);
    SetResInfo(stranger, 140, "\pNo");
    probeNumber(probeResult, ResError());
    probe("info", "stranger", probeResult);
    size("stranger", stranger);
    UseResFile(saved);
    size("system", GetResource('CURS', 1));
    CloseResFile(ref);
    probeEnd();
    return 0;
}
