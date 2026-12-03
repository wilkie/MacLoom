/* The alertstage probe's alert: no box at any stage, sounds 2, 0, 1, 0. */
#include "Dialogs.r"

resource 'ALRT' (130) {
    {80, 100, 200, 420}, 130,
    {
        OK, invisible, silent,
        OK, invisible, sound1,
        Cancel, invisible, silent,
        OK, invisible, sound2
    },
    noAutoCenter
};

resource 'DITL' (130) {
    {
        {86, 230, 106, 300}, Button { enabled, "OK" }
    }
};
