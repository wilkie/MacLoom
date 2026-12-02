/* The dialogclick probe's dialog. */
#include "Dialogs.r"

resource 'DLOG' (128) {
    {50, 40, 280, 440}, dBoxProc, visible, noGoAway, 0x0, 128, "", noAutoCenter
};

resource 'DITL' (128) {
    {
        {196, 310, 216, 380}, Button { enabled, "OK" },
        {196, 220, 216, 290}, Button { enabled, "Cancel" },
        {110, 60, 126, 200}, CheckBox { enabled, "Option" },
        {80, 63, 96, 250}, EditText { enabled, "Edit me" },
        {140, 223, 156, 390}, EditText { enabled, "" },
        {10, 60, 60, 390}, StaticText { disabled, "Click, type, tab." }
    }
};
