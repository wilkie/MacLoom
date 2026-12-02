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
 * Lines end in a carriage return, as Mac text does.
 *
 * The records are kept in the probe's own memory, and handed over through
 * low memory: ApplScratch ($0A78), the twelve bytes kept for applications,
 * holds 'PRBE', the records' address, and their length, written afresh
 * after every record. The recorder reads them out of the emulated Mac's RAM
 * as it stops (scripts/oracle/dump-records.lua), and MacLoom's replay out
 * of its own. Not through a file: MAME loses the last sector of some
 * floppy tracks the Mac writes (oracle/README.md, "Records through
 * memory"), and the File Manager is better measured by probes of its own
 * than relied on by all of them.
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
/* The result field, in the probe's heap (probeOpen): a drawing's bitmap in
 * hex outgrows the 32K a probe's globals can hold. */
#define PROBE_RESULT 32768L
char *probeResult = 0;
static char *probeLine = 0;

/* The records, and where they are told of. */
#define PROBE_CAPACITY (1536L * 1024L)
#define PROBE_TAG 0x50524245L /* 'PRBE' */

static char *probeBuffer = 0;
static long probeLength = 0;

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

/* ApplScratch made to tell of the records as they are now. */
static void probePublish(void)
{
    volatile long *scratch = (volatile long *)0x0A78L;

    /* Laundered, so the compiler sees no fixed address to judge the size
     * of: low memory is the Mac's, and is there. */
    __asm__("" : "+a"(scratch));

    scratch[0] = PROBE_TAG;
    scratch[1] = (long)probeBuffer;
    scratch[2] = probeLength;
}

/*
 * Input: a timeline of mouse and keyboard actions, each at its tick after
 * the timeline starts, played on the hardware -- by the recorder
 * (scripts/oracle/dump-records.lua), and by MacLoom's own -- not posted as
 * events, so the System makes its events from them as it would from a
 * hand. While a timeline plays, ApplScratch holds 'PRBI' and its address
 * in place of the records': a probe records nothing between
 * probeInputStart and probeInputWait.
 *
 * The player sets `start` to Ticks and `state` to 1 as it begins, and
 * `state` to 2 once every step is done.
 */
#define PROBE_INPUT_TAG 0x50524249L /* 'PRBI' */

enum {
    PROBE_MOVE = 1, /* the mouse to (a, b): v, h, global */
    PROBE_DOWN,     /* the button down */
    PROBE_UP,       /* and up */
    PROBE_KEY_DOWN, /* key a down */
    PROBE_KEY_UP    /* and up */
};

/* Keys, by number: the recorder's table and MacLoom's (`devices`) name the
 * same keys by these. */
enum {
    PROBE_KEY_A = 1,
    PROBE_KEY_Q,
    PROBE_KEY_RETURN,
    PROBE_KEY_SHIFT,
    PROBE_KEY_COMMAND,
    PROBE_KEY_OPTION,
    PROBE_KEY_SPACE,
    PROBE_KEY_1,
    PROBE_KEY_BACKSPACE,
    PROBE_KEY_TAB,
    PROBE_KEY_O,
    PROBE_KEY_N,
    PROBE_KEY_S,
    PROBE_KEY_W
};

typedef struct {
    short tick, kind, a, b;
} ProbeStep;

typedef struct {
    short count;
    volatile short state;
    volatile long start;
    ProbeStep steps[64];
} ProbeTimeline;

/* Starts a timeline playing. */
static void probeInputStart(ProbeTimeline *t)
{
    volatile long *scratch = (volatile long *)0x0A78L;

    __asm__("" : "+a"(scratch));
    t->state = 0;
    t->start = 0;
    scratch[0] = PROBE_INPUT_TAG;
    scratch[1] = (long)t;
    scratch[2] = 0;
}

/* Whether the timeline has played to its end; once it has, the records are
 * told of again. */
static Boolean probeInputDone(ProbeTimeline *t)
{
    if (t->state != 2)
        return false;
    probePublish();
    return true;
}

/* Makes room for the records. `name` is the probe's, a Pascal string
 * ("\pname.out"), kept for the record of what the probe is; the recorder
 * names its fixture itself. */
static void probeOpen(const char *name)
{
    (void)name;
    probeResult = NewPtr(PROBE_RESULT);
    probeLine = NewPtr(2 * PROBE_RESULT + 1024);
    probeBuffer = NewPtr(PROBE_CAPACITY);
    probeLength = 0;
    probePublish();
}

static void probeWrite(const char *bytes, long count)
{
    long i;

    if (!probeBuffer || probeLength + count > PROBE_CAPACITY)
        return;
    for (i = 0; i < count; i++)
        probeBuffer[probeLength + i] = bytes[i];
    probeLength += count;
    probePublish();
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
    char *line = probeLine;
    char *p = line;

    p = probeEscape(p, function);
    *p++ = '\t';
    p = probeEscape(p, args);
    *p++ = '\t';
    p = probeEscape(p, result);
    *p++ = '\r';
    probeWrite(line, p - line);
}

/* The records are complete: told of once more. */
static void probeClose(void)
{
    probePublish();
}

/*
 * Ends the probe: a last record, `probe end ok`, which the recorder looks
 * for to know the run finished (and does not put in the fixture), and the
 * machine shut down -- `_ShutDown` with ShutDwnPower's selector. The probe
 * is the volume's startup program (oracle/README.md, stage 4), so it must
 * not return: the System would launch it again, and its records begin
 * afresh as the emulator stopped.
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

/* Formats `digits` hexadecimal digits of n, upper case, no prefix. */
static char *probeHex(char *out, unsigned long n, int digits)
{
    static const char hex[] = "0123456789ABCDEF";
    int i;

    for (i = digits - 1; i >= 0; i--)
        *out++ = hex[(n >> (4 * i)) & 15];
    *out = '\0';
    return out;
}

#endif
