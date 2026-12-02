#!/usr/bin/env node
// The 68000's test vectors: SingleStepTests/m68000, fetched into
// test/conformance/vectors68000/ (never committed; about 110 MiB), pinned to
// a commit. Each file is one instruction's tests, in the repository's own
// binary encoding (its decode.py says how; macloom-m68k's conformance test
// reads it directly).
//
// The vectors were generated with MAME's microcoded 68000 -- an emulator
// built from the chip's microcode, not captures from a real part -- which is
// also the 68000 the oracle's Mac Plus runs on (oracle/README.md).
//
//   node scripts/fetch-cpu-tests.mjs              # every file
//   node scripts/fetch-cpu-tests.mjs NOP MOVE.w   # these

import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { root } from './oracle/lib.mjs';

const REPOSITORY = 'SingleStepTests/m68000';
const COMMIT = '64b253116a3de04aaac4346c43680960dc9b67e5';
const dir = join(root, 'test', 'conformance', 'vectors68000');
mkdirSync(dir, { recursive: true });

let names = process.argv.slice(2);
if (!names.length) {
  const listing = await fetch(`https://api.github.com/repos/${REPOSITORY}/contents/v1?ref=${COMMIT}`);
  if (!listing.ok) throw new Error(`listing ${REPOSITORY}: ${listing.status}`);
  names = (await listing.json()).map((f) => f.name.replace(/\.json\.bin$/, ''));
}

for (const name of names) {
  const path = join(dir, `${name}.json.bin`);
  if (existsSync(path)) continue;
  const response = await fetch(`https://raw.githubusercontent.com/${REPOSITORY}/${COMMIT}/v1/${encodeURIComponent(name)}.json.bin`);
  if (!response.ok) throw new Error(`${name}: ${response.status}`);
  writeFileSync(path, Buffer.from(await response.arrayBuffer()));
  process.stdout.write(`${name} `);
}
console.log(`\n${names.length} files in ${dir}`);
