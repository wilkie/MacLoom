/*
 * The Script Manager's variables on a Plus with Roman alone, as
 * `_ScriptUtil` gives them -- ZTerm calls SetScript. Each call made by its
 * selector, the trap's own way: room for the result, the parameters, the
 * selector last.
 *
 * * `env` args the verb (0 to 70, even): GetEnvirons(verb), a long.
 * * `get` args `<script>:<verb>` (script 0, verbs 0 to 40, even; script
 *   1, verbs 0 and 4): GetScript(script, verb), a long.
 * * `set` args `<script>:<verb>`: SetScript(script, verb, what GetScript
 *   gave), its OSErr; then GetScript again, `,` between.
 * * `setenv` args the verb (0 to 70, even): SetEnvirons(verb, what
 *   GetEnvirons gave), its OSErr.
 */

#include "probe.h"

static long getEnvirons(short verb)
{
    long r;

    __asm__ volatile("clr.l -(%%sp)\n\tmove.w %1,-(%%sp)\n\tmove.l #0x84020008,-(%%sp)\n\t.short 0xA8B5\n\tmove.l (%%sp)+,%0"
                     : "=d"(r) : "r"(verb) : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
    return r;
}

static short setEnvirons(short verb, long param)
{
    short r;

    __asm__ volatile("clr.w -(%%sp)\n\tmove.w %1,-(%%sp)\n\tmove.l %2,-(%%sp)\n\tmove.l #0x8206000A,-(%%sp)\n\t.short 0xA8B5\n\tmove.w (%%sp)+,%0"
                     : "=d"(r) : "r"(verb), "r"(param) : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
    return r;
}

static long getScript(short script, short verb)
{
    long r;

    __asm__ volatile("clr.l -(%%sp)\n\tmove.w %1,-(%%sp)\n\tmove.w %2,-(%%sp)\n\tmove.l #0x8404000C,-(%%sp)\n\t.short 0xA8B5\n\tmove.l (%%sp)+,%0"
                     : "=d"(r) : "r"(script), "r"(verb) : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
    return r;
}

static short setScript(short script, short verb, long param)
{
    short r;

    __asm__ volatile("clr.w -(%%sp)\n\tmove.w %1,-(%%sp)\n\tmove.w %2,-(%%sp)\n\tmove.l %3,-(%%sp)\n\tmove.l #0x8208000E,-(%%sp)\n\t.short 0xA8B5\n\tmove.w (%%sp)+,%0"
                     : "=d"(r) : "r"(script), "r"(verb), "r"(param) : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
    return r;
}

static void scriptCase(short script, short verb)
{
    long v = getScript(script, verb);
    char *p;
    char *a = probeNumber(probeArgs, script);

    *a++ = ':';
    probeNumber(a, verb);
    probeHex(probeResult, v, 8);
    probe("get", probeArgs, probeResult);
    p = probeNumber(probeResult, setScript(script, verb, v));
    *p++ = ',';
    probeHex(p, getScript(script, verb), 8);
    probe("set", probeArgs, probeResult);
}

int main(void)
{
    short verb;
    long v;

    probeInitToolbox();
    probeOpen("\pscriptvars.out");
    for (verb = 0; verb <= 70; verb += 2) {
        v = getEnvirons(verb);
        probeNumber(probeArgs, verb);
        probeHex(probeResult, v, 8);
        probe("env", probeArgs, probeResult);
        probeNumber(probeResult, setEnvirons(verb, v));
        probe("setenv", probeArgs, probeResult);
    }
    for (verb = 0; verb <= 40; verb += 2)
        scriptCase(0, verb);
    scriptCase(1, 0);
    scriptCase(1, 4);
    probeEnd();
    return 0;
}
