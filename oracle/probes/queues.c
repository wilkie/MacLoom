/*
 * Enqueue ($A96F) and Dequeue ($A96E) on a queue of the probe's own:
 * three elements a, b and c, each 8 bytes, its link $EEEEEEEE before;
 * one, x, never queued.
 *
 * Each record's result is the call's answer (Dequeue's; 0 for Enqueue),
 * then the queue's head and tail and each element's link, as letters
 * ("-" for nil, "?" for anything else).
 */

#include "probe.h"

static QHdr q;
typedef struct Elem {
    void *link;
    short type;
    short data;
} Elem;

static Elem e[4];

static char letter(void *p)
{
    short i;

    if (p == 0)
        return '-';
    for (i = 0; i < 4; i++)
        if (p == (void *)&e[i])
            return "abcx"[i];
    return '?';
}

static void show(const char *fn, const char *args, OSErr err)
{
    char *p = probeResult;
    short i;

    p = probeNumber(p, err);
    *p++ = ' ';
    *p++ = letter(q.qHead);
    *p++ = letter(q.qTail);
    *p++ = ' ';
    for (i = 0; i < 4; i++)
        *p++ = letter(e[i].link);
    *p = '\0';
    probe(fn, args, probeResult);
}

int main(void)
{
    short i;

    probeInitToolbox();
    probeOpen("\pqueues.out");

    q.qFlags = 0;
    q.qHead = 0;
    q.qTail = 0;
    for (i = 0; i < 4; i++)
        e[i].link = (void *)0xEEEEEEEE;

    Enqueue((QElemPtr)&e[0], &q);
    show("enqueue", "a", 0);
    Enqueue((QElemPtr)&e[1], &q);
    show("enqueue", "b", 0);
    Enqueue((QElemPtr)&e[2], &q);
    show("enqueue", "c", 0);
    show("dequeue", "b", Dequeue((QElemPtr)&e[1], &q));
    show("dequeue", "x", Dequeue((QElemPtr)&e[3], &q));
    show("dequeue", "c", Dequeue((QElemPtr)&e[2], &q));
    show("dequeue", "a", Dequeue((QElemPtr)&e[0], &q));
    show("dequeue", "a again", Dequeue((QElemPtr)&e[0], &q));
    Enqueue((QElemPtr)&e[1], &q);
    show("enqueue", "b after", 0);
    probeEnd();
    return 0;
}
