/*
 * `fsdata` recorded from the hard disk (record.mjs --disk hd): the File
 * Manager's structures as a Plus booted from its SCSI disk has them -- the
 * two floppy drives empty, the hard disk drive 8 by the SCSI driver of
 * ID 6 (-39), its element's flags not ejectable. The records are
 * `fsdata`'s.
 */

#define FSDATA_OUT "\pfsdatahd.out"
#include "fsdata.c"
