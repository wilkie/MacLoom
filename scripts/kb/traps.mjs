#!/usr/bin/env node
// The survey of the trap tables, written for the knowledge base and the
// engine's tests from the trapsurv fixture: kb/data/traps-<machine>-<system>.json.
// The counterpart of WinLoom's scripts/kb/survey.mjs, which reads the NE
// entry tables: it is the survey, not MacLoom's KEPT table, that says which
// traps exist.
//
// For every trap word -- the OS traps $A000-$A0FF and the Toolbox traps
// $A800-$ABFF -- its address on that machine and System, as GetOSTrapAddress
// or GetToolTrapAddress answered, and what that address is:
//
//   rom             in the ROM, as the machine was made
//   ram             in RAM: the System file's patch, or its addition
//   unimplemented   _Unimplemented's own address
//
// The survey asks every Toolbox number, $000-$3FF. Where a machine's table is
// smaller, the numbers past it answer as the ones they wrap to (the Plus's
// $200-$3FF as $000-$1FF): such a word is marked `same`, naming the word it
// is, and counted once. `toolboxEntries` says how many there are.
//
//   node scripts/kb/traps.mjs [fixture]     # oracle/fixtures/trapsurv.json

import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { root } from '../oracle/lib.mjs';

const path = process.argv[2] ?? join(root, 'oracle', 'fixtures', 'trapsurv.json');
const fixture = JSON.parse(readFileSync(path, 'utf8'));
const unimplemented = parseInt(fixture.records.find((r) => r.function === 'unimplemented').result, 16);
const ROM_BASE = 0x400000; // the Plus's; lowmem's ROMBase ($02AE) says so

const kind = (address) => {
  if (address === unimplemented) return 'unimplemented';
  return (address & 0xffffff) >= ROM_BASE ? 'rom' : 'ram';
};
const hex = (n, digits) => n.toString(16).toUpperCase().padStart(digits, '0');

const traps = {};
for (const r of fixture.records) {
  const n = parseInt(r.args.slice(1), 16);
  const address = parseInt(r.result, 16);
  let word;
  if (r.function === 'os') word = 0xa000 | n;
  else if (r.function === 'tool') word = 0xa800 | n;
  else continue;
  traps[`$${hex(word, 4)}`] = { address: `$${hex(address, 8)}`, kind: kind(address) };
}

// How many Toolbox entries the machine has: the smallest power of two past
// which the numbers repeat (the Plus's 512: $A800-$A9FF, then again).
const tool = fixture.records.filter((r) => r.function === 'tool').map((r) => r.result);
let toolboxEntries = tool.length;
while (toolboxEntries > 1 && tool.every((a, n) => a === tool[n % (toolboxEntries / 2)])) toolboxEntries /= 2;
for (const word of Object.keys(traps)) {
  const n = parseInt(word.slice(1), 16);
  if (n >= 0xa800 && (n & 0x3ff) >= toolboxEntries) traps[word].same = `$${hex(0xa800 | ((n & 0x3ff) % toolboxEntries), 4)}`;
}

// How many of each kind, OS and Toolbox apart, each entry once.
const summary = {};
for (const [name, isOs] of [['os', true], ['toolbox', false]]) {
  const these = Object.entries(traps).filter(([word, t]) => word.startsWith('$A0') === isOs && !t.same);
  summary[name] = Object.fromEntries(['rom', 'ram', 'unimplemented'].map((k) => [k, these.filter(([, t]) => t.kind === k).length]));
}

const out = {
  comment: 'Written by scripts/kb/traps.mjs from oracle/fixtures/trapsurv.json; do not edit.',
  machine: fixture.machine,
  system: fixture.source.system,
  rom: fixture.source.rom,
  unimplemented: `$${hex(unimplemented, 8)}`,
  toolboxEntries,
  summary,
  traps,
};
const name = `traps-${fixture.machine}-${fixture.source.system.replace(/^System /, '')}.json`;
mkdirSync(join(root, 'kb', 'data'), { recursive: true });
writeFileSync(join(root, 'kb', 'data', name), `${JSON.stringify(out, null, 1)}\n`);
console.log(`kb/data/${name}: ${Object.keys(traps).length} trap words`, JSON.stringify(summary));

// The same survey for the engine: the numbers whose entries are
// _Unimplemented's, which MacLoom's trap tables point at its own
// _Unimplemented stub, so a program that compares addresses finds what it
// would on that Mac.
const missing = (prefix, count) =>
  Array.from({ length: count }, (_, n) => n).filter(
    (n) => traps[`$${hex((prefix === 'os' ? 0xa000 : 0xa800) | n, 4)}`].kind === 'unimplemented',
  );
const list = (ns) => ns.map((n) => `0x${hex(n, 3)}`).join(', ');
const rust = `//! Written by \`scripts/kb/traps.mjs\` from \`oracle/fixtures/trapsurv.json\`: do
//! not edit. The trap numbers that lead to \`_Unimplemented\` on a Mac Plus
//! (ROM v3) under System 6.0.8, as \`trapsurv\` recorded them.

/// OS trap numbers \`_Unimplemented\` answers.
#[rustfmt::skip]
pub const OS_UNIMPLEMENTED: &[u16] = &[${list(missing('os', 256))}];

/// Toolbox trap numbers \`_Unimplemented\` answers (\`_Unimplemented\` itself among them).
#[rustfmt::skip]
pub const TOOLBOX_UNIMPLEMENTED: &[u16] = &[${list(missing('tool', toolboxEntries))}];
`;
writeFileSync(join(root, 'crates', 'macloom-toolbox', 'src', 'survey.rs'), rust);
console.log('crates/macloom-toolbox/src/survey.rs');
