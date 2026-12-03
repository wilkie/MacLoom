/*
 * Date2Secs ($A9C7): a date-time record as seconds since 1904, in range
 * and out of it -- a day 0, a month 0 or 13, an hour 25, a minute 75, a
 * year before 1904 -- each answered in hex.
 *
 * * `secs` args the record (year month day hour minute second).
 */

#include "probe.h"

static const short dates[][6] = {
    {1904, 1, 1, 0, 0, 0},
    {1904, 3, 1, 0, 0, 0},
    {1990, 7, 4, 13, 45, 30},
    {2000, 2, 29, 23, 59, 59},
    {2040, 2, 6, 6, 28, 15},
    {1993, 0, 15, 0, 0, 0},
    {1993, 13, 15, 0, 0, 0},
    {1993, 6, 0, 0, 0, 0},
    {1993, 6, 40, 25, 75, 90},
    {1900, 1, 1, 0, 0, 0},
    {1993, 6, 15, 1200, 0, 0},
    {1993, -2, 15, 0, 0, 0},
};

int main(void)
{
    DateTimeRec d;
    unsigned long s;
    short i, k;
    char *p;

    probeInitToolbox();
    probeOpen("\pdate2secs.out");
    for (i = 0; i < (short)(sizeof dates / sizeof dates[0]); i++) {
        d.year = dates[i][0];
        d.month = dates[i][1];
        d.day = dates[i][2];
        d.hour = dates[i][3];
        d.minute = dates[i][4];
        d.second = dates[i][5];
        d.dayOfWeek = 0;
        DateToSeconds(&d, &s);
        p = probeArgs;
        for (k = 0; k < 6; k++) {
            if (k)
                *p++ = ' ';
            p = probeNumber(p, dates[i][k]);
        }
        *p = '\0';
        p = probeHex(probeResult, s, 8);
        *p = '\0';
        probe("secs", probeArgs, probeResult);
    }
    probeEnd();
    return 0;
}
