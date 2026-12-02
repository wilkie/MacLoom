/* The dlgte probe's dialogs: one visible, one not, the same items. */
#include "Dialogs.r"

resource 'DLOG' (128) {
    {50, 40, 280, 440}, dBoxProc, visible, noGoAway, 0x0, 128, "", noAutoCenter
};

resource 'DLOG' (130) {
    {50, 40, 280, 440}, dBoxProc, invisible, noGoAway, 0x0, 128, "", noAutoCenter
};

resource 'DITL' (128) {
    {
        {196, 310, 216, 380}, Button { enabled, "OK" },
        {10, 60, 60, 390}, StaticText { disabled, "A static text that wraps across its lines, long enough for three of them at this width." },
        {80, 63, 96, 250}, EditText { enabled, "Edit me" },
        {110, 220, 126, 390}, StaticText { disabled, "Second" },
        {140, 223, 156, 390}, EditText { enabled, "" }
    }
};

resource 'DLOG' (131) {
    {60, 20, 200, 500}, dBoxProc, invisible, noGoAway, 0x0, 131, "", noAutoCenter
};

resource 'DITL' (131) {
    {
        {100, 400, 120, 460}, Button { enabled, "OK" },
        {13, 75, 29, 416}, StaticText { disabled, "First ^0" },
        {40, 75, 56, 300}, StaticText { disabled, "Second" },
        {10, 20, 42, 52}, Icon { disabled, 0 }
    }
};

resource 'DLOG' (132) {
    {40, 10, 300, 330}, dBoxProc, invisible, noGoAway, 0x0, 132, "", noAutoCenter
};

resource 'DITL' (132) {
    {
        {200, 200, 220, 260}, Button { enabled, "OK" },
        {30, 20, 46, 100}, EditText { enabled, "Two" },
        {60, 20, 76, 200}, EditText { enabled, "Three" }
    }
};
