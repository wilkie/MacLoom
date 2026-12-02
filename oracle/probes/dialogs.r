/* The dialogs probe's dialog and alert. */
#include "Dialogs.r"

resource 'DLOG' (128) {
    {50, 40, 280, 440}, dBoxProc, visible, noGoAway, 0x0, 128, "", noAutoCenter
};

resource 'DITL' (128) {
    {
        {196, 310, 216, 380}, Button { enabled, "OK" },
        {196, 220, 216, 290}, Button { enabled, "Cancel" },
        {10, 60, 60, 390}, StaticText { disabled, "This static text wraps across its lines: ^0 and ^1, then ^2." },
        {80, 63, 96, 250}, EditText { enabled, "Edit me" },
        {110, 60, 126, 200}, CheckBox { enabled, "Option" },
        {130, 60, 146, 200}, RadioButton { enabled, "Choice" },
        {10, 10, 42, 42}, Icon { disabled, 1 },
        {160, 60, 180, 200}, UserItem { disabled },
        {110, 220, 126, 390}, StaticText { disabled, "Second" },
        {140, 223, 156, 390}, EditText { enabled, "" }
    }
};

resource 'ALRT' (129) {
    {80, 100, 200, 420}, 129,
    {
        OK, visible, silent,
        OK, visible, silent,
        OK, visible, silent,
        OK, visible, silent
    },
    noAutoCenter
};

resource 'DITL' (129) {
    {
        {86, 230, 106, 300}, Button { enabled, "OK" },
        {10, 70, 60, 300}, StaticText { disabled, "An alert, with ^0." }
    }
};
