/*
 * What a Plus reads where no RAM or ROM is.
 *
 * Consecutive Four's GetNewCWindow ($AA46) wraps to X2Frac, which pops one
 * long too few and reads an extended at address 0; with the stack left 6
 * bytes off, its RTS goes to $800000, the SCC's read space, and the 68000
 * runs what it reads there and past it. And low memory's first long,
 * where a NIL handle's master pointer is read, points into $F80000.
 *
 * * `word` args the address (hex): the word read there, in hex, read
 *   twice, `/` between. Low memory's first words; the SCC's read space;
 *   its write space; $E00000 to $E7FFFF; $F00000 to $FFFFFF every $8000.
 * * `write` args the address: a word written there ($1234), then read
 *   back.
 * * `far` args the address: as `word`, last, past the ROM's 128K and in
 *   the IWM's space -- Unicycle's RTS goes to $500002, and Consecutive
 *   Four's run through the SCC's spaces reaches $C00000. Reading the
 *   IWM's moves its state lines, so these come after the rest.
 */

#include "probe.h"

static unsigned short at(unsigned long address)
{
    volatile unsigned short *p = (volatile unsigned short *)address;

    __asm__("" : "+a"(p));
    return *p;
}

static void read2(const char *function, unsigned long address)
{
    unsigned short a = at(address);
    unsigned short b = at(address);
    char *p;

    p = probeHex(probeArgs, address, 6);
    *p = '\0';
    p = probeHex(probeResult, a, 4);
    *p++ = '/';
    p = probeHex(p, b, 4);
    *p = '\0';
    probe(function, probeArgs, probeResult);
}

static void word(unsigned long address)
{
    read2("word", address);
}

int main(void)
{
    static const unsigned long addresses[] = {
        0x000000, 0x000002, 0x000004, 0x000006,
        0x800000, 0x800002, 0x800004, 0x800006, 0x800008, 0x80000A,
        0x812344, 0x8FFFF0, 0x9FFFF8, 0x9FFFFA, 0x9FFFFC, 0x9FFFFE,
        0xA00000, 0xA00002, 0xA00004, 0xA00006, 0xA12346, 0xBFFFFE,
        0xE00000, 0xE00002, 0xE40000, 0xE7FFFE,
    };
    volatile unsigned short *w;
    unsigned long a;
    char *p;
    int i;

    probeInitToolbox();
    probeOpen("\piospace.out");
    for (i = 0; i < (int)(sizeof addresses / sizeof addresses[0]); i++)
        word(addresses[i]);
    for (a = 0xF00000; a < 0x1000000; a += 0x8000)
        word(a);
    word(0xFFFFFE);

    w = (volatile unsigned short *)0xF80000;
    __asm__("" : "+a"(w));
    *w = 0x1234;
    p = probeHex(probeArgs, 0xF80000, 6);
    *p = '\0';
    p = probeHex(probeResult, *w, 4);
    *p = '\0';
    probe("write", probeArgs, probeResult);
    {
        static const unsigned long far[] = {
            0x420000, 0x420002, 0x420004, 0x420100, 0x421000, 0x428000,
            0x430000, 0x43FFFE, 0x440000, 0x440002, 0x460000, 0x47FFFE,
            0x480000, 0x4FFFFE,
            0x500000, 0x500002, 0x500004, 0x520000, 0x540000, 0x57FFFE,
            0x580000, 0x580002, 0x5C0000, 0x5FFFFE,
            0x600000, 0x600002, 0x680000, 0x700000, 0x7FFFFE,
            0xC00000, 0xC00002, 0xC00004, 0xC00006, 0xC0B664, 0xC80000,
            0xD00000, 0xDFE000, 0xDFFFFE,
        };

        for (i = 0; i < (int)(sizeof far / sizeof far[0]); i++)
            read2("far", far[i]);
    }
    probeEnd();
    return 0;
}
