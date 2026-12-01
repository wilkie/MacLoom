# Macintosh Toolbox Knowledge Base — Design Spec

2026-11-30. Drafted from WinLoom's `KNOWLEDGE_BASE_SPEC.md` (2026-09-24), whose
design it takes whole; this says only what the Mac changes.

A static, versioned website that documents every trap MacLoom implements --
each manager, routine, data structure, resource type and file format -- with
what Inside Macintosh documented, what the ROM and System were measured to
do, and where in them that behaviour lives, every claim cited to a
reproducible probe.

## Audience and goals

The same readers as WinLoom's: emulator authors, reverse engineers and
archivists, who need to know what a trap actually did, not only what Inside
Macintosh said. Questions like:

- Does `UnionRect` leave out an empty rectangle, and did that change between
  the Plus's ROM and the IIci's?
- Which bytes of a region does `UnionRgn` write, and in what order of scan
  lines?
- Which parts are documented, which measured, and which read out of the ROM?
- Can I reproduce the measurement, with what probe, on what ROM and System?
- How complete is MacLoom, and where does it still disagree?

Not a copy of Inside Macintosh, a tutorial, or a mirror of disassembly.

## Information architecture

By manager, as Inside Macintosh is organised, then by what each defines.

```mermaid
flowchart TD
  Home[Home] --> Mgrs[Managers]
  Home --> Topics[Topics]
  Home --> Formats[Resource types and file formats]
  Home --> Oracle[Evidence]
  Mgrs --> Mgr["QuickDraw, Memory, Resource, File,<br/>Window, Menu, Control, Dialog, TextEdit, Event…"]
  Mgr --> Tr[Traps and routines]
  Mgr --> St[Data structures]
  Mgr --> LM[Low-memory globals]
  Mgr --> Const[Constants and result codes]
  Formats --> Fmt["Resource fork, CODE, WDEF/CDEF/MDEF,<br/>FONT/NFNT/FOND, PICT, HFS, MacBinary"]
  Oracle --> Probe[Probes]
  Oracle --> Fix[Fixtures and conformance]
```

## What the Mac changes

| WinLoom                                         | MacLoom                                                                                 |
| ----------------------------------------------- | --------------------------------------------------------------------------------------- |
| A function's module and ordinal                 | A trap's manager and trap word (`$A8AA`), or a selector trap's word and selector        |
| Argument bytes popped                           | The convention: Pascal stack (bytes popped and returned), registers, or selector        |
| Versions 3.0, 3.1, 3.11                         | Systems 6.0.8, 7.0.1, 7.1, 7.5 -- and, since most of the Toolbox is in ROM, each **machine's ROM**: Plus, II-class, Quadra |
| Per-display fixtures (`-ega`, `-vga`, `-vga256`)| Per-machine and depth fixtures (`-plus`, `-iici-8`)                                     |
| SDK citations                                   | Inside Macintosh, by volume or book and page (`IM I-175`, *Imaging With QuickDraw* 2-48) and Technical Notes |
| "Read out": `GDI.EXE seg22 0cfb`                | "Read out": `Plus ROM $41A3C`, `IIci ROM $…`, `System 6.0.8 PTCH 117 +$1F2`              |
| The survey of the NE entry tables               | The survey of the trap tables: `trapsurv` records, on each ROM and System, every trap number's address and whether it is `_Unimplemented` |
| Low-memory: none                                | A page per low-memory global, with what a launched application finds in it (`lowmem`)  |

A status badge is held for each System *on each ROM*, where the two
differ; most pages need one row.

## Page anatomy

The same eight parts in the same order: Header, Signature, Summary, Observed
behaviour, Nuances, **Inside the ROM** (WinLoom's "Inside Windows"),
Evidence, Implementation.

## Evidence model

Unchanged: **Documented**, **Measured**, **Read out**, **Inferred**,
**Refused**, each with its required citation; refused alternatives
published with their scores.

## Sources and build

The same four sources and the same refusals: the survey of the trap tables
(`kb/data/traps-<machine>-<system>.json`, from `trapsurv`), MacLoom's `KEPT`
table and the Rust doc comments, the Markdown pages in `kb/`, and the
evidence -- `oracle/probes`, `oracle/fixtures`, and
`kb/data/conformance.json`. The build fails on a reference that does not
resolve, a probe that does not exist, or a status the conformance report
contradicts.

## Decisions to make

| Question       | Proposal                                                                                                    |
| -------------- | ----------------------------------------------------------------------------------------------------------- |
| Hosting        | As WinLoom's: GitHub Pages from this repository                                                              |
| Licence        | As WinLoom's: CC BY-SA for `kb/` and published evidence                                                      |
| One site or two| Separate for now; one "Loom" site with both later, as the knowledge bases share a builder                    |
| Versions       | 6.0.8 filled first, on the Plus's ROM; then 7.0.1/7.1 on the IIci's                                          |
| Stub pages     | Every trap the survey finds gets a page, marked Stub, from the start: the share of stubs is the completion signal |
