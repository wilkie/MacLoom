/*
 * How long the File Manager's calls take from the boot floppy, as a program
 * saving a small file over and over makes them (SimRabbit's loop):
 * `filetimehd` is the same from the SCSI hard disk.
 *
 * Each record args the call and how many times it was made, ten files a
 * round: the result of the last, and the ticks all of them took.
 *
 * * `create` a new file; `setinfo` its type and creator; `open` it;
 *   `setfpos` to its start; `write` 100 bytes; `close`; `flushvol` the
 *   volume -- each timed alone, a round at a time, ten rounds.
 * * `rewrite`: the same file opened, 100 bytes written, closed, the
 *   volume flushed, ten times in all.
 * * `write512` / `write4096`: an open file written that much at a time,
 *   ten times, then `close` and `flushvol` it.
 * * `read`: 100 bytes from a file's start, ten times; `delete` the files.
 * * `openclose`: a file opened and closed, nothing written, ten times;
 *   `flushvol` then, the volume changed (`delete`), and `flushclean`,
 *   ten more with nothing changed since.
 */

#include "probe.h"
#include <string.h>

#ifndef FILETIME_OUT
#define FILETIME_OUT "\pfiletime.out"
#endif

static char data[4096];
static Str255 names[10];
static long spent[8];
static OSErr last[8];

enum { CREATE, SETINFO, OPEN, SETFPOS, WRITE, CLOSE, FLUSHVOL };

static void nameFile(int i)
{
    static const char base[] = "ProbeFile";
    int n = sizeof base - 1;

    memcpy(names[i] + 1, base, n);
    names[i][n + 1] = '0' + i;
    names[i][0] = n + 1;
}

static void record(const char *fn, int count, OSErr err, long ticks)
{
    char *p = probeArgs;

    strcpy(p, fn);
    p += strlen(p);
    *p++ = ' ';
    probeNumber(p, count);
    p = probeNumber(probeResult, err);
    *p++ = ' ';
    probeNumber(p, ticks);
    probe("time", probeArgs, probeResult);
}

/* One call timed into its slot. */
#define TIMED(slot, call)                \
    do {                                 \
        long t_ = TickCount();           \
        last[slot] = (call);             \
        spent[slot] += TickCount() - t_; \
    } while (0)

int main(void)
{
    static const char *const labels[] = {
        "create", "setinfo", "open", "setfpos", "write", "close", "flushvol"
    };
    short vref, ref;
    FInfo info;
    long count, t;
    OSErr err;
    int i, k;

    probeInitToolbox();
    probeOpen(FILETIME_OUT);
    GetVol(0, &vref);
    for (i = 0; i < 10; i++) {
        nameFile(i);
        FSDelete(names[i], vref);
    }

    /* Ten rounds of the save, a new file each. */
    for (i = 0; i < 10; i++) {
        TIMED(CREATE, Create(names[i], vref, 'PRBE', 'TEXT'));
        GetFInfo(names[i], vref, &info);
        info.fdType = 'TEXT';
        TIMED(SETINFO, SetFInfo(names[i], vref, &info));
        TIMED(OPEN, FSOpen(names[i], vref, &ref));
        TIMED(SETFPOS, SetFPos(ref, fsFromStart, 0));
        count = 100;
        TIMED(WRITE, FSWrite(ref, &count, data));
        TIMED(CLOSE, FSClose(ref));
        TIMED(FLUSHVOL, FlushVol(0, vref));
    }
    for (k = 0; k <= FLUSHVOL; k++)
        record(labels[k], 10, last[k], spent[k]);

    /* The same file saved again, ten times. */
    t = TickCount();
    for (i = 0; i < 10; i++) {
        FSOpen(names[0], vref, &ref);
        count = 100;
        FSWrite(ref, &count, data);
        FSClose(ref);
        err = FlushVol(0, vref);
    }
    record("rewrite", 10, err, TickCount() - t);

    /* Larger writes to one file. */
    FSOpen(names[1], vref, &ref);
    t = TickCount();
    for (i = 0; i < 10; i++) {
        count = 512;
        err = FSWrite(ref, &count, data);
    }
    record("write512", 10, err, TickCount() - t);
    t = TickCount();
    for (i = 0; i < 10; i++) {
        count = 4096;
        err = FSWrite(ref, &count, data);
    }
    record("write4096", 10, err, TickCount() - t);
    t = TickCount();
    err = FSClose(ref);
    record("close", 1, err, TickCount() - t);
    t = TickCount();
    err = FlushVol(0, vref);
    record("flushvol", 1, err, TickCount() - t);

    /* Reads of a small file, from its start. */
    FSOpen(names[2], vref, &ref);
    t = TickCount();
    for (i = 0; i < 10; i++) {
        count = 100;
        SetFPos(ref, fsFromStart, 0);
        err = FSRead(ref, &count, data);
    }
    record("read", 10, err, TickCount() - t);
    FSClose(ref);

    t = TickCount();
    for (i = 0; i < 10; i++)
        err = FSDelete(names[i], vref);
    record("delete", 10, err, TickCount() - t);

    Create(names[0], vref, 'PRBE', 'TEXT');
    t = TickCount();
    for (i = 0; i < 10; i++) {
        FSOpen(names[0], vref, &ref);
        err = FSClose(ref);
    }
    record("openclose", 10, err, TickCount() - t);
    FSDelete(names[0], vref);
    t = TickCount();
    err = FlushVol(0, vref);
    record("flushvol", 1, err, TickCount() - t);
    t = TickCount();
    for (i = 0; i < 10; i++)
        err = FlushVol(0, vref);
    record("flushclean", 10, err, TickCount() - t);
    probeEnd();
    return 0;
}
