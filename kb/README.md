# The Macintosh Toolbox knowledge base

The pages the knowledge base site is built from; the design is in
`KNOWLEDGE_BASE_SPEC.md`. The conventions are WinLoom's `kb/README.md`, with
a trap word where WinLoom has an ordinal.

| Kind          | File                                                       | Built at                |
| ------------- | ---------------------------------------------------------- | ----------------------- |
| A trap        | `kb/<manager>/<name>.md`, lower case: `kb/quickdraw/sectrect.md` | `/quickdraw/sectrect/` |
| A topic       | `kb/topics/<slug>.md`                                      | `/topics/<slug>/`       |
| A format      | `kb/formats/<slug>.md`: `kb/formats/resource-fork.md`      | `/formats/<slug>/`      |
| A guide       | `kb/guides/<slug>.md`                                      | `/guides/<slug>/`       |

A trap page's body is `## Observed behaviour`, `## Nuances`, `## Inside the
ROM`, `## Implementation`, with references (`[[trap:QuickDraw.SectRect]]`,
`[[topic:…]]`, `[[format:…]]`, `[[probe:rectops]]`) and evidence labels
(`[[documented]]`, `[[measured]]`, `[[read out]]`, `[[inferred]]`,
`[[refused]]`) before each claim. A claim nothing has settled says so in
words: "Not yet measured".

Front matter:

```yaml
---
kind: trap
manager: QuickDraw
name: SectRect
trap: 0xA8AA
versions:
  '6.0.8': unrecorded
probes: [rectops]
source: crates/macloom-toolbox/src/quickdraw/rect.rs
---
```

A status is `exact`, `partial`, `stub` or `unrecorded`, held by the build to
`kb/data/conformance.json`, as WinLoom's are.
