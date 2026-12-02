/*
 * Low memory as an application finds it: every byte from $0000 to $13FF --
 * the exception vectors, the system globals (Ticks, CurrentA5, TheZone,
 * ScrnBase, WindowList...) and the trap tables, up to where the System heap
 * begins (SysZone is $1400 on the Plus) -- copied twice, as `main` begins
 * and again after the Toolbox is started (InitGraf to InitCursor).
 *
 * Each record is 32 bytes: its address, then the bytes in hex.
 *
 * * `main`: as `main` begins. Not quite as the Segment Loader leaves it:
 *   Retro68's start-up code has run first (it relocates the program's own
 *   segments), and what it changes is not yet known.
 * * `toolbox`: after probeInitToolbox().
 *
 * Both copies are taken into the probe's own memory before its file is
 * opened, since opening a file changes low memory (the File Manager's own
 * globals). Bytes that differ between recordings of the same machine and
 * System -- the clock's -- are written as `..`, each named in VOLATILE with
 * its reason.
 */

#include "probe.h"

#define SIZE 0x1400
#define LINE 32

static unsigned char atMain[SIZE];
static unsigned char afterToolbox[SIZE];

/* Copies low memory from address 0. The address is laundered through an
 * empty asm, so the compiler cannot see a null pointer and decide the read
 * is undefined. */
static void copyLow(unsigned char *to)
{
    const volatile unsigned char *from = 0;
    long i;

    __asm__("" : "+a"(from));
    for (i = 0; i < SIZE; i++)
        to[i] = from[i];
}

/* Bytes the recordings do not repeat, and why: found by recording twice and
 * comparing, every other byte the same both times. */
static const struct { unsigned short address, length; } VOLATILE[] = {
    /* Time, the seconds since 1904: the clock chip's, which MAME sets from
     * the host's clock. (Ticks, $016A, is the emulated machine's own count,
     * and repeats.) */
    { 0x020C, 4 },
};

static int isVolatile(long address)
{
    unsigned i;

    for (i = 0; i < sizeof VOLATILE / sizeof VOLATILE[0]; i++)
        if (address >= VOLATILE[i].address && address < VOLATILE[i].address + VOLATILE[i].length)
            return 1;
    return 0;
}

static void dump(const char *function, const unsigned char *bytes)
{
    long at, i;
    char *p;

    for (at = 0; at < SIZE; at += LINE) {
        probeArgs[0] = '$';
        probeHex(probeArgs + 1, at, 4);
        p = probeResult;
        for (i = 0; i < LINE; i++) {
            if (isVolatile(at + i)) {
                *p++ = '.';
                *p++ = '.';
            } else {
                p = probeHex(p, bytes[at + i], 2);
            }
        }
        *p = '\0';
        probe(function, probeArgs, probeResult);
    }
}

int main(void)
{
    copyLow(atMain);
    probeInitToolbox();
    copyLow(afterToolbox);

    probeOpen("\plowmem.out");
    dump("main", atMain);
    dump("toolbox", afterToolbox);
    probeEnd();
    return 0;
}
