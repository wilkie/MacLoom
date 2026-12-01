#!/usr/bin/env node
// Stage 2: the System software, fetched by URL and checked by SHA-256 and
// MD5 against oracle/media/systems.json, into oracle/.cache/system/<version>/.
//
//   node scripts/oracle/fetch-system.mjs            # every version listed
//   node scripts/oracle/fetch-system.mjs 6.0.8      # one

import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { cache, md5, oracle, readJson, sha256 } from './lib.mjs';

const { systems } = readJson(join(oracle, 'media', 'systems.json'));
const wanted = process.argv.slice(2);

for (const system of systems) {
  if (wanted.length && !wanted.includes(system.version)) continue;
  const dir = join(cache, 'system', system.version);
  mkdirSync(dir, { recursive: true });
  for (const disk of system.disks) {
    const path = join(dir, disk.file);
    if (!existsSync(path)) {
      process.stdout.write(`fetching ${system.version} ${disk.name}... `);
      const response = await fetch(disk.url);
      if (!response.ok) throw new Error(`${disk.url}: ${response.status}`);
      writeFileSync(path, Buffer.from(await response.arrayBuffer()));
      console.log('done');
    }
    const bytes = readFileSync(path);
    if (sha256(bytes) !== disk.sha256 || md5(bytes) !== disk.md5) {
      throw new Error(`${path} is not the image systems.json pins; delete it and fetch again`);
    }
    console.log(`${system.version} ${disk.name}: checked`);
  }
}
