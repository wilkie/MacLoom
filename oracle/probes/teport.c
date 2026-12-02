/*
 * What TextEdit leaves in the port's text settings: a record made with the
 * port in Geneva (1) 9 plain, the port then set to Chicago 12 bold,
 * outline and shadow, as NetTrek has it -- and the port's txFont, txFace,
 * txSize and txMode read back after each TextEdit call.
 *
 * * `port` args the call: txFont, txFace, txSize, txMode after it.
 */

#include "probe.h"

static WindowPtr w;

static void reset(void)
{
    TextFont(0);
    TextFace(bold | outline | shadow);
    TextSize(12);
    TextMode(srcBic);
}

static void after(const char *call)
{
    char *p = probeNumber(probeResult, w->txFont);

    *p++ = ',';
    p = probeNumber(p, w->txFace);
    *p++ = ',';
    p = probeNumber(p, w->txSize);
    *p++ = ',';
    probeNumber(p, w->txMode);
    probe("port", call, probeResult);
    reset();
}

int main(void)
{
    Rect bounds, dest;
    TEHandle te;
    long until;

    probeInitToolbox();
    probeOpen("\pteport.out");
    SetRect(&bounds, 40, 60, 300, 200);
    w = NewWindow(0, &bounds, (ConstStringPtr)"\pTE", true, 2, (WindowPtr)-1L, false, 0);
    SetPort(w);
    TextFont(1);
    TextSize(9);
    TextFace(0);
    SetRect(&dest, 10, 10, 200, 40);
    te = TENew(&dest, &dest);
    reset();
    after("start");
    TESetText("Galactica", 9, te);
    after("TESetText");
    TEUpdate(&dest, te);
    after("TEUpdate");
    TEActivate(te);
    after("TEActivate");
    until = TickCount() + 40;
    while (TickCount() < until)
        TEIdle(te);
    after("TEIdle");
    TESetSelect(0, 3, te);
    after("TESetSelect");
    TEKey('x', te);
    after("TEKey");
    TEInsert("ab", 2, te);
    after("TEInsert");
    TEDelete(te);
    after("TEDelete");
    TECalText(te);
    after("TECalText");
    TEDeactivate(te);
    after("TEDeactivate");
    TEDispose(te);
    after("TEDispose");
    probeEnd();
    return 0;
}
