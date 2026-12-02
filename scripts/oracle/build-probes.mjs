#!/usr/bin/env node
// Stage 5 (stage 3's toolchain with it): the probes, oracle/probes/*.c, built
// by Retro68 into oracle/build/probes/<name>.bin, MacBinary applications.
//
// Retro68 is run from its published Docker image, pinned in retro68.mjs.
//
//   node scripts/oracle/build-probes.mjs            # every probe
//   node scripts/oracle/build-probes.mjs rectops    # these

import { copyFileSync, mkdirSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { build, oracle, run } from './lib.mjs';
import { RETRO68 } from './retro68.mjs';

// Named always, never left to CMake's cache, which keeps the last list given.
const probes = process.argv.length > 2 ? process.argv.slice(2) : readdirSync(join(oracle, 'probes')).filter((f) => f.endsWith('.c')).map((f) => f.slice(0, -2)).sort();
const out = join(build, 'probes');
const work = join(build, 'probes-cmake');
mkdirSync(work, { recursive: true });

const docker = (script) =>
  run('docker', [
    'run', '--rm',
    '--user', `${process.getuid()}:${process.getgid()}`,
    '-v', `${join(oracle, 'probes')}:/probes:ro`,
    '-v', `${work}:/work`,
    RETRO68,
    'sh', '-c', script,
  ]);

const result = docker(
  `cmake -S /probes -B /work -DCMAKE_TOOLCHAIN_FILE=/Retro68-build/toolchain/m68k-apple-macos/cmake/retro68.toolchain.cmake -DPROBES="${probes.join(';')}" >/dev/null && cmake --build /work -j 8`,
);
const warnings = `${result.stdout}${result.stderr}`.split('\n').filter((l) => /warning|error/i.test(l));
if (warnings.length) console.log(warnings.join('\n'));

mkdirSync(out, { recursive: true });
for (const probe of probes) {
  copyFileSync(join(work, `${probe}.bin`), join(out, `${probe}.bin`));
  console.log(`built ${join(out, `${probe}.bin`)}`);
}
