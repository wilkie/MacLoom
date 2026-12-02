#!/usr/bin/env node
// A SCSI hard disk for the oracle's Plus, for programs too big for its
// floppy beside System 6.0.8: 20 MB, initialised by Apple's own HD SC
// Setup (from the System Startup disk) running in MAME -- its driver and
// partition map are Apple's, written as a Mac owner's would be -- then
// given the System Folder as the floppy has it, blessed, with Apple's boot
// blocks.
//
//   node scripts/oracle/install-hd.mjs [--system 6.0.8]
//
// Writes oracle/build/hd/formatted.hdv (HD SC Setup's work, kept: it takes
// a minute and a half of emulated time) and oracle/build/plus-6.0.8-hd.hdv.
// Apple's software; never committed.

import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { build, cache, fromDc42, hfsPartition, oracle, readJson, root, run } from './lib.mjs';
import { hfs } from './hfs.mjs';

const arg = (name, fallback) => {
  const i = process.argv.indexOf(`--${name}`);
  return i < 0 ? fallback : process.argv[i + 1];
};
const version = arg('system', '6.0.8');
const SIZE = 20 * 1024 * 1024;

const system = readJson(join(oracle, 'media', 'systems.json')).systems.find((s) => s.version === version);
const startup = system.disks.find((d) => d.name === 'System Startup');
const source = fromDc42(readFileSync(join(cache, 'system', version, startup.file)));
const hd = join(build, 'hd');
mkdirSync(hd, { recursive: true });

const work = mkdtempSync(join(cache, 'install-hd-'));
try {
  const sourcePath = join(work, 'startup.raw');
  writeFileSync(sourcePath, source);

  // HD SC Setup's work: Initialize, Init, the volume's name as offered.
  const formatted = join(hd, 'formatted.hdv');
  if (!existsSync(formatted)) {
    const tool = join(hd, 'hdsc.bin');
    hfs(sourcePath).copyOut(':Apple HD SC Setup', tool);
    const blank = join(hd, 'blank.hdv');
    writeFileSync(blank, Buffer.alloc(SIZE));
    const steps = [
      '300,1,121,180', '305,2,0,0', '312,3,0,0', '320,1,330,500', // Initialize
      '600,1,194,366', '605,2,0,0', '612,3,0,0', '620,1,330,500', // Init
      '9000,4,3,0', '9006,5,3,0', // its name, Return
    ].join(';');
    run('node', [join(root, 'scripts', 'oracle', 'record.mjs'), 'hdsc', '--app', 'oracle/build/hd/hdsc.bin',
      '--hard', 'oracle/build/hd/blank.hdv', '--seconds', '220', '--steps', steps], { stdio: 'inherit' });
    hfsPartition(readFileSync(blank));
    copyFileSync(blank, formatted);
    rmSync(blank);
  }

  // The System Folder, as the floppy has it.
  const disk = readFileSync(formatted);
  const { offset, length } = hfsPartition(disk);
  const part = join(work, 'part.raw');
  writeFileSync(part, disk.subarray(offset, offset + length));
  const from = hfs(sourcePath);
  const to = hfs(part);
  to.mkdir(':System Folder');
  for (const f of ['System', 'Finder']) {
    from.copyOut(`:System Folder:${f}`, join(work, `${f}.bin`));
    to.copyIn(join(work, `${f}.bin`), `:System Folder:${f}`);
  }
  to.bless(':System Folder');
  const filled = readFileSync(part);
  // Apple's boot blocks over the volume's own.
  source.copy(filled, 0, 0, 1024);
  filled.copy(disk, offset);
  const out = join(build, `plus-${version}-hd.hdv`);
  writeFileSync(out, disk);
  console.log(`${out}: the System Folder on the HFS partition at ${offset}, ${length} bytes`);
} finally {
  rmSync(work, { recursive: true, force: true });
}
