/*
 * The scrap as a program first finds it, started at boot, before any
 * program's scrap: low memory's ScrapStuff ($960) -1 throughout. Then
 * what the Scrap Manager's calls make of it, in turn.
 *
 * * `stuff` args the moment (`start`, after `InfoScrap`, `LoadScrap`,
 *   `GetScrap`, `UnloadScrap`, `ZeroScrap`): `ScrapSize`, `ScrapHandle`
 *   (`nil`, `-1`, or `handle` and its size), `ScrapCount`, `ScrapState`,
 *   all hex; whether `InfoScrap`'s answer is $960.
 * * `call` args the call: its result.
 */

#include "probe.h"
#include <Multiverse.h>
#include <string.h>

static unsigned char before[12];

static void stuff(const char *when, const unsigned char *raw)
{
    long size = *(long *)raw;
    long h = *(long *)(raw + 4);
    unsigned short count = *(unsigned short *)(raw + 8);
    short state = *(short *)(raw + 10);
    char *p = probeResult;

    probeHex(p, size, 8);
    p += 8;
    *p++ = ' ';
    if (h == 0)
        strcpy(p, "nil");
    else if (h == -1)
        strcpy(p, "-1");
    else {
        strcpy(p, "handle ");
        probeHex(p + 7, GetHandleSize((Handle)h), 8);
    }
    p += strlen(p);
    *p++ = ' ';
    probeHex(p, count, 4);
    p += 4;
    *p++ = ' ';
    probeHex(p, (unsigned short)state, 4);
    probe("stuff", when, probeResult);
}

static void call(const char *name, long result)
{
    probeNumber(probeResult, result);
    probe("call", name, probeResult);
}

int main(void)
{
    PScrapStuff info;
    long offset;
    Handle h;

    BlockMove((Ptr)0x960, before, 12);
    probeInitToolbox();
    probeOpen("\pscrapinit.out");
    stuff("start", before);
    info = InfoScrap();
    probe("info", "at", (long)info == 0x960 ? "$960" : "elsewhere");
    stuff("InfoScrap", (unsigned char *)0x960);
    call("LoadScrap", LoadScrap());
    stuff("LoadScrap", (unsigned char *)0x960);
    h = NewHandle(0);
    call("GetScrap", GetScrap(h, 'TEXT', &offset));
    stuff("GetScrap", (unsigned char *)0x960);
    call("UnloadScrap", UnloadScrap());
    stuff("UnloadScrap", (unsigned char *)0x960);
    call("ZeroScrap", ZeroScrap());
    stuff("ZeroScrap", (unsigned char *)0x960);
    probeEnd();
    return 0;
}
