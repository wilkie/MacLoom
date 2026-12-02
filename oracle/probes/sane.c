/*
 * SANE: the floating-point package (`_FP68K`, `PACK 4`), a Plus's own from
 * its ROM, on a grid of values -- every operation, rounding direction and
 * precision, every format's conversions, and binary to decimal and back.
 *
 * Each operation is called as SANE's macros call it (SANEMacs.a): the
 * operands' addresses pushed, source first, destination on top, then the
 * opcode word -- its operation in the low bits, the source's format (or,
 * for conversions from extended and decimal to binary, the destination's)
 * in bits 11 to 13. The environment is set before each (rounding direction
 * and precision as the record says, no exception flags) and read after.
 *
 * Every record's result: the destination's bytes after (hex), then the
 * environment word, the condition codes (the low byte of SR) and D0's low
 * word, each in hex, space-separated.
 *
 * * `bin:<op>`: args `i,j` -- the destination value i, the source j, from
 *   `values` below; op add, sub, mul, div, rem, cmp, cpx, next, cpysgn.
 *   After `next` and `cpysgn`, a `src` record: the source after, which
 *   they change and not the destination.
 * * `round:<op>`: args `r,p,i,j` -- the same, rounding direction r (0 to
 *   nearest, 1 upward, 2 downward, 3 toward zero), precision p (0
 *   extended, 1 double, 2 single).
 * * `un:<op>`: args `i` -- sqrt, rti, tti, logb, neg, abs; `class`, the
 *   destination a 16-bit integer.
 * * `scalb`: args `i,n`.
 * * `x2z:<fmt>`: args `r,i` -- value i converted to dbl, sgl, int, lng,
 *   comp, rounding r.
 * * `z2x:<fmt>`: args `k` -- the k-th value of that format converted to
 *   extended.
 * * `b2d`: args `i,style,digits` -- the decimal record (26 bytes).
 * * `d2b:<fmt>`: args `k,r` -- the k-th decimal record converted, to ext
 *   or dbl.
 */

#include "probe.h"

typedef unsigned char Ext[10];

static const Ext values[] = {
    {0x00, 0x00, 0, 0, 0, 0, 0, 0, 0, 0},                          /*  0  +0 */
    {0x80, 0x00, 0, 0, 0, 0, 0, 0, 0, 0},                          /*  1  -0 */
    {0x3F, 0xFF, 0x80, 0, 0, 0, 0, 0, 0, 0},                       /*  2  1 */
    {0xBF, 0xFF, 0x80, 0, 0, 0, 0, 0, 0, 0},                       /*  3  -1 */
    {0x40, 0x00, 0x80, 0, 0, 0, 0, 0, 0, 0},                       /*  4  2 */
    {0x40, 0x00, 0xC0, 0, 0, 0, 0, 0, 0, 0},                       /*  5  3 */
    {0x3F, 0xFB, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCD},  /*  6  0.1 */
    {0x40, 0x00, 0xC9, 0x0F, 0xDA, 0xA2, 0x21, 0x68, 0xC2, 0x35},  /*  7  pi */
    {0xC0, 0x20, 0x95, 0x02, 0xF9, 0x00, 0, 0, 0, 0},              /*  8  -1e10 */
    {0x7F, 0xFE, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF},  /*  9  largest */
    {0x00, 0x01, 0x80, 0, 0, 0, 0, 0, 0, 0},                       /* 10  least normal */
    {0x00, 0x00, 0, 0, 0, 0, 0, 0, 0, 0x01},                       /* 11  least denormal */
    {0x7F, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0},                          /* 12  +inf */
    {0xFF, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0},                          /* 13  -inf */
    {0x7F, 0xFF, 0x40, 0x11, 0, 0, 0, 0, 0, 0},                    /* 14  quiet NaN */
    {0x7F, 0xFF, 0x40, 0x04, 0, 0, 0, 0, 0, 0},                    /* 15  another */
    {0x7F, 0xFF, 0x20, 0, 0, 0, 0, 0, 0, 0},                       /* 16  signaling NaN */
    {0x00, 0x00, 0x30, 0, 0, 0, 0, 0, 0, 0},                       /* 17  a denormal */
    {0x3F, 0xFF, 0x80, 0, 0, 0, 0, 0, 0, 0x01},                    /* 18  1 + 2^-63 */
    {0x40, 0x00, 0x40, 0, 0, 0, 0, 0, 0, 0},                       /* 19  unnormal */
};
#define NVALUES (sizeof values / sizeof values[0])

static unsigned short env;
static unsigned short sr, d0;

/* `_FP68K` with one, two or three operand addresses (the first pushed
 * first); the condition codes and D0 after. */
static void fp(unsigned short op, void *a, void *b, void *c)
{
    unsigned short s, r;

    if (c) {
        __asm__ volatile(
            "move.l %2,-(%%sp)\n\tmove.l %3,-(%%sp)\n\tmove.l %4,-(%%sp)\n\t"
            "move.w %5,-(%%sp)\n\tmove.l #0x5A5A5A5A,%%d0\n\t.short 0xA9EB\n\t"
            "move.w %%sr,%0\n\tmove.w %%d0,%1"
            : "=&d"(s), "=&d"(r)
            : "a"(a), "a"(b), "a"(c), "d"(op)
            : "d0", "d1", "d2", "a0", "a1", "memory", "cc");
    } else if (b) {
        __asm__ volatile(
            "move.l %2,-(%%sp)\n\tmove.l %3,-(%%sp)\n\t"
            "move.w %4,-(%%sp)\n\tmove.l #0x5A5A5A5A,%%d0\n\t.short 0xA9EB\n\t"
            "move.w %%sr,%0\n\tmove.w %%d0,%1"
            : "=&d"(s), "=&d"(r)
            : "a"(a), "a"(b), "d"(op)
            : "d0", "d1", "d2", "a0", "a1", "memory", "cc");
    } else {
        __asm__ volatile(
            "move.l %2,-(%%sp)\n\t"
            "move.w %3,-(%%sp)\n\tmove.l #0x5A5A5A5A,%%d0\n\t.short 0xA9EB\n\t"
            "move.w %%sr,%0\n\tmove.w %%d0,%1"
            : "=&d"(s), "=&d"(r)
            : "a"(a), "d"(op)
            : "d0", "d1", "d2", "a0", "a1", "memory", "cc");
    }
    sr = s & 0xFF;
    d0 = r;
}

static void set_env(short round, short precision)
{
    env = (unsigned short)((round << 13) | (precision << 5));
    fp(0x0001, &env, 0, 0);
}

static unsigned short get_env(void)
{
    unsigned short e = 0;

    fp(0x0003, &e, 0, 0);
    return e;
}

static void copy(void *to, const void *from, short n)
{
    short i;

    for (i = 0; i < n; i++)
        ((unsigned char *)to)[i] = ((const unsigned char *)from)[i];
}

/* The record: `n` bytes at `p`, then the environment, CCR and D0. */
static void record(const char *function, const char *args, const void *p, short n)
{
    unsigned short s = sr, r = d0, e = get_env();
    char *q = probeResult;
    short i;

    for (i = 0; i < n; i++)
        q = probeHex(q, ((const unsigned char *)p)[i], 2);
    *q++ = ' ';
    q = probeHex(q, e, 4);
    *q++ = ' ';
    q = probeHex(q, s, 2);
    *q++ = ' ';
    q = probeHex(q, r, 4);
    probe(function, args, probeResult);
}

static char *args(char *p, long a, long b, long c, long d, short n)
{
    long v[4];
    short i;

    v[0] = a;
    v[1] = b;
    v[2] = c;
    v[3] = d;
    for (i = 0; i < n; i++) {
        if (i)
            *p++ = ',';
        p = probeNumber(p, v[i]);
    }
    *p = '\0';
    return p;
}

static const struct {
    const char *name;
    unsigned short op;
} binaries[] = {
    {"bin:add", 0x0000}, {"bin:sub", 0x0002}, {"bin:mul", 0x0004}, {"bin:div", 0x0006},
    {"bin:rem", 0x000C}, {"bin:cmp", 0x0008}, {"bin:cpx", 0x000A}, {"bin:next", 0x0013},
    {"bin:cpysgn", 0x0011},
};

static const struct {
    const char *name;
    unsigned short op;
} unaries[] = {
    {"un:sqrt", 0x0012}, {"un:rti", 0x0014}, {"un:tti", 0x0016}, {"un:logb", 0x001A},
    {"un:neg", 0x000D}, {"un:abs", 0x000F},
};

/* The pairs (destination, source) tried in every rounding. */
static const short rounded[][2] = {
    {2, 5}, {3, 5}, {7, 7}, {6, 5}, {18, 5}, {9, 9}, {10, 6}, {11, 6}, {17, 6}, {6, 7}, {8, 6},
};

static const struct {
    const char *name;
    unsigned short op;
    short size;
} formats[] = {
    {"dbl", 0x0800, 8}, {"sgl", 0x1000, 4}, {"int", 0x2000, 2}, {"lng", 0x2800, 4}, {"comp", 0x3000, 8},
};

/* Values of each format, for `z2x`. */
static const unsigned char doubles[][8] = {
    {0, 0, 0, 0, 0, 0, 0, 0}, {0x80, 0, 0, 0, 0, 0, 0, 0}, {0x3F, 0xF0, 0, 0, 0, 0, 0, 0},
    {0x3F, 0xB9, 0x99, 0x99, 0x99, 0x99, 0x99, 0x9A}, {0x7F, 0xEF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF},
    {0, 0, 0, 0, 0, 0, 0, 1}, {0x7F, 0xF0, 0, 0, 0, 0, 0, 0}, {0x7F, 0xF8, 0, 0, 0, 0, 0, 0},
    {0x7F, 0xF0, 0, 0, 0, 0, 0, 1}, {0x7F, 0xF0, 0x01, 0x50, 0, 0, 0, 0},
};
static const unsigned char singles[][4] = {
    {0, 0, 0, 0}, {0x3F, 0x80, 0, 0}, {0xBD, 0xCC, 0xCC, 0xCD}, {0x7F, 0x7F, 0xFF, 0xFF},
    {0, 0, 0, 1}, {0xFF, 0x80, 0, 0}, {0x7F, 0xC0, 0, 0}, {0x7F, 0x80, 0, 1},
};
static const unsigned char ints[][2] = {{0, 0}, {0, 1}, {0xFF, 0xFF}, {0x7F, 0xFF}, {0x80, 0}};
static const unsigned char longs[][4] = {
    {0, 0, 0, 0}, {0, 0, 0, 1}, {0xFF, 0xFF, 0xFF, 0xFF}, {0x7F, 0xFF, 0xFF, 0xFF}, {0x80, 0, 0, 0},
};
static const unsigned char comps[][8] = {
    {0, 0, 0, 0, 0, 0, 0, 0}, {0, 0, 0, 0, 0, 0, 0, 1}, {0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF},
    {0x7F, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF}, {0x80, 0, 0, 0, 0, 0, 0, 0},
    {0x00, 0x23, 0x86, 0xF2, 0x6F, 0xC1, 0x00, 0x01},
};

/* Decimal records for `d2b`: sign, exponent, significand. */
static const struct {
    unsigned char sgn;
    short exp;
    const char *sig;
} decimals[] = {
    {0, 0, "1"}, {0, -1, "1"}, {1, -1, "5"}, {0, 0, "123456789012345678"},
    {0, -3, "1234567890123456789"}, {0, -4950, "1"}, {0, -4960, "7"}, {0, 5000, "1"},
    {0, 4932, "1"}, {0, 0, "0"}, {1, 0, "0"}, {0, 0, "I"}, {1, 0, "I"}, {0, 0, "N"},
    {0, 0, "N0011"}, {0, 0, "N4000"}, {0, 10, "2"}, {0, -2, "314159"}, {0, 0, "00012"},
    {0, 0, "12345678901234567890"}, {0, -400, "25"}, {0, 300, "17976931348623157"},
};

struct decform {
    char style;
    short digits;
};

struct decimal {
    char sgn;
    short exp;
    unsigned char sig[22];
};

static const short floats[] = {1, 6, 17, 19, 20, 0, -1};
static const short fixeds[] = {0, 2, 6, 19, -2, 30};

int main(void)
{
    char a[32];
    Ext dst, src;
    unsigned char out[16];
    short i, j, k, r, p, n;
    short count;

    probeInitToolbox();
    probeOpen("\psane.out");

    for (k = 0; k < (short)(sizeof binaries / sizeof binaries[0]); k++)
        for (i = 0; i < (short)NVALUES; i++)
            for (j = 0; j < (short)NVALUES; j++) {
                copy(dst, values[i], 10);
                copy(src, values[j], 10);
                set_env(0, 0);
                fp(binaries[k].op, src, dst, 0);
                args(a, i, j, 0, 0, 2);
                copy(out, dst, 10);
                copy(out + 10, src, 6);
                record(binaries[k].name, a, out, 10);
                /* The source too, where it is changed (`next`, `cpysgn`). */
                if (k >= 7)
                    record("src", a, src, 10);
            }

    for (k = 0; k < 4; k++)
        for (r = 0; r < 4; r++)
            for (p = 0; p < 3; p++)
                for (i = 0; i < (short)(sizeof rounded / sizeof rounded[0]); i++) {
                    static const char *names[] = {"round:add", "round:sub", "round:mul", "round:div"};

                    copy(dst, values[rounded[i][0]], 10);
                    copy(src, values[rounded[i][1]], 10);
                    set_env(r, p);
                    fp((unsigned short)(2 * k), src, dst, 0);
                    args(a, r, p, rounded[i][0], rounded[i][1], 4);
                    record(names[k], a, dst, 10);
                }

    for (k = 0; k < (short)(sizeof unaries / sizeof unaries[0]); k++)
        for (i = 0; i < (short)NVALUES; i++) {
            copy(dst, values[i], 10);
            set_env(0, 0);
            fp(unaries[k].op, dst, 0, 0);
            args(a, i, 0, 0, 0, 1);
            record(unaries[k].name, a, dst, 10);
        }
    for (i = 0; i < (short)NVALUES; i++) {
        short cls = 0x5A5A;

        set_env(0, 0);
        fp(0x001C, (void *)values[i], &cls, 0);
        args(a, i, 0, 0, 0, 1);
        record("un:class", a, &cls, 2);
    }

    for (i = 0; i < (short)NVALUES; i++) {
        static const short scales[] = {0, 1, -1, 100, -100, 16384, -16384, 32767, -32768};

        for (j = 0; j < 9; j++) {
            short s = scales[j];

            copy(dst, values[i], 10);
            set_env(0, 0);
            fp(0x2018, &s, dst, 0);
            args(a, i, s, 0, 0, 2);
            record("scalb", a, dst, 10);
        }
    }

    for (k = 0; k < 5; k++)
        for (r = 0; r < 4; r++)
            for (i = 0; i < (short)NVALUES; i++) {
                static const char *names[] = {"x2z:dbl", "x2z:sgl", "x2z:int", "x2z:lng", "x2z:comp"};

                for (j = 0; j < 16; j++)
                    out[j] = 0x5A;
                copy(src, values[i], 10);
                set_env(r, 0);
                fp((unsigned short)(formats[k].op + 0x0010), src, out, 0);
                args(a, r, i, 0, 0, 2);
                record(names[k], a, out, formats[k].size);
            }

    count = sizeof doubles / sizeof doubles[0];
    for (i = 0; i < count; i++) {
        set_env(0, 0);
        fp(0x080E, (void *)doubles[i], dst, 0);
        args(a, i, 0, 0, 0, 1);
        record("z2x:dbl", a, dst, 10);
    }
    count = sizeof singles / sizeof singles[0];
    for (i = 0; i < count; i++) {
        set_env(0, 0);
        fp(0x100E, (void *)singles[i], dst, 0);
        args(a, i, 0, 0, 0, 1);
        record("z2x:sgl", a, dst, 10);
    }
    count = sizeof ints / sizeof ints[0];
    for (i = 0; i < count; i++) {
        set_env(0, 0);
        fp(0x200E, (void *)ints[i], dst, 0);
        args(a, i, 0, 0, 0, 1);
        record("z2x:int", a, dst, 10);
    }
    count = sizeof longs / sizeof longs[0];
    for (i = 0; i < count; i++) {
        set_env(0, 0);
        fp(0x280E, (void *)longs[i], dst, 0);
        args(a, i, 0, 0, 0, 1);
        record("z2x:lng", a, dst, 10);
    }
    count = sizeof comps / sizeof comps[0];
    for (i = 0; i < count; i++) {
        set_env(0, 0);
        fp(0x300E, (void *)comps[i], dst, 0);
        args(a, i, 0, 0, 0, 1);
        record("z2x:comp", a, dst, 10);
    }

    for (i = 0; i < (short)NVALUES; i++)
        for (k = 0; k < 2; k++) {
            const short *list = k ? fixeds : floats;
            short m = k ? (short)(sizeof fixeds / sizeof fixeds[0]) : (short)(sizeof floats / sizeof floats[0]);

            for (j = 0; j < m; j++) {
                struct decform f;
                struct decimal d;

                f.style = (char)k;
                f.digits = list[j];
                for (n = 0; n < (short)sizeof d; n++)
                    ((unsigned char *)&d)[n] = 0x5A;
                set_env(0, 0);
                fp(0x000B, &f, (void *)values[i], &d);
                args(a, i, k, list[j], 0, 3);
                record("b2d", a, &d, sizeof d);
            }
        }

    count = sizeof decimals / sizeof decimals[0];
    for (i = 0; i < count; i++)
        for (r = 0; r < 4; r++)
            for (k = 0; k < 2; k++) {
                struct decimal d;
                const char *s = decimals[i].sig;

                for (n = 0; n < (short)sizeof d; n++)
                    ((unsigned char *)&d)[n] = 0;
                d.sgn = (char)decimals[i].sgn;
                d.exp = decimals[i].exp;
                for (n = 0; s[n]; n++)
                    d.sig[n + 1] = (unsigned char)s[n];
                d.sig[0] = (unsigned char)n;
                for (n = 0; n < 16; n++)
                    out[n] = 0x5A;
                set_env(r, 0);
                fp(k ? 0x0809 : 0x0009, &d, out, 0);
                args(a, i, r, 0, 0, 2);
                record(k ? "d2b:dbl" : "d2b:ext", a, out, k ? 8 : 10);
            }

    probeEnd();
    return 0;
}
