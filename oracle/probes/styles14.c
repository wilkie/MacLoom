/*
 * `styles` for Geneva 14 and New York 14 -- a family the System lacks,
 * drawn in another -- plain, bold, underline, and bold underline (the
 * Absynth manual's headings). The records are `styles`'.
 */

#define STYLES_OUT "\pstyles14.out"
static const short fonts[][2] = { { 3, 14 }, { 2, 14 } };
static const short faces[] = { 0, 1, 4, 5 };
#include "styles.c"
