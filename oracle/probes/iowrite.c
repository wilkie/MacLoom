/*
 * What a Plus does with a write where no RAM is: the ROM's space and its
 * copies, the space past them, the SCC's read and write spaces and the
 * IWM's.
 *
 * AutoCat's start-up misreads a table of its own and adds into whatever
 * longs it names -- the ROM's, the SCC's ($819FBE) and the IWM's
 * ($D19FBE) -- and on the Mac runs on until an odd address stops it.
 *
 * * `write` args the address: $1234 written there, then the word read
 *   back -- `kept` if it is $1234, else `lost`. (What is read is the
 *   ROM's own data, or the IWM's state, which moves as it is touched: not
 *   recorded.) The IWM's space comes last. Records are read out of RAM.
 *   Run first with the reads recorded: every write lost, and the reads
 *   before and after the same but in the IWM's space.
 */

#include "probe.h"

static unsigned short at(unsigned long address)
{
    volatile unsigned short *p = (volatile unsigned short *)address;

    __asm__("" : "+a"(p));
    return *p;
}

static void put(unsigned long address, unsigned short value)
{
    volatile unsigned short *p = (volatile unsigned short *)address;

    __asm__("" : "+a"(p));
    *p = value;
}

static void write(unsigned long address)
{
    const char *kept;
    char *p;

    put(address, 0x1234);
    kept = at(address) == 0x1234 ? "kept" : "lost";
    p = probeHex(probeArgs, address, 6);
    *p = '\0';
    probe("write", probeArgs, kept);
}

int main(void)
{
    static const unsigned long addresses[] = {
        0x400000, 0x41A46C, 0x420000, 0x440000, 0x4FFFFE, 0x500000,
        0x57FFFE, 0x600000, 0x7FFFFE, 0xA00000, 0xBFFFFE,
        0x819FBE, 0x800000, 0xD19FBE, 0xC00000,
    };
    int i;

    probeInitToolbox();
    probeOpen("\piowrite.out");
    for (i = 0; i < (int)(sizeof addresses / sizeof addresses[0]); i++)
        write(addresses[i]);
    probeEnd();
    return 0;
}
