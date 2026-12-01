/*
 * Shared machinery for oracle probes.
 *
 * A probe is a real Macintosh application that calls part of the Toolbox or
 * Operating System with known inputs and writes down what came back. The
 * same binary runs twice: once on a real ROM and System, under an emulator
 * of the hardware, to record the answers, and once under MacLoom to see
 * whether we agree. Nothing here is clever, on purpose -- the probe must not
 * be a plausible place for a discrepancy to originate.
 *
 * Output is one record per line, exactly as WinLoom's probes write it:
 *
 *     function <TAB> arguments <TAB> result
 *
 * Lines end in a carriage return, as Mac text does; the recorder reads
 * either.
 *
 * The probe writes through the File Manager's low-level calls -- PBCreate,
 * PBOpen, PBWrite, PBClose, the `_Create`, `_Open`, `_Write` and `_Close`
 * traps -- not the Standard C Library, whose own buffering and glue would be
 * one more thing between the probe and the trap. Those four traps are
 * load-bearing: if they are broken on our side, a probe produces nothing at
 * all rather than wrong answers. That is the right failure -- silence is
 * unmistakable.
 *
 * Built with Retro68 (oracle/README.md, "Toolchain"); the file goes into
 * the probe's own folder, named by OUTPUT.
 */

#ifndef PROBE_H
#define PROBE_H

#include <Files.h>
#include <Quickdraw.h>
#include <ToolUtils.h>
#include <Events.h>
#include <Fonts.h>
#include <Windows.h>
#include <Menus.h>
#include <TextEdit.h>
#include <Dialogs.h>

/* Scratch space for building the two variable fields of a record. */
char probeArgs[512];
char probeResult[2048];

static short probeRef = 0;

/* A C string's length, without the C library. */
static long probeLength(const char *s)
{
    long n = 0;

    while (s[n])
        n++;
    return n;
}

/* Starts the Toolbox the way every application of the day did. A probe that
 * measures the starting-up itself does its own instead. */
static void probeInitToolbox(void)
{
    InitGraf(&qd.thePort);
    InitFonts();
    InitWindows();
    InitMenus();
    TEInit();
    InitDialogs(0);
    InitCursor();
}

/* Creates (or empties) the output file in the application's folder, and
 * opens it. `name` is a Pascal string. */
static void probeOpen(ConstStr255Param name)
{
    ParamBlockRec pb;

    pb.fileParam.ioCompletion = 0;
    pb.fileParam.ioNamePtr = (StringPtr)name;
    pb.fileParam.ioVRefNum = 0;
    pb.fileParam.ioFVersNum = 0;
    PBCreateSync(&pb); /* dupFNErr where it is there already: fine */

    pb.ioParam.ioCompletion = 0;
    pb.ioParam.ioNamePtr = (StringPtr)name;
    pb.ioParam.ioVRefNum = 0;
    pb.ioParam.ioVersNum = 0;
    pb.ioParam.ioPermssn = fsWrPerm;
    pb.ioParam.ioMisc = 0;
    if (PBOpenSync(&pb) == noErr) {
        probeRef = pb.ioParam.ioRefNum;
        pb.ioParam.ioMisc = 0; /* the logical end of file: empty it */
        PBSetEOFSync(&pb);
    }
}

static void probeWrite(const char *bytes, long count)
{
    ParamBlockRec pb;

    if (!probeRef)
        return;
    pb.ioParam.ioCompletion = 0;
    pb.ioParam.ioRefNum = probeRef;
    pb.ioParam.ioBuffer = (Ptr)bytes;
    pb.ioParam.ioReqCount = count;
    pb.ioParam.ioPosMode = fsAtMark;
    pb.ioParam.ioPosOffset = 0;
    PBWriteSync(&pb);
}

/*
 * Copies a field, escaping what the record format cannot carry literally:
 * tabs and line ends, and the backslash that escapes them, as C writes them.
 */
static char *probeEscape(char *out, const char *in)
{
    for (; *in; in++) {
        switch (*in) {
        case '\\': *out++ = '\\'; *out++ = '\\'; break;
        case '\t': *out++ = '\\'; *out++ = 't';  break;
        case '\r': *out++ = '\\'; *out++ = 'r';  break;
        case '\n': *out++ = '\\'; *out++ = 'n';  break;
        default:   *out++ = *in;                 break;
        }
    }
    *out = '\0';
    return out;
}

/* Writes one record. */
static void probe(const char *function, const char *args, const char *result)
{
    static char line[5200];
    char *p = line;

    p = probeEscape(p, function);
    *p++ = '\t';
    p = probeEscape(p, args);
    *p++ = '\t';
    p = probeEscape(p, result);
    *p++ = '\r';
    probeWrite(line, p - line);
}

/* Closes the file and flushes the volume, so the recorder reads it whole
 * from the disk image. */
static void probeClose(void)
{
    ParamBlockRec pb;

    if (!probeRef)
        return;
    pb.ioParam.ioCompletion = 0;
    pb.ioParam.ioRefNum = probeRef;
    PBCloseSync(&pb);
    probeRef = 0;

    pb.ioParam.ioCompletion = 0;
    pb.ioParam.ioNamePtr = 0;
    pb.ioParam.ioVRefNum = 0;
    PBFlushVolSync(&pb);
}

/*
 * Ends the probe: a last record, `probe end ok`, which record.mjs looks for
 * to know the run finished (and does not put in the fixture), the file
 * closed, and the machine shut down -- `_ShutDown` with ShutDwnPower's
 * selector. The probe is the volume's shell (oracle/README.md, stage 4), so
 * it must not return to it: the System would launch it again, and the file
 * would be rewritten as the emulator stopped.
 */
static void probeEnd(void)
{
    probe("probe", "end", "ok");
    probeClose();
    ShutDwnPower();
    for (;;)
        ;
}

/* Formats a signed number, without the C library's sprintf: one less
 * library between the probe and what it measures. */
static char *probeNumber(char *out, long n)
{
    char digits[12];
    int i = 0;
    unsigned long u = n < 0 ? -(unsigned long)n : (unsigned long)n;

    do {
        digits[i++] = '0' + (char)(u % 10);
        u /= 10;
    } while (u);
    if (n < 0)
        *out++ = '-';
    while (i)
        *out++ = digits[--i];
    *out = '\0';
    return out;
}

#endif
