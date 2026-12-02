/* The finditem probe's dialog: items that overlap, a disabled one, a user
 * item, an empty one and one to hide. */
#include "Dialogs.r"

resource 'DLOG' (128) {
    {50, 40, 250, 440}, dBoxProc, visible, noGoAway, 0x0, 128, "", noAutoCenter
};

resource 'DITL' (128) {
    {
        {10, 10, 30, 80}, Button { enabled, "One" },
        {20, 50, 60, 120}, StaticText { disabled, "Two, under One" },
        {70, 10, 90, 80}, UserItem { enabled },
        {100, 10, 100, 80}, UserItem { enabled },
        {120, 10, 140, 80}, Button { enabled, "Hidden" },
        {150, 200, 170, 300}, EditText { enabled, "Six" }
    }
};
