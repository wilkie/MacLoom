#!/usr/bin/env node
// Stage 5 (stage 3's toolchain with it): the probes, oracle/probes/*.c, built
// by Retro68 into oracle/build/probes/<name>.bin, MacBinary applications.
//
// Retro68 is run from its published Docker image, pinned in retro68.mjs.
//
//   node scripts/oracle/build-probes.mjs            # every probe
//   node scripts/oracle/build-probes.mjs rectops    # these

import { copyFileSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { build, oracle, run } from './lib.mjs';
import { RETRO68 } from './retro68.mjs';

const probes = process.argv.slice(2);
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

const defines = probes.length ? `-DPROBES="${probes.join(';')}"` : '';
docker(
  `cmake -S /probes -B /work -DCMAKE_TOOLCHAIN_FILE=/Retro68-build/toolchain/m68k-apple-macos/cmake/retro68.toolchain.cmake ${defines} >/dev/null && cmake --build /work -j 8`,
);

mkdirSync(out, { recursive: true });
const built = probes.length ? probes : run('sh', ['-c', `ls ${work}/*.bin`]).stdout.split('\n').filter(Boolean).map((p) => p.replace(/^.*\/|\.bin$/g, ''));
for (const probe of built) {
  copyFileSync(join(work, `${probe}.bin`), join(out, `${probe}.bin`));
  console.log(`built ${join(out, `${probe}.bin`)}`);
}
