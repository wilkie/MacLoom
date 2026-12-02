/*
 * The survey of the trap tables: every trap number's address, as the
 * running System answers for it -- which traps the ROM and System implement,
 * which the System has patched (an address in RAM rather than ROM), and which
 * lead to `_Unimplemented`. The counterpart of WinLoom's survey of the NE
 * entry tables (scripts/kb/survey.mjs): it is what decides which traps exist,
 * not MacLoom's own table.
 *
 * Each record is one call; its answer the address, eight hex digits.
 *
 * * `old`: `GetTrapAddress` ($A146), the original call, numbers $000 to $3FF.
 *   On the 64K and 128K ROMs there is one table of 512 entries; what the
 *   numbers past $1FF answer says whether the number is masked.
 * * `os`: `GetOSTrapAddress` ($A346), numbers $00 to $FF.
 * * `tool`: `GetToolTrapAddress` ($A746), numbers $000 to $3FF.
 *
 * Whether the last two are told apart from the first on a given ROM is part
 * of what is measured: they are the same trap with flag bits 9 and 10 set.
 *
 * `unimplemented` is `_Unimplemented`'s own address, `tool` $09F, asked
 * first and alone, so the survey can be read without the rest.
 */

#include "probe.h"

static void survey(const char *function, int count, ProcPtr (*get)(uint16_t))
{
    int n;

    for (n = 0; n < count; n++) {
        probeArgs[0] = '$';
        probeHex(probeArgs + 1, n, count > 256 ? 3 : 2);
        probeHex(probeResult, (unsigned long)get(n), 8);
        probe(function, probeArgs, probeResult);
    }
}

/* The traps are inline A-line words, so each is called through a function
 * of the shape `survey` takes. */
static ProcPtr old(uint16_t n) { return GetTrapAddress(n); }
static ProcPtr os(uint16_t n) { return GetOSTrapAddress(n); }
static ProcPtr tool(uint16_t n) { return GetToolTrapAddress(n); }

int main(void)
{
    probeInitToolbox();
    probeOpen("\ptrapsurv.out");

    probeHex(probeResult, (unsigned long)GetToolTrapAddress(0x09F), 8);
    probe("unimplemented", "tool $09F", probeResult);

    survey("old", 0x400, old);
    survey("os", 0x100, os);
    survey("tool", 0x400, tool);

    probeEnd();
    return 0;
}
