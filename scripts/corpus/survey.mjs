#!/usr/bin/env node
// Many of the corpus's programs at once: every application in the StuffIt
// archives fetched into corpus/downloads/ -- BinHexed or in MacBinary too
// (`.hqx`, `.bin`), or a program so wrapped alone -- given a manifest
// entry (once),
// recorded on the real Mac and run on MacLoom (screen.mjs), and the
// outcomes put in one table -- the same, the same but for the caret, how
// many pixels differ, or the trap MacLoom stopped at, most common first.
//
//   node scripts/corpus/survey.mjs [--only SUBSTRING]
//
// An application is a file of type APPL whose resource fork has `CODE`
// (68000 code: a PowerPC program has none, and the Plus could not run it).
// One over 170K is recorded from the hard disk (install-hd.mjs). The
// table is written to corpus/reports/survey.md (not committed).

import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { readJson, root } from '../oracle/lib.mjs';

const only = process.argv.includes('--only') ? process.argv[process.argv.indexOf('--only') + 1] : null;
const downloads = join(root, 'corpus', 'downloads');
const manifestPath = join(root, 'corpus', 'manifest.json');
const manifest = readJson(manifestPath);

const sitTool = (args) =>
  spawnSync('cargo', ['run', '-q', '--release', '-p', 'macloom-stuffit', '--example', 'sit', '--', ...args], {
    cwd: root,
    encoding: 'latin1',
  });

/** Whether a MacBinary file's resource fork has `CODE`. */
function hasCode(bin) {
  const b = readFileSync(bin);
  const dlen = b.readUInt32BE(83);
  const rlen = b.readUInt32BE(87);
  const r = b.subarray(128 + Math.ceil(dlen / 128) * 128, 128 + Math.ceil(dlen / 128) * 128 + rlen);
  if (r.length < 16) return false;
  const map = r.readUInt32BE(4);
  const types = map + r.readUInt16BE(map + 24);
  const n = r.readUInt16BE(types) + 1;
  for (let i = 0; i < n; i++) {
    if (r.subarray(types + 2 + 8 * i, types + 6 + 8 * i).toString('latin1') === 'CODE') return true;
  }
  return false;
}

const slug = (s) => s.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '').slice(0, 40);

// Every application, a manifest entry each.
const added = [];
for (const item of readdirSync(downloads)) {
  for (const file of readdirSync(join(downloads, item))) {
    if (!/\.(sit|hqx|bin)$/i.test(file)) continue;
    const archive = join(downloads, item, file);
    const listing = sitTool([archive]);
    if (listing.status !== 0) continue;
    for (const line of listing.stdout.split('\n')) {
      const m = line.match(/^APPL\/(.{4})\s+(\d+)\s+(\d+)\s+(.+)$/);
      if (!m) continue;
      const path = m[4];
      const id = slug(`${file.replace(/(\.sit|\.sea)?_?\.(sit|hqx|bin)$/i, '')}-${path.split(':').pop()}`);
      if (manifest.some((e) => e.source?.archive?.file === file && e.source?.archive?.sit === path)) continue;
      if (manifest.some((e) => e.id === id)) continue;
      const bin = join(root, 'corpus', 'apps', `${id}.bin`);
      sitTool([archive, path, bin]);
      if (!existsSync(bin) || !hasCode(bin)) continue;
      const sha256 = createHash('sha256').update(readFileSync(archive)).digest('hex');
      const size = Number(m[2]) + Number(m[3]);
      manifest.push({
        id,
        title: `${path.split(':').pop()}, its first screen (survey)`,
        source: { archive: { item, file, sha256, sit: path } },
        machine: 'plus',
        system: '6.0.8',
        ...(size > 170000 ? { disk: "hd" } : {}),
        screen: { seconds: 90, ticks: 600, mouse: '330,500' },
        exercises: ['third-party', 'survey'],
      });
      added.push(id);
    }
  }
}
writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 1)}\n`);
console.log(`${added.length} entries added`);

// Each surveyed program, recorded and run.
const rows = [];
for (const e of manifest.filter((x) => x.exercises?.includes('survey') && (!only || x.id.includes(only)))) {
  const r = spawnSync('node', [join(root, 'scripts', 'corpus', 'screen.mjs'), e.id], {
    cwd: root,
    encoding: 'utf8',
    timeout: 15 * 60 * 1000,
  });
  const out = `${r.stdout}${r.stderr}`;
  const stopped = (out.match(/^stopped: (.*?) at pc/m) ?? [])[1] ?? '';
  const differ = (out.match(/: (\d+) pixels differ/) ?? [])[1];
  let outcome;
  if (/the screens are the same but for the caret/.test(out)) outcome = 'same but for the caret';
  else if (/the screens are the same/.test(out)) outcome = 'same';
  else if (differ) outcome = `${differ} pixels differ`;
  else outcome = `failed: ${(out.match(/Error: (.*)/) ?? [])[1] ?? 'see screen.mjs'}`.slice(0, 120);
  const reason = stopped.startsWith('Budget') ? '' : stopped;
  rows.push({ id: e.id, outcome, reason });
  console.log(`${e.id}: ${outcome}${reason ? ` -- ${reason}` : ''}`);
}

// The stops, most common first.
const counts = {};
for (const r of rows) if (r.reason) counts[r.reason] = (counts[r.reason] ?? 0) + 1;
const table = [
  '# Survey',
  '',
  '| Program | Outcome | MacLoom stopped |',
  '| --- | --- | --- |',
  ...rows.map((r) => `| ${r.id} | ${r.outcome} | ${r.reason} |`),
  '',
  '## Stops, most common first',
  '',
  ...Object.entries(counts)
    .sort((a, b) => b[1] - a[1])
    .map(([k, v]) => `- ${v} x ${k}`),
  '',
];
writeFileSync(join(root, 'corpus', 'reports', 'survey.md'), table.join('\n'));
console.log(`\n${rows.filter((r) => r.outcome.startsWith('same')).length} of ${rows.length} the same`);
for (const [k, v] of Object.entries(counts).sort((a, b) => b[1] - a[1])) console.log(`  ${v} x ${k}`);
