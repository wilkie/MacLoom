// What the oracle's stages share: where things are, hashing, running tools,
// and the two disk details every stage touches -- DiskCopy 4.2 images and
// the boot blocks.

import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { deflateSync } from 'node:zlib';

export const root = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
export const oracle = join(root, 'oracle');
export const cache = join(oracle, '.cache');
export const build = join(oracle, 'build');
export const roms = join(oracle, 'roms');

export const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');
export const md5 = (bytes) => createHash('md5').update(bytes).digest('hex');

export const readJson = (path) => JSON.parse(readFileSync(path, 'utf8'));

/** Runs a tool, failing loudly with its output where it fails. */
export function run(command, args, options = {}) {
  const result = spawnSync(command, args, { encoding: options.encoding ?? 'utf8', ...options });
  if (result.error) throw new Error(`${command}: ${result.error.message}`);
  if (result.status !== 0 && !options.allowFailure) {
    throw new Error(`${command} ${args.join(' ')} exited ${result.status}\n${result.stdout ?? ''}${result.stderr ?? ''}`);
  }
  return result;
}

/** Whether a tool is on the PATH. */
export const has = (command) => spawnSync('sh', ['-c', `command -v ${command}`]).status === 0;

// DiskCopy 4.2: an 84-byte header, then the data, then the tags.
//
//   0x00  name, a Pascal string in 64 bytes
//   0x40  data size        0x44  tag size
//   0x48  data checksum    0x4C  tag checksum
//   0x50  disk format: 0 400K, 1 800K, 2 720K, 3 1440K
//   0x51  format byte: 0x12 400K, 0x22 800K Mac (and 1440K), 0x24 ProDOS
//   0x52  0x0100

/** A DiskCopy 4.2 checksum: each big-endian word added, then rotated right one. */
export function dc42Checksum(bytes) {
  let sum = 0;
  for (let i = 0; i + 1 < bytes.length; i += 2) {
    sum = (sum + ((bytes[i] << 8) | bytes[i + 1])) >>> 0;
    sum = ((sum >>> 1) | ((sum & 1) << 31)) >>> 0;
  }
  return sum;
}

/** The data of a DiskCopy 4.2 image, its checksum checked. */
export function fromDc42(image) {
  const view = new DataView(image.buffer, image.byteOffset, image.byteLength);
  if (view.getUint16(0x52) !== 0x0100) throw new Error('not a DiskCopy 4.2 image');
  const size = view.getUint32(0x40);
  const data = image.subarray(84, 84 + size);
  if (dc42Checksum(data) !== view.getUint32(0x48)) throw new Error('DiskCopy 4.2 data checksum does not agree');
  return Buffer.from(data);
}

/** Raw sectors as a DiskCopy 4.2 image with no tags. */
export function toDc42(data, name) {
  const formats = { 409600: [0, 0x12], 819200: [1, 0x22], 737280: [2, 0x22], 1474560: [3, 0x22] };
  const format = formats[data.length];
  if (!format) throw new Error(`no DiskCopy 4.2 format for ${data.length} bytes`);
  const header = Buffer.alloc(84);
  const label = Buffer.from(name, 'latin1').subarray(0, 63);
  header[0] = label.length;
  label.copy(header, 1);
  header.writeUInt32BE(data.length, 0x40);
  header.writeUInt32BE(0, 0x44);
  header.writeUInt32BE(dc42Checksum(data), 0x48);
  header.writeUInt32BE(0, 0x4c);
  header[0x50] = format[0];
  header[0x51] = format[1];
  header.writeUInt16BE(0x0100, 0x52);
  return Buffer.concat([header, data]);
}

// The boot blocks: the first 1024 bytes of a startable volume. After the
// signature 'LK', the entry point and the version, seven names of 16 bytes
// each, a Pascal string in each (Inside Macintosh, "The Start Manager"):
//
//   0x0A system   0x1A shell   0x2A debugger   0x3A disassembler
//   0x4A startup screen   0x5A startup program   0x6A clipboard

export const BOOT_NAMES = { system: 0x0a, shell: 0x1a, debugger: 0x2a, disassembler: 0x3a, screen: 0x4a, hello: 0x5a, clipboard: 0x6a };

export function bootName(volume, field) {
  const at = BOOT_NAMES[field];
  return volume.subarray(at + 1, at + 1 + volume[at]).toString('latin1');
}

export function setBootName(volume, field, name) {
  if (volume.readUInt16BE(0) !== 0x4c4b) throw new Error('the volume has no boot blocks');
  if (name.length > 15) throw new Error(`a boot block name is at most 15 bytes: ${name}`);
  const at = BOOT_NAMES[field];
  volume.fill(0x20, at + 1, at + 16);
  volume[at] = name.length;
  volume.write(name, at + 1, 'latin1');
}

// A Mac Plus screen -- 342 rows of 64 bytes, a set bit black -- as a PNG,
// grey, for people to look at.
export function screenPng(screen, width = 512, height = 342) {
  const raw = Buffer.alloc((width + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (width + 1)] = 0;
    for (let x = 0; x < width; x++) {
      const on = screen[y * (width / 8) + (x >> 3)] & (0x80 >> (x & 7));
      raw[y * (width + 1) + 1 + x] = on ? 0 : 255;
    }
  }
  const table = Array.from({ length: 256 }, (_, n) => {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    return c >>> 0;
  });
  const crc = (buf) => {
    let c = 0xffffffff;
    for (const b of buf) c = table[(c ^ b) & 0xff] ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };
  const chunk = (type, data) => {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const td = Buffer.concat([Buffer.from(type), data]);
    const c = Buffer.alloc(4);
    c.writeUInt32BE(crc(td));
    return Buffer.concat([len, td, c]);
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk('IHDR', header),
    chunk('IDAT', deflateSync(raw)),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

/** The HFS partition of a disk with Apple's partition map: its byte
 * offset and length. */
export function hfsPartition(disk) {
  if (disk.readUInt16BE(0) !== 0x4552) throw new Error('no driver descriptor (ER) at block 0');
  const count = disk.readUInt32BE(512 + 4);
  for (let i = 0; i < count; i++) {
    const at = 512 * (1 + i);
    if (disk.readUInt16BE(at) !== 0x504d) break;
    const type = disk.subarray(at + 48, at + 80).toString('latin1').replace(/\0.*$/s, '');
    if (type === 'Apple_HFS') {
      return { offset: disk.readUInt32BE(at + 8) * 512, length: disk.readUInt32BE(at + 12) * 512 };
    }
  }
  throw new Error('no Apple_HFS partition');
}
