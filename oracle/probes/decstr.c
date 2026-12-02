/*
 * SANE's decimal strings: the Binary-Decimal Conversion Package's
 * (`_Pack7`, `$A9EE`) selectors 2, 3 and 4, a Plus's own from its ROM.
 *
 * Each is called as SANE's interface calls it: its parameters' addresses
 * pushed in order (a record or string passed by value is passed by its
 * address), then the selector word; the package pops them.
 *
 * * `str2dec` args `k,i`: PStr2Dec on the k-th string of `strings` from
 *   index i -- the index after, validPrefix, then the decimal record's 26
 *   bytes, in hex (sgn, its pad byte, exp, sig as a string of 20 and its
 *   pad); the record is filled with $5A first.
 * * `cstr2dec` args `k`: CStr2Dec on the same string as a C string from
 *   its first character (index 0) -- the same fields.
 * * `dec2str` args `k,style,digits`: Dec2Str on the k-th decimal of
 *   `decimals` -- the string.
 */

#include "probe.h"

struct decform {
    char style;
    short digits;
};

struct decimal {
    char sgn;
    short exp;
    unsigned char sig[22];
};

static void pack7(short selector, void *a, void *b, void *c, void *d)
{
    if (d) {
        __asm__ volatile(
            "move.l %0,-(%%sp)\n\tmove.l %1,-(%%sp)\n\tmove.l %2,-(%%sp)\n\t"
            "move.l %3,-(%%sp)\n\tmove.w %4,-(%%sp)\n\t.short 0xA9EE"
            :
            : "a"(a), "a"(b), "a"(c), "a"(d), "d"(selector)
            : "d0", "d1", "d2", "a0", "a1", "memory", "cc");
    } else {
        __asm__ volatile(
            "move.l %0,-(%%sp)\n\tmove.l %1,-(%%sp)\n\tmove.l %2,-(%%sp)\n\t"
            "move.w %3,-(%%sp)\n\t.short 0xA9EE"
            :
            : "a"(a), "a"(b), "a"(c), "d"(selector)
            : "d0", "d1", "d2", "a0", "a1", "memory", "cc");
    }
}

static const char *const strings[] = {
    "123",
    "  12.5e3",
    "-0.001",
    "+1E-5",
    "1.",
    ".5",
    "e5",
    "abc",
    "12abc",
    "INF",
    "-inf",
    "NAN",
    "NAN(17)",
    "nan(",
    " ",
    "",
    "1e",
    "1e+",
    "123456789012345678901234567890",
    "0",
    "-0",
    "0.000",
    "1.5e999",
    "  -  5",
    "1,000",
    "\t12",
    "000123.4500",
    "0.0000000000000000000000012345",
    "1e-99999",
    "-",
    ".",
    "+.e",
    "12.34.56",
    "Infinity",
    "nan(255)",
    "1E+05x",
    "99999999999999999999.5",
    "1500",
    "100.",
    "10.10",
    "1e99999",
    "1e9000",
    "1e8191",
    "1e-8000",
    "12345678901234567890",
    "123456789012345678901",
    "1234567890123456789.5",
    "-.5",
    "  +",
    "nan(1",
    "nan(300)",
    "inf5",
    "1e5.5",
    "\r5",
    "\n5",
    "\0135",
    "0.5e-3",
    "100000000000000000000000",
    "0.0e5",
    "N",
    "In",
    "1e0005",
    "1 ",
    "1.5 x",
};
#define NSTRINGS (sizeof strings / sizeof strings[0])

static const struct {
    char sgn;
    short exp;
    const char *sig;
} decimals[] = {
    {0, 0, "1"},
    {1, 0, "1"},
    {0, -2, "12345"},
    {0, 3, "25"},
    {1, -5, "1"},
    {0, 0, "0"},
    {1, 0, "0"},
    {0, 0, "I"},
    {1, 0, "I"},
    {0, 0, "N0011"},
    {0, 0, "N4000000000000000"},
    {0, -20, "12345678901234567890"},
    {0, 20, "12345678901234567890"},
    {0, -1, "5"},
    {0, 0, ""},
    {0, 100, "7"},
    {0, 79, "7"},
    {0, 80, "7"},
    {1, 78, "7"},
    {0, -3, "0"},
    {0, 2, "0"},
    {0, -79, "7"},
    {0, -78, "7"},
    {0, 0, "N"},
    {0, 0, "N12"},
    {0, 0, "12a"},
    {0, 0, "0012"},
};
#define NDECIMALS (sizeof decimals / sizeof decimals[0])

static const short digits[] = {0, 1, 3, 6, 10, -2, 25, 79};

static char *decimal(char *p, const struct decimal *d)
{
    short n;

    for (n = 0; n < (short)sizeof *d; n++)
        p = probeHex(p, ((const unsigned char *)d)[n], 2);
    return p;
}

int main(void)
{
    char a[24], *p;
    short i, j, k, n;

    probeInitToolbox();
    probeOpen("\pdecstr.out");

    for (k = 0; k < (short)NSTRINGS; k++) {
        unsigned char s[256];
        short len = 0;

        while (strings[k][len])
            len++;
        s[0] = (unsigned char)len;
        for (n = 0; n < len; n++)
            s[n + 1] = (unsigned char)strings[k][n];
        for (i = 1; i <= 3; i += 2) {
            struct decimal d;
            short index = i;
            unsigned char valid = 0x5A;

            for (n = 0; n < (short)sizeof d; n++)
                ((unsigned char *)&d)[n] = 0x5A;
            pack7(2, s, &index, &d, &valid);
            p = probeNumber(a, k);
            *p++ = ',';
            probeNumber(p, i);
            p = probeNumber(probeResult, index);
            *p++ = ' ';
            p = probeHex(p, valid, 2);
            *p++ = ' ';
            *decimal(p, &d) = '\0';
            probe("str2dec", a, probeResult);
        }
        {
            struct decimal d;
            short index = 0;
            unsigned char valid = 0x5A;

            for (n = 0; n < (short)sizeof d; n++)
                ((unsigned char *)&d)[n] = 0x5A;
            pack7(4, (void *)strings[k], &index, &d, &valid);
            probeNumber(a, k);
            p = probeNumber(probeResult, index);
            *p++ = ' ';
            p = probeHex(p, valid, 2);
            *p++ = ' ';
            *decimal(p, &d) = '\0';
            probe("cstr2dec", a, probeResult);
        }
    }

    for (k = 0; k < (short)NDECIMALS; k++)
        for (i = 0; i < 2; i++)
            for (j = 0; j < (short)(sizeof digits / sizeof digits[0]); j++) {
                struct decform f;
                struct decimal d;
                unsigned char s[256];
                const char *sig = decimals[k].sig;

                for (n = 0; n < (short)sizeof d; n++)
                    ((unsigned char *)&d)[n] = 0;
                d.sgn = decimals[k].sgn;
                d.exp = decimals[k].exp;
                for (n = 0; sig[n]; n++)
                    d.sig[n + 1] = (unsigned char)sig[n];
                d.sig[0] = (unsigned char)n;
                f.style = (char)i;
                f.digits = digits[j];
                for (n = 0; n < 256; n++)
                    s[n] = 0x5A;
                pack7(3, &f, &d, s, 0);
                p = probeNumber(a, k);
                *p++ = ',';
                p = probeNumber(p, i);
                *p++ = ',';
                probeNumber(p, digits[j]);
                p = probeResult;
                for (n = 1; n <= s[0] && n < 80; n++)
                    *p++ = s[n] == ' ' ? '_' : (char)s[n];
                *p = '\0';
                probe("dec2str", a, probeResult);
            }

    probeEnd();
    return 0;
}
