/*
 * How many sound channels the Plus's Sound Manager gives, and of which
 * synthesizers: `SndNewChannel` asked again and again, none disposed of
 * within a run, each answer recorded; then all disposed of.
 *
 * * `new` args the run and the attempt, then the synthesizer and init: the
 *   OSErr.
 *   - run `sampled`: `sampledSynth` (5), `initMono` ($80), four times --
 *     as Richard's Curling Game asks, twice;
 *   - run `square`: `squareWaveSynth` (1), init 0, four times;
 *   (`waveTableSynth`, 3, is not asked: its channel made, the Mac hangs
 *   before the probe's next record.)
 *   - run `mixed`: square, then sampled twice;
 *   - run `none`: synthesizer 0, init 0, twice.
 * * `dispose` args the run: the OSErr of the last disposal, the channels
 *   disposed of quietly.
 */

#include "probe.h"
#include <Sound.h>

/* The synthesizers and init options by number, as Inside Macintosh V-475
 * gives them. */
#define SQUARE 1
#define SAMPLED 5
#define MONO 0x80L

static SndChannelPtr channels[4];

static void attempt(const char *run, int n, short synth, long init)
{
    OSErr err;
    char *p;

    channels[n] = 0;
    err = SndNewChannel(&channels[n], synth, init, 0);
    if (err != noErr)
        channels[n] = 0;
    p = probeArgs;
    while (*run)
        *p++ = *run++;
    *p++ = ',';
    p = probeNumber(p, n);
    *p++ = ',';
    p = probeNumber(p, synth);
    *p++ = ',';
    probeNumber(p, init);
    probeNumber(probeResult, err);
    probe("new", probeArgs, probeResult);
}

static void disposeAll(const char *run)
{
    OSErr err = noErr;
    int n;

    for (n = 0; n < 4; n++)
        if (channels[n]) {
            err = SndDisposeChannel(channels[n], true);
            channels[n] = 0;
        }
    probeNumber(probeResult, err);
    probe("dispose", run, probeResult);
}

int main(void)
{
    int n;

    probeInitToolbox();
    probeOpen("\psndchannels.out");
    for (n = 0; n < 4; n++)
        attempt("sampled", n, SAMPLED, MONO);
    disposeAll("sampled");
    for (n = 0; n < 4; n++)
        attempt("square", n, SQUARE, 0);
    disposeAll("square");
    attempt("mixed", 0, SQUARE, 0);
    attempt("mixed", 1, SAMPLED, MONO);
    attempt("mixed", 2, SAMPLED, MONO);
    disposeAll("mixed");
    attempt("none", 0, 0, 0);
    attempt("none", 1, 0, 0);
    disposeAll("none");
    probeEnd();
    return 0;
}
