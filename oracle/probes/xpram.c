/*
 * ReadXPRam ($A051) and WriteXPRam ($A052), as Apple Personal Diagnostics
 * calls them: on a Plus, without extended parameter RAM.
 *
 * Each: D0 the count (high word) and start (low), A0 a buffer of $5A
 * bytes; the result in D0.
 *
 * * `xpram` args the case: the result, then the buffer's first four
 *   bytes (hex), then HWCfgFlags ($0B22) in hex.
 *   - `read`: ReadXPRam, 4 from $08; `readall`: 256 from 0;
 *   - `write`: WriteXPRam, 1 at $F0 (the buffer's $5A).
 * * `bytes` args the first of 64: ReadXPRam's 64 from there, in hex --
 *   the whole of it in four, read after `write`.
 */

#include "probe.h"
#include <string.h>

static long call(unsigned short trap, long d0, unsigned char *buf)
{
    register long r __asm__("d0") = d0;
    register unsigned char *a __asm__("a0") = buf;

    if (trap == 0xA051)
        __asm__ volatile(".short 0xA051" : "+d"(r) : "a"(a) : "d1", "d2", "a1", "memory");
    else
        __asm__ volatile(".short 0xA052" : "+d"(r) : "a"(a) : "d1", "d2", "a1", "memory");
    return r;
}

static void run(const char *name, unsigned short trap, long d0)
{
    static unsigned char buf[260];
    char *p = probeResult;
    long r;

    memset(buf, 0x5A, sizeof buf);
    r = call(trap, d0, buf);
    p = probeNumber(p, (short)r);
    *p++ = ' ';
    p = probeHex(p, ((long)buf[0] << 24) | ((long)buf[1] << 16) | ((long)buf[2] << 8) | buf[3], 8);
    *p++ = ' ';
    p = probeHex(p, *(unsigned short *)0x0B22, 4);
    *p = '\0';
    probe("xpram", name, probeResult);
}

int main(void)
{
    probeInitToolbox();
    probeOpen("\pxpram.out");
    run("read", 0xA051, (4L << 16) | 8);
    run("readall", 0xA051, (256L << 16) | 0);
    run("write", 0xA052, (1L << 16) | 0xF0);
    {
        static unsigned char all[256];
        short i, j;

        call(0xA051, (256L << 16) | 0, all);
        for (i = 0; i < 4; i++) {
            char *p = probeResult;

            for (j = 0; j < 64; j++)
                p = probeHex(p, all[i * 64 + j], 2);
            *p = '\0';
            p = probeHex(probeArgs, i * 64, 2);
            *p = '\0';
            probe("bytes", probeArgs, probeResult);
        }
    }
    probeEnd();
    return 0;
}
