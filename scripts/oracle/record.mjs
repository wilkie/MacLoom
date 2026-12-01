#!/usr/bin/env node
// Stage 6: a probe run on the real ROM and System, its records written into
// oracle/fixtures/<probe>.json.
//
//   node scripts/oracle/record.mjs rectops [--machine plus] [--system 6.0.8] [--seconds 120]
//
// The probe's disk is the installed volume (install-system.mjs) with the
// probe copied in, and the boot blocks' shell name made the probe's: the Mac
// starts straight into it. The probe writes its records beside itself, ends
// with `probe end ok`, and shuts the machine down (probe.h, probeEnd).
//
// MAME runs the machine, headless and unthrottled, for a set number of
// *emulated* seconds, and writes the floppy back as it exits. Each run is
// given fresh configuration and NVRAM directories, so the parameter RAM the
// Mac starts with is the same every time, whatever an earlier run left.
//
// The ROM: MAME wants the chips its driver names, by CRC. `-listroms` says
// which; each is made from the person's dump in oracle/roms (check-roms.mjs)
// -- the whole ROM, or its even or odd bytes -- whichever has that CRC.

import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { crc32 } from 'node:zlib';
import { survey } from './check-roms.mjs';
import { hfs } from './hfs.mjs';
import { build, cache, fromDc42, has, oracle, readJson, roms, run, setBootName, sha256, toDc42 } from './lib.mjs';

const arg = (name, fallback) => {
  const i = process.argv.indexOf(`--${name}`);
  return i < 0 ? fallback : process.argv[i + 1];
};
const probe = process.argv[2];
if (!probe || probe.startsWith('--')) throw new Error('usage: record.mjs <probe> [--machine plus] [--system 6.0.8]');
const machine = arg('machine', 'plus');
const version = arg('system', '6.0.8');
const seconds = arg('seconds', '120');

const MACHINES = { plus: { driver: 'macplus', ram: '4M', rom: 'plus', keyboardRom: '341-0332-a.bin' } };
const spec = MACHINES[machine];
const mameBinary = ['mame', '/usr/games/mame'].find((m) => has(m) || existsSync(m));
if (!mameBinary) throw new Error('MAME is not installed');

// MAME, headless, reading no configuration of the person's. Its SDL connects
// to the display even to list a driver's ROMs, and under WSLg that display
// may never answer: so no display at all, and SDL's dummy drivers.
const headless = { ...process.env, SDL_VIDEODRIVER: 'dummy', SDL_AUDIODRIVER: 'dummy' };
delete headless.DISPLAY;
delete headless.WAYLAND_DISPLAY;
const mame = (args, options = {}) => run(mameBinary, ['-noreadconfig', ...args], { env: headless, input: '', ...options });

// The ROM chips MAME's driver wants, made from the person's dump.
function romPath(work) {
  const dump = survey().find((r) => r.ok && r.machine === spec.rom);
  if (!dump) throw new Error(`no good ${spec.rom} ROM in ${roms} (check-roms.mjs)`);
  const whole = dump.file.includes('+')
    ? (() => {
        const [even, odd] = dump.file.split('+').map((f) => readFileSync(join(roms, f)));
        return Buffer.from(Array.from({ length: even.length * 2 }, (_, i) => (i % 2 ? odd : even)[i >> 1]));
      })()
    : readFileSync(join(roms, dump.file)).subarray(0, dump.size);
  const even = Buffer.from(whole.filter((_, i) => i % 2 === 0));
  const odd = Buffer.from(whole.filter((_, i) => i % 2 === 1));
  // Besides the Mac's own, the ROMs of the machine's other chips -- the
  // keyboard's microcontroller -- taken from any file in oracle/roms with the
  // CRC MAME names.
  const others = readdirSync(roms)
    .map((f) => readFileSync(join(roms, f)))
    .filter((b) => b.length <= 0x10000);
  const candidates = [whole, even, odd, ...others];

  const listing = mame(['-listroms', spec.driver]).stdout;
  const dir = join(work, 'roms', spec.driver);
  mkdirSync(dir, { recursive: true });
  let made = 0;
  const missing = [];
  for (const line of listing.split('\n')) {
    const m = line.match(/^(\S+)\s+(\d+)\s+CRC\(([0-9a-f]{8})\)/i);
    if (!m) continue;
    const [, name, size, crc] = m;
    const match = candidates.find((c) => c.length === Number(size) && crc32(c).toString(16).padStart(8, '0') === crc.toLowerCase());
    if (match) {
      writeFileSync(join(dir, name), match);
      made++;
    } else {
      missing.push(name);
    }
  }
  if (!made) throw new Error(`${dump.name} is not one of the ROMs MAME's ${spec.driver} takes:\n${listing}`);
  // The keyboard's microcontroller ROM (the M0110A's), where the person has
  // it; without it the keyboard port is left empty (`-kbd ""`), as MAME will
  // not start a keyboard without its ROM, and a probe that types cannot run.
  const keyboard = !missing.includes(spec.keyboardRom);
  return { path: join(work, 'roms'), dump, keyboard };
}

const work = mkdtempSync(join(cache, `record-${probe}-`));
try {
  // The probe's disk.
  const base = join(build, `${machine}-${version}.dsk`);
  if (!existsSync(base)) throw new Error(`${base} is not built (install-system.mjs)`);
  const application = join(build, 'probes', `${probe}.bin`);
  if (!existsSync(application)) throw new Error(`${application} is not built (build-probes.mjs)`);
  const raw = join(work, 'disk.raw');
  copyFileSync(base, raw);
  // Into the blessed folder: the System looks for its shell there, and the
  // probe writes its records beside itself.
  hfs(raw).copyIn(application, ':System Folder:Probe');
  const volume = readFileSync(raw);
  setBootName(volume, 'shell', 'Probe');
  setBootName(volume, 'hello', 'Probe');
  const image = join(work, 'disk.image');
  writeFileSync(image, toDc42(volume, 'Oracle'));

  // The run.
  const rom = romPath(work);
  const state = (name) => {
    const dir = join(work, name);
    mkdirSync(dir);
    return dir;
  };
  const args = [
    spec.driver, '-rompath', rom.path, '-ramsize', spec.ram, '-flop1', image,
    '-video', 'none', '-sound', 'none', '-nothrottle', '-seconds_to_run', seconds,
    '-skip_gameinfo', '-nonvram_save',
    '-cfg_directory', state('cfg'), '-nvram_directory', state('nvram'),
    '-snapshot_directory', state('snap'), '-diff_directory', state('diff'),
    '-homepath', work, ...(rom.keyboard ? [] : ['-kbd', '']),
  ];
  if (!rom.keyboard) console.log(`  no ${spec.keyboardRom} in ${roms}: the keyboard left unplugged`);
  console.log(`running ${probe} on the ${machine}, System ${version}, ${seconds} emulated seconds...`);
  const started = Date.now();
  const result = mame(args, { allowFailure: true, timeout: 30 * 60 * 1000 });
  if (result.status !== 0) throw new Error(`MAME exited ${result.status}:\n${result.stdout}${result.stderr}`);
  console.log(`  ran in ${((Date.now() - started) / 1000).toFixed(1)} s`);

  // The records, read back off the disk.
  writeFileSync(raw, fromDc42(readFileSync(image)));
  const out = join(work, `${probe}.out`);
  try {
    hfs(raw).copyOut(`:System Folder:${probe}.out`, out, '-r');
  } catch {
    throw new Error(
      `${probe} wrote no records in ${seconds} emulated seconds: it did not start, or did not get as far as its file ` +
        `(booting a Plus from a floppy takes 40 to 60). Its last screen: record again with --keep, and see snap/.`,
    );
  }
  const lines = readFileSync(out, 'latin1').split(/\r\n|\r|\n/).filter(Boolean);
  const records = lines.map((line) => {
    const [fn, args, result] = line.split('\t');
    return { function: fn, args, result };
  });
  const end = records.at(-1);
  if (!end || end.function !== 'probe' || end.args !== 'end') {
    throw new Error(`${probe} did not finish: ${records.length} records, the last ${JSON.stringify(end)}`);
  }
  records.pop();

  const system = readJson(join(oracle, 'media', 'systems.json')).systems.find((s) => s.version === version);
  const startup = system.disks.find((d) => d.name === 'System Startup');
  const mameVersion = mame(['-version']).stdout.trim();
  const fixture = {
    probe,
    machine,
    source: {
      system: `System ${version}`,
      systemSha256: startup.sha256,
      rom: rom.dump.name,
      romChecksum: rom.dump.stored,
      romSha256: rom.dump.sha256,
      host: `mame ${mameVersion}, ${spec.driver}`,
      ram: spec.ram,
      keyboard: rom.keyboard ? 'M0110A (U.S.)' : 'none',
      probeSha256: sha256(readFileSync(application)),
    },
    records,
  };
  const name = machine === 'plus' ? probe : `${probe}-${machine}`;
  const path = join(oracle, 'fixtures', `${name}.json`);
  writeFileSync(path, `${JSON.stringify(fixture, null, 2)}\n`);
  console.log(`${path}: ${records.length} records`);
} finally {
  if (!process.argv.includes('--keep')) rmSync(work, { recursive: true, force: true });
  else console.log(`kept ${work}`);
}
