#!/usr/bin/env node
// Stage 4: a startable volume for the oracle's machine, from Apple's own
// disks: build/<machine>-<system>.dsk, raw sectors.
//
// For System 6 on a Mac Plus this is an 800K floppy, as the Plus's own drive
// takes, holding the System Startup disk's System and Finder: copied with both
// forks and their Finder info (hfsutils' MacBinary mode), the folder blessed,
// and the source disk's boot blocks copied onto it whole -- Apple's boot code,
// Apple's names. A probe's disk is made from it by record.mjs, which names
// the probe as the shell in those boot blocks.
//
// Only those two: the Startup disk is the Installer's, and its System Folder
// (some 870K, with every control panel, MultiFinder and AppleShare) does not
// fit an 800K disk. What a probe finds is the System file's, not theirs; a
// probe that needs one of the others says so, and it is added here.
//
// (Not yet the Installer's own run; oracle/README.md, stage 4, says why that
// is wanted for System 7. For 6.0.8 the System file is the same on every
// 68000 Mac, and the disk boots as it came from Apple.)
//
//   node scripts/oracle/install-system.mjs [--machine plus] [--system 6.0.8]

import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { build, cache, fromDc42, oracle, readJson } from './lib.mjs';
import { hfs } from './hfs.mjs';

const arg = (name, fallback) => {
  const i = process.argv.indexOf(`--${name}`);
  return i < 0 ? fallback : process.argv[i + 1];
};
const machine = arg('machine', 'plus');
const version = arg('system', '6.0.8');

const VOLUMES = { plus: { size: 819200, label: 'Oracle', files: ['System', 'Finder'] } };
const volume = VOLUMES[machine];
if (!volume) throw new Error(`no volume for the ${machine} yet`);

const system = readJson(join(oracle, 'media', 'systems.json')).systems.find((s) => s.version === version);
const startup = system.disks.find((d) => d.name === 'System Startup');
const source = fromDc42(readFileSync(join(cache, 'system', version, startup.file)));

const work = mkdtempSync(join(cache, 'install-'));
try {
  const sourcePath = join(work, 'startup.raw');
  writeFileSync(sourcePath, source);

  // The files, out as MacBinary.
  const from = hfs(sourcePath);
  const { files } = volume;
  for (const f of files) from.copyOut(`:System Folder:${f}`, join(work, `${f}.bin`));

  // A blank volume, given them.
  const target = join(work, 'volume.raw');
  writeFileSync(target, Buffer.alloc(volume.size));
  const to = hfs(target);
  to.format(volume.label);
  to.mkdir(':System Folder');
  for (const f of files) to.copyIn(join(work, `${f}.bin`), `:System Folder:${f}`);
  to.bless(':System Folder');
  console.log(to.dir(':System Folder').trim());

  // Apple's boot blocks over hformat's.
  const out = readFileSync(target);
  source.copy(out, 0, 0, 1024);
  mkdirSync(build, { recursive: true });
  const path = join(build, `${machine}-${version}.dsk`);
  writeFileSync(path, out);
  console.log(`${path}: ${files.join(', ')}`);

  // The System file alone, as MacBinary, for MacLoom: the replay and the
  // run example take its fonts and its other resources from it, as WinLoom
  // takes Windows' fonts from an installation. Apple's; never committed.
  const systemBin = join(build, `system-${version}.bin`);
  copyFileSync(join(work, 'System.bin'), systemBin);
  console.log(systemBin);
} finally {
  rmSync(work, { recursive: true, force: true });
}
