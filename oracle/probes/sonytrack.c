/*
 * Where the boot floppy's head is as a program starts, and after each of
 * the Toolbox's initialisations: the track `DriveStatus` (the floppy
 * driver's Status, csCode 8) gives for drive 1, read before anything and
 * after each call -- what each reads of the System file moves the head.
 *
 * * `track` args the step (`start`, then each call's name): the track.
 */

#include "probe.h"
#include <string.h>

static short tracks[8];

static short track(void)
{
    CntrlParam pb;

    memset(&pb, 0, sizeof pb);
    pb.ioCRefNum = -5;
    pb.ioVRefNum = 1;
    pb.csCode = 8;
    PBStatusSync((ParmBlkPtr)&pb);
    return *(short *)pb.csParam;
}

int main(void)
{
    static const char *const steps[] = {
        "start", "InitGraf", "InitFonts", "InitWindows", "InitMenus",
        "TEInit", "InitDialogs", "InitCursor"
    };
    int i;

    tracks[0] = track();
    InitGraf(&qd.thePort);
    tracks[1] = track();
    InitFonts();
    tracks[2] = track();
    InitWindows();
    tracks[3] = track();
    InitMenus();
    tracks[4] = track();
    TEInit();
    tracks[5] = track();
    InitDialogs(0);
    tracks[6] = track();
    InitCursor();
    tracks[7] = track();
    probeOpen("\psonytrack.out");
    for (i = 0; i < 8; i++) {
        probeNumber(probeResult, tracks[i]);
        probe("track", steps[i], probeResult);
    }
    probeEnd();
    return 0;
}
