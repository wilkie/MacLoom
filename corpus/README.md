# The corpus

Macintosh programs MacLoom is tried against, beyond the probes. They find what
the probes do not think to ask. As WinLoom's corpus, nothing of theirs is
stored here.

`manifest.json` says where each is published -- the Info-Mac archive's mirrors,
an archive.org item, the Macintosh Garden -- with the SHA-256 of what is
fetched, how it is packed (MacBinary, BinHex, StuffIt, a DiskCopy 4.2 or raw
HFS image), the application inside it, the machine and System it wants, and
what it exercises. That is enough to fetch the same bytes again, anywhere.
Programs of your own go in `manifest.local.json`, never committed.

```json
{
  "id": "example",
  "title": "…",
  "source": { "url": "…", "sha256": "", "packing": "binhex" },
  "run": "Example Folder:Example",
  "machine": "plus",
  "system": "6.0.8",
  "exercises": ["quickdraw", "sound", "own-wdef"]
}
```

The survey runs each program on MacLoom for a set time on the virtual clock
and writes, per program, its traps in order, which reach nothing yet, whether
it crashed or quit, and its screens; the oracle's `launch` probe records the
same program's screens on the real ROM at the same moments, for comparison
pixel for pixel. Reports are local, never committed.

## Choosing programs

For variety rather than taken whole: small programs spread over what they
exercise -- QuickDraw only; TextEdit; the Sound Manager and the Sound Driver;
Color QuickDraw and the Palette Manager; custom `WDEF`s and `CDEF`s; trap
patching; programs that write to the screen directly; HyperCard stacks
(HyperCard itself as a program); MacApp and THINK Class Library programs;
System 7's Apple events. Classic shareware and freeware first, as their
redistribution is clearest.
