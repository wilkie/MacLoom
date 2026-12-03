/*
 * `disktime` recorded from the hard disk (record.mjs --disk hd): its
 * driver's (the SCSI disk's, ID 6) reads, timed. The records are
 * `disktime`'s; the "speed zones" are the floppy's, only places here.
 */

#define DISKTIME_OUT "\pdisktimehd.out"
#include "disktime.c"
