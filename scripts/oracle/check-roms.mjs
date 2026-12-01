#!/usr/bin/env node
// Stage 1: the ROM dumps in oracle/roms/, each checked and named.
//
// A Mac ROM's first long is its checksum: the sum of every 16-bit word after
// it, as the ROM's own test computes it at start-up. So a dump is checked
// by that sum, whatever it is named, and then named by the checksum from the
// table below; a ROM the table does not know is still checked, and said to be
// unknown. MAME takes some ROMs as two chips, the even bytes and the odd
// bytes; a pair of halves is joined before it is checked.
//
//   node scripts/oracle/check-roms.mjs          # list what is there
//   node scripts/oracle/check-roms.mjs --json   # the same, for record.mjs

import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { roms, sha256 } from './lib.mjs';

// By checksum. The machines the oracle uses first; more as they are added.
export const KNOWN = {
  '4d1eeee1': { machine: 'plus', name: 'Mac Plus ROM v1 (Lonely Hearts)' },
  '4d1eeae1': { machine: 'plus', name: 'Mac Plus ROM v2 (Lonely Heifers)' },
  '4d1f8172': { machine: 'plus', name: 'Mac Plus ROM v3 (Loud Harmonicas)' },
  '368cadfe': { machine: 'iici', name: 'Mac IIci ROM' },
  '97221136': { machine: 'iix', name: 'Mac IIx / IIcx / SE/30 ROM' },
  f1acad13: { machine: 'quadra', name: 'Quadra 610 / 650 / 800 ROM' },
};

/** The checksum a ROM stores, and the one its words add to. */
export function checksum(rom) {
  let sum = 0;
  for (let i = 4; i + 1 < rom.length; i += 2) sum = (sum + rom.readUInt16BE(i)) >>> 0;
  return { stored: rom.readUInt32BE(0).toString(16).padStart(8, '0'), computed: sum.toString(16).padStart(8, '0') };
}

/** Even and odd halves joined. */
export const interleave = (even, odd) => {
  const out = Buffer.alloc(even.length * 2);
  for (let i = 0; i < even.length; i++) {
    out[2 * i] = even[i];
    out[2 * i + 1] = odd[i];
  }
  return out;
};

export function survey() {
  if (!existsSync(roms)) return [];
  const found = [];
  const files = readdirSync(roms).filter((f) => !f.startsWith('.'));
  const sizes = new Set([0x10000, 0x20000, 0x40000, 0x80000, 0x100000]);
  for (const file of files) {
    let bytes = readFileSync(join(roms, file));
    let trailing = 0;
    // A file a little longer than a ROM, whose ROM-sized start checks: the
    // ROM, with something after it that is not (seen: a Plus ROM with 7,504
    // bytes more). The checksum is what says the start is the whole ROM.
    if (!sizes.has(bytes.length)) {
      const size = [...sizes].filter((n) => n < bytes.length).pop();
      if (!size || bytes.length > size * 1.25) continue;
      const head = bytes.subarray(0, size);
      const sum = checksum(head);
      if (sum.stored !== sum.computed) continue;
      trailing = bytes.length - size;
      bytes = head;
    }
    const sum = checksum(bytes);
    found.push({ file, bytes, ...sum, ok: sum.stored === sum.computed, trailing });
  }
  // Halves: any two files of the same size that join into a good ROM.
  const halves = files
    .map((file) => ({ file, bytes: readFileSync(join(roms, file)) }))
    .filter(({ bytes }) => sizes.has(bytes.length * 2) && !found.some((f) => f.ok && f.bytes.equals(bytes)));
  for (const even of halves) {
    for (const odd of halves) {
      if (even === odd || even.bytes.length !== odd.bytes.length) continue;
      const bytes = interleave(even.bytes, odd.bytes);
      const sum = checksum(bytes);
      if (sum.stored === sum.computed) found.push({ file: `${even.file}+${odd.file}`, bytes, ...sum, ok: true });
    }
  }
  return found.map(({ bytes, ...f }) => ({ ...f, size: bytes.length, sha256: sha256(bytes), ...(KNOWN[f.stored] ?? { machine: null, name: 'unknown ROM' }) }));
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const found = survey();
  if (process.argv.includes('--json')) {
    console.log(JSON.stringify(found, null, 2));
  } else if (!found.length) {
    console.log(`No ROM dumps in ${roms}. Put your own there: a Mac Plus ROM (128 KiB) first.`);
    process.exitCode = 1;
  } else {
    for (const f of found) {
      // Not every ROM's checksum covers the whole file (the Classic's carries
      // a ROM disk after its code), so a sum that differs is not called bad.
      const state = f.ok ? 'checksum good' : `checksum not confirmed: stores ${f.stored}, the whole file adds to ${f.computed}`;
      const extra = f.trailing ? `; ${f.trailing} bytes after it ignored` : '';
      console.log(`${f.file}: ${f.name}, ${f.size / 1024} KiB, ${f.stored}, ${state}${extra}`);
    }
  }
}
