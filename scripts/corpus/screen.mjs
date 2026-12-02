#!/usr/bin/env node
// A corpus program's first screen, on the real Mac and on MacLoom,
// compared pixel for pixel.
//
//   node scripts/corpus/screen.mjs teachtext [--record]
//
// The program is taken from where corpus/manifest.json says -- for now,
// one of the System disks the oracle installs from (oracle/media) -- into
// corpus/apps/<id>.bin. The real screen is recorded by the oracle once
// (record.mjs --app: the Plus boots straight into the program, the mouse
// parked, the screen read out after `seconds`), or again with --record.
// MacLoom runs the same program to `ticks` on its clock, the mouse parked
// at the same place, and writes its screen beside the Mac's in
// corpus/reports/. What differs is said: every pixel, in boxes, and which
// are the text caret, whose blink a screen catches on or off by its time.
//
// Files the entry names (`files`, paths from the root) are compared too:
// MacLoom's, as its run left them, and the Mac's on the disk its run left
// (record.mjs keeps it, `<id>.after.raw`) -- type, creator, Finder flags,
// both forks.
//
// Reports of others' programs: corpus/ is not committed but for its
// manifest and README.

import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { hfs } from '../oracle/hfs.mjs';
import { cache, fromDc42, readJson, root, run, screenPng } from '../oracle/lib.mjs';

const id = process.argv[2];
const entry = readJson(join(root, 'corpus', 'manifest.json')).find((e) => e.id === id);
if (!entry) throw new Error(`no ${id} in corpus/manifest.json`);
const apps = join(root, 'corpus', 'apps');
const reports = join(root, 'corpus', 'reports');
mkdirSync(apps, { recursive: true });
mkdirSync(reports, { recursive: true });

// A program from the Internet Archive (`source.archive`): its file
// fetched once into corpus/downloads/<item>/ and its checksum checked;
// then what is in it -- a zip's `member`, or a StuffIt archive's file
// (`sit`, its path in the archive), read by macloom-stuffit into
// MacBinary. Where the entry names a `path`, what came out is a disk image
// (raw HFS, or DiskCopy 4.2) and the program is at that path in it, the
// volume padded to the 800K hfsutils insists on; else it is the program.
function fetchArchived(source) {
  const { item, file, sha256: want } = source.archive;
  const dir = join(root, 'corpus', 'downloads', item);
  mkdirSync(dir, { recursive: true });
  const fetched = join(dir, file);
  if (!existsSync(fetched)) {
    run('curl', ['-sfL', '-o', fetched, `https://archive.org/download/${item}/${encodeURIComponent(file)}`]);
  }
  const got = createHash('sha256').update(readFileSync(fetched)).digest('hex');
  if (got !== want) throw new Error(`${fetched}: sha256 ${got}, the manifest says ${want}`);
  return { dir, fetched };
}

function programFromArchive(source, app) {
  const { dir, fetched } = fetchArchived(source);
  const { member, sit } = source.archive;
  let image = fetched;
  if (member) {
    // Python's zipfile, isolated (-I), the archive a path and nothing run
    // from beside it.
    run('python3', ['-I', '-c', 'import sys, zipfile; zipfile.ZipFile(sys.argv[1]).extract(sys.argv[2], sys.argv[3])', fetched, member, dir]);
    image = join(dir, member);
  } else if (sit) {
    const out = source.path ? join(cache, `${id}.sit.bin`) : app;
    run('cargo', ['run', '-q', '--release', '-p', 'macloom-stuffit', '--example', 'sit', '--', fetched, sit, out], { cwd: root });
    if (!source.path) return;
    image = out;
  }
  // A disk image: MacBinary's data fork where it came so; DiskCopy 4.2's
  // data where it is one.
  let bytes = readFileSync(image);
  if (image.endsWith('.bin')) bytes = bytes.subarray(128, 128 + bytes.readUInt32BE(83));
  if (bytes.length > 84 && bytes.readUInt16BE(0x52) === 0x0100) bytes = fromDc42(bytes);
  const raw = join(cache, `${id}.raw`);
  const padded = Buffer.alloc(Math.max(bytes.length, 819200));
  bytes.copy(padded);
  writeFileSync(raw, padded);
  hfs(raw).copyOut(source.path, app);
}

// The program, out of its disk.
const app = join(apps, `${id}.bin`);
if (!existsSync(app) && entry.source.archive) {
  programFromArchive(entry.source, app);
  console.log(`${app}: from ${entry.source.archive.item}/${entry.source.archive.file}`);
} else if (!existsSync(app)) {
  const [version, disk] = entry.source.systemDisk.split('/');
  const system = readJson(join(root, 'oracle', 'media', 'systems.json')).systems.find((s) => s.version === version);
  const media = system.disks.find((d) => d.name === disk);
  const image = join(cache, 'system', version, media.file);
  if (!existsSync(image)) throw new Error(`${image} is not fetched (scripts/oracle/fetch-system.mjs)`);
  const raw = join(cache, `${id}.raw`);
  writeFileSync(raw, fromDc42(readFileSync(image)));
  hfs(raw).copyOut(entry.source.path, app);
  console.log(`${app}: from ${disk}`);
}

// The real screen.
const real = join(reports, `${id}.screen`);
if (!existsSync(real) || process.argv.includes('--record')) {
  const extra = [
    ...(entry.documents ?? []).flatMap((d) => ['--add', `${d.file}:${d.name}:${d.type}:${d.creator}`]),
    ...(entry.input ? ['--steps', entry.input] : []),
    // A program too big for the floppy beside the System: from the SCSI
    // hard disk (install-hd.mjs).
    ...(entry.disk === 'hd' ? ['--disk', 'hd'] : []),
  ];
  run('node', [join(root, 'scripts', 'oracle', 'record.mjs'), id, '--app', `corpus/apps/${id}.bin`, '--seconds', String(entry.screen.seconds), ...extra], {
    stdio: 'inherit',
  });
}

// MacLoom's: from the very disk the recording booted (record.mjs keeps it),
// the program and its documents and the System on it.
const ours = join(reports, `${id}.macloom.screen`);
// As long as the Mac ran the program, where its launch was seen (the
// .time's third field, its ticks from the launch to the screen); else the
// manifest's guess.
const timeFile = join(reports, `${id}.time`);
const time = existsSync(timeFile) ? readFileSync(timeFile, 'latin1').trim() : null;
const fromLaunch = time ? Number(time.split(',')[2]) : -1;
const ticks = fromLaunch >= 0 ? fromLaunch : entry.screen.ticks;
const disk = join(root, 'oracle', 'build', 'disks', `${id}.raw`);
const result = run(
  'cargo',
  [
    'run', '-q', '--release', '-p', 'macloom-toolbox', '--example', 'run', '--',
    disk, '--app', 'System Folder:Probe',
    '--ticks', String(ticks), '--mouse', entry.screen.mouse, '--screen', ours,
    ...(entry.input ? ['--steps', entry.input] : []),
    ...(entry.files ?? []).flatMap((f) => ['--dump-file', f]),
    // The Mac's clock as its screen was taken, where it was kept: MacLoom's
    // made the same at the same moment.
    ...(time ? ['--time', time] : []),
  ],
  { cwd: root },
);
console.log(result.stdout.split('\n').filter((l) => l.startsWith('stopped')).join('\n'));
writeFileSync(join(reports, `${id}.macloom.png`), screenPng(readFileSync(ours)));

// Compared.
const [a, b] = [readFileSync(real), readFileSync(ours)];
const px = (s, x, y) => (s[y * 64 + (x >> 3)] & (0x80 >> (x & 7)) ? 1 : 0);
const boxes = [];
for (let y = 0; y < 342; y++) {
  for (let x = 0; x < 512; x++) {
    if (px(a, x, y) === px(b, x, y)) continue;
    const box = boxes.find((r) => x >= r.x0 - 4 && x <= r.x1 + 4 && y >= r.y0 - 4 && y <= r.y1 + 4);
    if (box) Object.assign(box, { x0: Math.min(box.x0, x), x1: Math.max(box.x1, x), y0: Math.min(box.y0, y), y1: Math.max(box.y1, y), n: box.n + 1 });
    else boxes.push({ x0: x, x1: x, y0: y, y1: y, n: 1 });
  }
}
// A caret: one column, a line of text high, wholly on in one screen and off
// in the other.
const caret = (r) => r.x0 === r.x1 && r.n === r.y1 - r.y0 + 1 && r.n >= 8 && r.n <= 24;
const others = boxes.filter((r) => !caret(r));
const total = boxes.reduce((s, r) => s + r.n, 0);
console.log(`${id}: ${total} pixels differ${boxes.some(caret) ? ` (${boxes.filter(caret).length} caret, blinking)` : ''}`);
for (const r of others) console.log(`  ${r.n} in x ${r.x0}..${r.x1}, y ${r.y0}..${r.y1}`);
console.log(others.length ? `${id}: the screens differ` : `${id}: the screens are the same${total ? ' but for the caret' : ''}`);

// The files written.
const dumped = result.stdout.split('\n').filter((l) => l.startsWith('dump-file ')).map((l) => JSON.parse(l.slice(10)));
let filesDiffer = 0;
for (const path of entry.files ?? []) {
  const mine = dumped.find((d) => d.path === path) ?? { path, missing: true };
  const after = join(root, 'oracle', 'build', 'disks', `${id}.after.raw`);
  const bin = join(reports, `${id}.after.bin`);
  let theirs = { path, missing: true };
  try {
    hfs(after).copyOut(path, bin);
    const m = readFileSync(bin);
    const dlen = m.readUInt32BE(83);
    const rlen = m.readUInt32BE(87);
    const rat = 128 + Math.ceil(dlen / 128) * 128;
    theirs = {
      path,
      type: m.subarray(65, 69).toString('latin1'),
      creator: m.subarray(69, 73).toString('latin1'),
      flags: (m[73] << 8) | m[101],
      data: m.subarray(128, 128 + dlen).toString('hex'),
      rsrc: m.subarray(rat, rat + rlen).toString('hex'),
    };
  } catch {
    // Not on the Mac's disk: `missing`.
  }
  const fields = ['missing', 'type', 'creator', 'flags', 'data', 'rsrc'];
  const off = fields.filter((f) => mine[f] !== theirs[f]);
  if (off.length) {
    filesDiffer += 1;
    console.log(`${id}: file ${path} differs in ${off.join(', ')}:\n  Mac     ${JSON.stringify(theirs)}\n  MacLoom ${JSON.stringify(mine)}`);
  } else {
    console.log(`${id}: file ${path} the same: ${theirs.type}/${theirs.creator}, ${theirs.data.length / 2} + ${theirs.rsrc.length / 2} bytes`);
  }
}
process.exitCode = others.length || filesDiffer ? 1 : 0;
