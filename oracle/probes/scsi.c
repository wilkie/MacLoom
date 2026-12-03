/*
 * The SCSI Manager ($A815, `_SCSIDispatch`) on the Plus booted from a
 * floppy: on the oracle's bus an Apple CD-ROM, no disc, at ID 3; a hard
 * disk's place, no image, at 6; the Mac at 7 -- ZipIt's SoftLock asks the
 * bus for a disk's identity so, and finds "none".
 *
 * * `idle`: SCSIStat (hex) before anything.
 * * `twice`: SCSIGet, and SCSIGet again without a select: their results
 *   and SCSIStat after each (hex); then a select of 0 to free the bus,
 *   its result.
 * * `<command>` args the ID (0 to 7), for `inquiry` (36 bytes back),
 *   `tur` (TEST UNIT READY, none), `sense` (REQUEST SENSE, 18) and
 *   `capacity` (READ CAPACITY, ten bytes of command, 8 back) and
 *   `defect` (READ DEFECT DATA as ZipIt's SoftLock asks: both lists,
 *   physical sectors, 4 bytes -- the header): each a
 *   whole transaction -- SCSIGet, SCSISelect(id), and where it is
 *   selected SCSICmd, SCSIRead of the bytes by a TIB of scInc and scStop,
 *   SCSIComplete(stat, message, 60): the results in order (`-` for a step
 *   not taken), the status and message, the bytes (hex), SCSIStat after,
 *   and the ticks the select took, halved (the Mac's runs vary by one).
 *   `/` between the parts.
 * * `mode20`, `mode3f`, `mode03` args the ID (3, 6): MODE SENSE of page
 *   $20 (76 bytes, as Vision asks), $3F (all, 76) and 3 (36), as the
 *   others.
 * * `inquiry96`, `evpd80` args the ID (3, 6): INQUIRY as Vision asks it,
 *   96 bytes back; and with EVPD set, page $80 (the serial number), 68.
 * * `reset`: SCSIReset's result, SCSIStat after.
 */

#include "probe.h"

#ifndef SCSI_OUT
#define SCSI_OUT "\pscsi.out"
#endif

static short scsi0(short selector)
{
    short r;

    __asm__ volatile("clr.w -(%%sp)\n\tmove.w %1,-(%%sp)\n\t.short 0xA815\n\tmove.w (%%sp)+,%0"
                     : "=d"(r) : "r"(selector) : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
    return r;
}

/* A selector taking one word. */
static short scsiW(short selector, short w)
{
    short r;

    __asm__ volatile("clr.w -(%%sp)\n\tmove.w %1,-(%%sp)\n\tmove.w %2,-(%%sp)\n\t.short 0xA815\n\tmove.w (%%sp)+,%0"
                     : "=d"(r) : "r"(w), "r"(selector) : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
    return r;
}

/* A selector taking one long. */
static short scsiL(short selector, void *l)
{
    short r;

    __asm__ volatile("clr.w -(%%sp)\n\tmove.l %1,-(%%sp)\n\tmove.w %2,-(%%sp)\n\t.short 0xA815\n\tmove.w (%%sp)+,%0"
                     : "=d"(r) : "r"(l), "r"(selector) : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
    return r;
}

static short scsiCmd(void *cmd, short count)
{
    short r;

    __asm__ volatile("clr.w -(%%sp)\n\tmove.l %1,-(%%sp)\n\tmove.w %2,-(%%sp)\n\tmove.w #3,-(%%sp)\n\t.short 0xA815\n\tmove.w (%%sp)+,%0"
                     : "=d"(r) : "r"(cmd), "r"(count) : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
    return r;
}

static short scsiComplete(short *stat, short *msg, long wait)
{
    short r;

    __asm__ volatile("clr.w -(%%sp)\n\tmove.l %1,-(%%sp)\n\tmove.l %2,-(%%sp)\n\tmove.l %3,-(%%sp)\n\tmove.w #4,-(%%sp)\n\t.short 0xA815\n\tmove.w (%%sp)+,%0"
                     : "=d"(r) : "r"(stat), "r"(msg), "r"(wait) : "d0", "d1", "d2", "a0", "a1", "cc", "memory");
    return r;
}

static char *num(char *p, long n)
{
    p = probeNumber(p, n);
    *p++ = ',';
    return p;
}

static char *skip(char *p)
{
    *p++ = '-';
    *p++ = ',';
    return p;
}

static unsigned char data[128];
/* A MODE SENSE's page; an INQUIRY's EVPD byte and page. */
static unsigned char modePage, inqEvpd, inqPage;
static short tib[14];

static void transaction(const char *name, short id, unsigned char op, short len)
{
    unsigned char cmd[10] = { 0, 0, 0, 0, 0, 0, 0, 0, 0, 0 };
    short cmdLen = op >= 0x20 ? 10 : 6;
    char *p = probeResult;
    short g, s, c, r, k, stat = -1, msg = -1, i;
    long t;

    cmd[0] = op;
    if (cmdLen == 6)
        cmd[4] = len;
    if (op == 0x37) {
        cmd[2] = 0x1D;
        cmd[8] = len;
    }
    if (op == 0x1A)
        cmd[2] = modePage;
    if (op == 0x12) {
        cmd[1] = inqEvpd;
        cmd[2] = inqPage;
    }
    for (i = 0; i < 128; i++)
        data[i] = 0xEE;
    /* scInc data len; scStop. */
    tib[0] = 1;
    *(long *)&tib[1] = (long)data;
    *(long *)&tib[3] = len;
    tib[5] = 7;
    *(long *)&tib[6] = 0;
    *(long *)&tib[8] = 0;

    g = scsi0(1);
    t = TickCount();
    s = scsiW(2, id);
    t = TickCount() - t;
    p = num(p, g);
    p = num(p, s);
    if (s == 0) {
        c = scsiCmd(cmd, cmdLen);
        p = num(p, c);
        if (len) {
            r = scsiL(5, tib);
            p = num(p, r);
        } else
            p = skip(p);
        k = scsiComplete(&stat, &msg, 60);
        p = num(p, k);
    } else {
        p = skip(p);
        p = skip(p);
        p = skip(p);
    }
    p[-1] = '/';
    p = num(p, stat);
    p = probeNumber(p, msg);
    *p++ = '/';
    for (i = 0; i < len; i++)
        p = probeHex(p, data[i], 2);
    *p++ = '/';
    p = probeHex(p, (unsigned short)scsi0(10), 4);
    *p++ = '/';
    /* Halved: the Mac's own runs give 14 and 15 alike. */
    probeNumber(p, t / 2);
    probeNumber(probeArgs, id);
    probe(name, probeArgs, probeResult);
}

int main(void)
{
    char *p;
    short id;

    probeInitToolbox();
    probeOpen(SCSI_OUT);
    probeHex(probeResult, (unsigned short)scsi0(10), 4);
    probe("idle", "", probeResult);
    p = num(probeResult, scsi0(1));
    p = probeHex(p, (unsigned short)scsi0(10), 4);
    *p++ = ',';
    p = num(p, scsi0(1));
    p = probeHex(p, (unsigned short)scsi0(10), 4);
    *p++ = ',';
    probeNumber(p, scsiW(2, 0));
    probe("twice", "", probeResult);
    for (id = 0; id < 8; id++) {
        transaction("inquiry", id, 0x12, 36);
        transaction("tur", id, 0x00, 0);
        transaction("sense", id, 0x03, 18);
        transaction("capacity", id, 0x25, 8);
        transaction("defect", id, 0x37, 4);
    }
    for (id = 3; id <= 6; id += 3) {
        modePage = 0x20;
        transaction("mode20", id, 0x1A, 0x4C);
        modePage = 0x3F;
        transaction("mode3f", id, 0x1A, 0x4C);
        modePage = 0x03;
        transaction("mode03", id, 0x1A, 0x24);
    }
    for (id = 3; id <= 6; id += 3) {
        transaction("inquiry96", id, 0x12, 96);
        inqEvpd = 1;
        inqPage = 0x80;
        transaction("evpd80", id, 0x12, 68);
        inqEvpd = 0;
        inqPage = 0;
    }
    p = num(probeResult, scsi0(0));
    probeHex(p, (unsigned short)scsi0(10), 4);
    probe("reset", "", probeResult);
    probeEnd();
    return 0;
}
