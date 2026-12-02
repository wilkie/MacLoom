/*
 * The Time Manager on the Plus under System 6.0.8: InsTime ($A058),
 * InsXTime ($A458), PrimeTime ($A05A), RmvTime ($A059) -- Kagi's register
 * programs install a task with InsXTime for their cursor. The task's
 * routine (assembly below) records, in the words after its TMTask, the
 * tick it ran at, how often, its qType then, whether A0 was the routine,
 * and its tmWakeUp; and primes the task again where asked.
 *
 * Each case's args `<case>:<x>` (x 1 for InsXTime, 0 for InsTime), its
 * result the fields `,` between:
 * * `fire:<count>`: installed and primed with the count (ms, or -µs), from
 *   the start of a tick: the ticks until it ran (-1 for none in 150), times
 *   run, qType after installing, after priming (its active bit masked for
 *   counts 0 and -1, a race), and as it ran (hex), A0
 *   the routine (1/0), tmWakeUp set (1/0), qType and tmCount after; then
 *   RmvTime: qType and tmCount.
 * * `remove`: primed 1000 ms, removed 10 ticks later: qType, tmCount
 *   (-µs, given in ms rounded); and
 *   times run 70 ticks later.
 * * `periodic:<count>`: primed again by its routine each time, 60 ticks:
 *   times run; then removed.
 * * `noprime`: installed alone, 20 ticks: times run; qType.
 * * `twice`: primed 1000 ms, then at once 100 ms: the ticks until it ran,
 *   and times run in 90.
 * * `d0`: D0 after each trap, as `ins,prime,rmv` (hex), D0 set to $5A5A
 *   before.
 */

#include "probe.h"

typedef struct {
    QElemPtr qLink;
    short qType;
    void *tmAddr;
    long tmCount;
    long tmWakeUp;
    long tmReserved;
    long fireTicks;   /* 22 */
    short fires;      /* 26 */
    short firedType;  /* 28 */
    long a0;          /* 30 */
    long wake;        /* 34 */
    long reprime;     /* 38 */
} Task;

extern void taskProc(void);
__asm__(
    "\t.text\n\t.globl taskProc\ntaskProc:\n"
    "\tmove.l 0x16A.w,22(%a1)\n"
    "\taddq.w #1,26(%a1)\n"
    "\tmove.w 4(%a1),28(%a1)\n"
    "\tmove.l %a0,30(%a1)\n"
    "\tmove.l 14(%a1),34(%a1)\n"
    "\tmove.l 38(%a1),%d0\n"
    "\tbeq.s 1f\n"
    "\tmove.l %a1,%a0\n"
    "\t.short 0xA05A\n"
    "1:\trts\n");

static long ins(Task *t, int x)
{
    register long d0 __asm__("d0") = 0x5A5A;
    register Task *a0 __asm__("a0") = t;

    if (x)
        __asm__ volatile(".short 0xA458" : "+r"(d0), "+r"(a0) : : "d1", "d2", "a1", "cc", "memory");
    else
        __asm__ volatile(".short 0xA058" : "+r"(d0), "+r"(a0) : : "d1", "d2", "a1", "cc", "memory");
    return d0;
}

static long prime(Task *t, long count)
{
    register long d0 __asm__("d0") = count;
    register Task *a0 __asm__("a0") = t;

    __asm__ volatile(".short 0xA05A" : "+r"(d0), "+r"(a0) : : "d1", "d2", "a1", "cc", "memory");
    return d0;
}

static long rmv(Task *t)
{
    register long d0 __asm__("d0") = 0x5A5A;
    register Task *a0 __asm__("a0") = t;

    __asm__ volatile(".short 0xA059" : "+r"(d0), "+r"(a0) : : "d1", "d2", "a1", "cc", "memory");
    return d0;
}

static Task task;

static void fresh(void)
{
    char *p = (char *)&task;
    unsigned i;

    for (i = 0; i < sizeof task; i++)
        p[i] = 0;
    task.tmAddr = (void *)taskProc;
}

/* The start of a tick. */
static long sync(void)
{
    long t = TickCount();

    while (TickCount() == t)
        ;
    return t + 1;
}

static void waitUntil(long t)
{
    while (TickCount() < t)
        ;
}

static char *num(char *p, long n)
{
    p = probeNumber(p, n);
    *p++ = ',';
    return p;
}

static char *hex(char *p, long n, int digits)
{
    p = probeHex(p, n, digits);
    *p++ = ',';
    return p;
}

static void args(const char *name, int x, long n, int withN)
{
    char *a = probeArgs;

    while (*name)
        *a++ = *name++;
    if (withN) {
        *a++ = ':';
        a = probeNumber(a, n);
    }
    *a++ = ':';
    probeNumber(a, x);
}

static void fire(int x, long count)
{
    char *p = probeResult;
    short qIns, qPrime;
    long t0, t;

    fresh();
    ins(&task, x);
    qIns = task.qType;
    t0 = sync();
    prime(&task, count);
    qPrime = task.qType;
    /* Primed for under a few µs, whether it has run by now is a race:
     * two recordings disagree. Its active bit is not reported. */
    if (count == 0 || count == -1)
        qPrime &= ~0x8000;
    do
        t = TickCount();
    while (!task.fires && t - t0 < 150);
    p = num(p, task.fires ? task.fireTicks - t0 : -1);
    p = num(p, task.fires);
    p = hex(p, (unsigned short)qIns, 4);
    p = hex(p, (unsigned short)qPrime, 4);
    p = hex(p, (unsigned short)task.firedType, 4);
    p = num(p, task.a0 == (long)taskProc);
    p = num(p, task.wake != 0);
    p = hex(p, (unsigned short)task.qType, 4);
    p = num(p, task.tmCount);
    rmv(&task);
    p = hex(p, (unsigned short)task.qType, 4);
    probeNumber(p, task.tmCount);
    args("fire", x, count, 1);
    probe("fire", probeArgs, probeResult);
}

static void removeCase(int x)
{
    char *p = probeResult;
    long t0;

    fresh();
    ins(&task, x);
    t0 = sync();
    prime(&task, 1000);
    waitUntil(t0 + 10);
    rmv(&task);
    p = hex(p, (unsigned short)task.qType, 4);
    /* In ms, rounded: the Mac's own runs differ by some 40 µs. */
    p = num(p, task.tmCount < 0 ? -((500 - task.tmCount) / 1000) : task.tmCount);
    waitUntil(t0 + 80);
    probeNumber(p, task.fires);
    args("remove", x, 0, 0);
    probe("remove", probeArgs, probeResult);
}

static void periodic(int x, long count)
{
    long t0;

    fresh();
    task.reprime = count;
    ins(&task, x);
    t0 = sync();
    prime(&task, count);
    waitUntil(t0 + 60);
    rmv(&task);
    probeNumber(probeResult, task.fires);
    args("periodic", x, count, 1);
    probe("periodic", probeArgs, probeResult);
}

static void noprime(int x)
{
    char *p = probeResult;
    long t0;

    fresh();
    ins(&task, x);
    t0 = sync();
    waitUntil(t0 + 20);
    p = num(p, task.fires);
    probeHex(p, (unsigned short)task.qType, 4);
    rmv(&task);
    args("noprime", x, 0, 0);
    probe("noprime", probeArgs, probeResult);
}

static void twice(int x)
{
    char *p = probeResult;
    long t0;

    fresh();
    ins(&task, x);
    t0 = sync();
    prime(&task, 1000);
    prime(&task, 100);
    waitUntil(t0 + 90);
    p = num(p, task.fires ? task.fireTicks - t0 : -1);
    probeNumber(p, task.fires);
    rmv(&task);
    args("twice", x, 0, 0);
    probe("twice", probeArgs, probeResult);
}

static void d0Case(int x)
{
    char *p = probeResult;

    fresh();
    p = hex(p, ins(&task, x), 8);
    p = hex(p, prime(&task, 2000), 8);
    probeHex(p, rmv(&task), 8);
    args("d0", x, 0, 0);
    probe("d0", probeArgs, probeResult);
}

int main(void)
{
    static const long counts[] = { 0, 1, 16, 17, 100, 500, 1000, -1, -1000, -20000, -100000 };
    int x;
    unsigned i;

    probeInitToolbox();
    probeOpen("\ptimemgr.out");
    for (x = 0; x <= 1; x++) {
        for (i = 0; i < sizeof counts / sizeof counts[0]; i++)
            fire(x, counts[i]);
        removeCase(x);
        periodic(x, 50);
        periodic(x, 100);
        periodic(x, -50000);
        noprime(x);
        twice(x);
        d0Case(x);
    }
    probeEnd();
    return 0;
}
