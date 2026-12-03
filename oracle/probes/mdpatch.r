/* The mdpatch probe's dialog. */
#include "Dialogs.r"

resource 'DLOG' (128) {
    {50, 40, 150, 340}, dBoxProc, visible, noGoAway, 0x0, 128, "", noAutoCenter
};

resource 'DITL' (128) {
    {
        {60, 210, 80, 280}, Button { enabled, "OK" }
    }
};
