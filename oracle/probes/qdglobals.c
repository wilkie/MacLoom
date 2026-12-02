/*
 * QuickDraw's globals after InitGraf, and a GrafPort after OpenPort.
 *
 * * `globals`: InitGraf alone (no other manager started), then each of the
 *   globals below thePort, as hex: randSeed, screenBits, arrow, dkGray,
 *   ltGray, gray, black, white. `thePort` itself is recorded as what it
 *   points at: nil, the probe's port, or something else.
 * * `port`: OpenPort on a GrafPort of the probe's own, then its 108 bytes
 *   as hex, the two region handles (visRgn at 24, clipRgn at 28) written
 *   as `........`; and the regions they hold, as rgnprobe.h writes them.
 *   `thePort` after.
 * * `started`: thePort after InitFonts, InitWindows, InitMenus, TEInit,
 *   InitDialogs and InitCursor -- whether starting the Toolbox moves it.
 */

#include "rgnprobe.h"

static GrafPort port;

static void hex(const char *function, const char *args, const void *at, short length)
{
    const unsigned char *bytes = at;
    char *p = probeResult;
    short i;

    for (i = 0; i < length; i++)
        p = probeHex(p, bytes[i], 2);
    probe(function, args, probeResult);
}

static void thePortIs(const char *function)
{
    const char *what = qd.thePort == 0 ? "nil" : qd.thePort == &port ? "port" : "other";

    probe(function, "thePort", what);
}

int main(void)
{
    char *p;
    short i;
    const unsigned char *bytes;

    InitGraf(&qd.thePort);

    /* Records are kept in memory until the file is opened: opening it
     * starts nothing of QuickDraw's, but the order is kept plain. */
    probeOpen("\pqdglobals.out");

    thePortIs("globals");
    hex("globals", "randSeed", &qd.randSeed, sizeof qd.randSeed);
    hex("globals", "screenBits", &qd.screenBits, sizeof qd.screenBits);
    hex("globals", "arrow", &qd.arrow, sizeof qd.arrow);
    hex("globals", "dkGray", &qd.dkGray, sizeof qd.dkGray);
    hex("globals", "ltGray", &qd.ltGray, sizeof qd.ltGray);
    hex("globals", "gray", &qd.gray, sizeof qd.gray);
    hex("globals", "black", &qd.black, sizeof qd.black);
    hex("globals", "white", &qd.white, sizeof qd.white);

    OpenPort(&port);
    bytes = (const unsigned char *)&port;
    p = probeResult;
    for (i = 0; i < (short)sizeof port; i++) {
        if (i >= 24 && i < 32) {
            *p++ = '.';
            *p++ = '.';
        } else {
            p = probeHex(p, bytes[i], 2);
        }
    }
    *p = '\0';
    probe("port", "bytes", probeResult);
    rgnRecord("port", "visRgn", port.visRgn);
    rgnRecord("port", "clipRgn", port.clipRgn);
    thePortIs("port");

    InitFonts();
    InitWindows();
    InitMenus();
    TEInit();
    InitDialogs(0);
    InitCursor();
    thePortIs("started");

    probeEnd();
    return 0;
}
