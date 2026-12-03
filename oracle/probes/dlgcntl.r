/* The dlgcntl probe's dialog: a CNTL item whose rectangle is not its
   CNTL's, in size or place. */
#include "Dialogs.r"

resource 'DLOG' (128) {
    {50, 40, 250, 340}, dBoxProc, invisible, noGoAway, 0x0, 128, "", noAutoCenter
};

resource 'DITL' (128) {
    {
        {20, 250, 150, 280}, Control { enabled, 128 },
        {160, 20, 180, 100}, Control { enabled, 129 }
    }
};

/* CNTL 128: {5, 7, 105, 23}, value 3, visible, max 10, min 0, a scroll
   bar (16), reference 77, no title. CNTL 129: {0, 0, 30, 120}, value 0,
   visible, max 1, min 0, a check box (1), reference 0, "Check". */
data 'CNTL' (128) {
    $"0005 0007 0069 0017 0003 FF00 000A 0000 0010 0000 004D 00"
};

data 'CNTL' (129) {
    $"0000 0000 001E 0078 0000 FF00 0001 0000 0001 0000 0000 05" "Check"
};
