//! The compression methods: 0 stored, 1 RLE90, 13 (StuffIt 3's LZ and
//! Huffman), 15 (Arsenic, StuffIt 5's block sorting).

use crate::bits::{Code, HighFirst, LowFirst};
use crate::tables;

/// A fork's bytes unpacked by its method, `len` of them.
pub fn unpack(method: u8, packed: &[u8], len: usize) -> Result<Vec<u8>, String> {
    match method {
        0 => Ok(packed[..len.min(packed.len())].to_vec()),
        1 => Ok(rle90(packed, len)),
        13 => method13(packed, len),
        15 => arsenic(packed, len),
        m => Err(format!("method {m} is not read yet")),
    }
}

/// RLE90: $90 then a count repeats the byte before it, the count less one
/// more times; $90 0 is $90 itself.
fn rle90(packed: &[u8], len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    let mut i = 0;
    while i < packed.len() && out.len() < len {
        let b = packed[i];
        i += 1;
        if b != 0x90 {
            out.push(b);
            continue;
        }
        let n = packed.get(i).copied().unwrap_or(0);
        i += 1;
        if n == 0 {
            out.push(0x90);
        } else if let Some(&last) = out.last() {
            for _ in 1..n {
                out.push(last);
            }
        }
    }
    out.truncate(len);
    out
}

/// Method 13's three codes, read from the stream through the meta code.
fn read_lengths(bits: &mut LowFirst<'_>, meta: &Code, count: usize) -> Result<Vec<i32>, String> {
    let mut lengths = vec![0i32; count];
    let mut length = 0i32;
    let mut i = 0;
    while i < count {
        let sym = meta.read(bits)?;
        match sym {
            31 => length = -1,
            32 => length += 1,
            33 => length -= 1,
            34 => {
                if bits.bit() == 1 && i < count {
                    lengths[i] = length;
                    i += 1;
                }
            }
            35 => {
                let n = bits.bits(3) + 2;
                for _ in 0..n {
                    if i < count {
                        lengths[i] = length;
                        i += 1;
                    }
                }
            }
            36 => {
                let n = bits.bits(6) + 10;
                for _ in 0..n {
                    if i < count {
                        lengths[i] = length;
                        i += 1;
                    }
                }
            }
            v => length = i32::from(v) + 1,
        }
        if i < count {
            lengths[i] = length;
        }
        i += 1;
    }
    Ok(lengths)
}

fn widen(l: &[u8]) -> Vec<i32> {
    l.iter().map(|&x| i32::from(x)).collect()
}

/// Method 13: LZSS in a 64K window, its literals and lengths by one code
/// after a literal and another after a match, its offsets' bit lengths by a
/// third -- the codes given in the stream, or one of five sets.
fn method13(packed: &[u8], len: usize) -> Result<Vec<u8>, String> {
    let mut bits = LowFirst::new(packed);
    let head = bits.byte();
    let set = head >> 4;
    let (first, second, offset) = if set == 0 {
        let meta = Code::low_bit_first(&tables::META_CODES, &tables::META_LENGTHS)?;
        let first = Code::canonical(&read_lengths(&mut bits, &meta, 321)?)?;
        let second = if head & 0x08 != 0 {
            first.clone()
        } else {
            Code::canonical(&read_lengths(&mut bits, &meta, 321)?)?
        };
        let offset = Code::canonical(&read_lengths(&mut bits, &meta, usize::from(head & 7) + 10)?)?;
        (first, second, offset)
    } else if set <= 5 {
        let (f, s, o) = tables::SETS[usize::from(set) - 1];
        (
            Code::canonical(&widen(f))?,
            Code::canonical(&widen(s))?,
            Code::canonical(&widen(o))?,
        )
    } else {
        return Err(format!("method 13: no code set {set}"));
    };
    let mut out: Vec<u8> = Vec::with_capacity(len);
    let mut current = &first;
    while out.len() < len {
        let sym = current.read(&mut bits)?;
        if sym < 0x100 {
            out.push(sym as u8);
            current = &first;
            continue;
        }
        current = &second;
        let length = match sym {
            0x100..0x13E => usize::from(sym - 0x100) + 3,
            0x13E => bits.bits(10) as usize + 65,
            0x13F => bits.bits(15) as usize + 65,
            _ => break,
        };
        let bl = u32::from(offset.read(&mut bits)?);
        let distance = match bl {
            0 => 1,
            1 => 2,
            n => (1usize << (n - 1)) + bits.bits(n - 1) as usize + 1,
        };
        if distance > out.len() {
            return Err("method 13: a match before the start".into());
        }
        for _ in 0..length {
            let b = out[out.len() - distance];
            out.push(b);
        }
    }
    out.truncate(len);
    Ok(out)
}

/// An adaptive frequency model, as Arsenic's arithmetic decoder uses it.
#[derive(Debug, Clone)]
struct Model {
    first: u32,
    freq: Vec<u32>,
    total: u32,
    increment: u32,
    limit: u32,
}

impl Model {
    fn new(first: u32, last: u32, increment: u32, limit: u32) -> Self {
        let mut m = Self {
            first,
            freq: vec![0; (last - first + 1) as usize],
            total: 0,
            increment,
            limit,
        };
        m.reset();
        m
    }

    fn reset(&mut self) {
        for f in &mut self.freq {
            *f = self.increment;
        }
        self.total = self.increment * self.freq.len() as u32;
    }

    fn bump(&mut self, i: usize) {
        self.freq[i] += self.increment;
        self.total += self.increment;
        if self.total > self.limit {
            self.total = 0;
            for f in &mut self.freq {
                *f = (*f + 1) >> 1;
                self.total += *f;
            }
        }
    }
}

const NUM_BITS: u32 = 26;
const ONE: u32 = 1 << (NUM_BITS - 1);
const HALF: u32 = 1 << (NUM_BITS - 2);

/// Arsenic's arithmetic decoder.
struct Arith<'a> {
    bits: HighFirst<'a>,
    range: u32,
    code: u32,
}

impl<'a> Arith<'a> {
    fn new(packed: &'a [u8]) -> Self {
        let mut bits = HighFirst::new(packed);
        let code = bits.bits(NUM_BITS);
        Self {
            bits,
            range: ONE,
            code,
        }
    }

    fn symbol(&mut self, m: &mut Model) -> u32 {
        let unit = self.range / m.total;
        let target = self.code / unit;
        let mut cumulative = 0;
        let mut n = 0;
        while n < m.freq.len() - 1 && cumulative + m.freq[n] <= target {
            cumulative += m.freq[n];
            n += 1;
        }
        let low = unit * cumulative;
        self.code = self.code.wrapping_sub(low);
        if cumulative + m.freq[n] == m.total {
            self.range -= low;
        } else {
            self.range = m.freq[n] * unit;
        }
        while self.range <= HALF {
            self.range <<= 1;
            self.code = (self.code << 1) | self.bits.bit();
        }
        m.bump(n);
        m.first + n as u32
    }

    fn bit_string(&mut self, m: &mut Model, n: u32) -> u32 {
        (0..n).fold(0, |v, i| v | self.symbol(m) << i)
    }
}

/// Arsenic: blocks of a Burrows-Wheeler transform, their bytes by
/// move-to-front and runs of nought, coded arithmetically; some blocks
/// randomised as bzip2's first versions did; runs of four and more after.
#[allow(clippy::too_many_lines)]
fn arsenic(packed: &[u8], len: usize) -> Result<Vec<u8>, String> {
    let mut a = Arith::new(packed);
    let mut initial = Model::new(0, 1, 1, 256);
    let mut selector = Model::new(0, 10, 8, 1024);
    let mut mtf_models = [
        Model::new(2, 3, 8, 1024),
        Model::new(4, 7, 4, 1024),
        Model::new(8, 15, 4, 1024),
        Model::new(16, 31, 4, 1024),
        Model::new(32, 63, 2, 1024),
        Model::new(64, 127, 2, 1024),
        Model::new(128, 255, 1, 1024),
    ];
    if a.bit_string(&mut initial, 8) != u32::from(b'A')
        || a.bit_string(&mut initial, 8) != u32::from(b's')
    {
        return Err("Arsenic: no signature".into());
    }
    let block_bits = a.bit_string(&mut initial, 4) + 9;
    let block_size = 1usize << block_bits;
    let mut end = a.symbol(&mut initial) != 0;
    let mut out = Vec::with_capacity(len);
    let mut crc = 0xFFFF_FFFFu32;
    let mut stored_crc = None;
    while !end && out.len() < len {
        let randomized = a.symbol(&mut initial) != 0;
        let mut index = a.bit_string(&mut initial, block_bits) as usize;
        let mut mtf: Vec<u8> = (0..=255).collect();
        let mut block = Vec::with_capacity(block_size);
        let take = |mtf: &mut Vec<u8>, i: usize| {
            let b = mtf.remove(i);
            mtf.insert(0, b);
            b
        };
        loop {
            let mut sel = a.symbol(&mut selector);
            if sel < 2 {
                let (mut state, mut zeros) = (1usize, 0usize);
                while sel < 2 {
                    zeros += if sel == 0 { state } else { 2 * state };
                    state *= 2;
                    sel = a.symbol(&mut selector);
                }
                if block.len() + zeros > block_size {
                    return Err("Arsenic: a block too long".into());
                }
                let b = take(&mut mtf, 0);
                block.extend(std::iter::repeat_n(b, zeros));
            }
            let symbol = match sel {
                10 => break,
                2 => 1,
                s => a.symbol(&mut mtf_models[(s - 3) as usize]),
            } as usize;
            if block.len() >= block_size {
                return Err("Arsenic: a block too long".into());
            }
            block.push(take(&mut mtf, symbol));
        }
        if index >= block.len() {
            return Err("Arsenic: the transform's index past its block".into());
        }
        selector.reset();
        for m in &mut mtf_models {
            m.reset();
        }
        if a.symbol(&mut initial) != 0 {
            stored_crc = Some(a.bit_string(&mut initial, 32));
            end = true;
        }
        // The inverse transform: each byte's successor.
        let mut counts = [0usize; 256];
        for &b in &block {
            counts[usize::from(b)] += 1;
        }
        let mut start = [0usize; 256];
        let mut sum = 0;
        for (i, c) in counts.iter().enumerate() {
            start[i] = sum;
            sum += c;
        }
        let mut next = vec![0usize; block.len()];
        for (i, &b) in block.iter().enumerate() {
            next[start[usize::from(b)]] = i;
            start[usize::from(b)] += 1;
        }
        let (mut rand_index, mut rand_count) = (0usize, usize::from(tables::RANDOMIZATION[0]));
        // The run-length stage, afresh each block: after four of a byte,
        // the next is how many more.
        let (mut last, mut count) = (0u8, 0u32);
        for n in 0..block.len() {
            index = next[index];
            let mut byte = block[index];
            if randomized && rand_count == n {
                byte ^= 1;
                rand_index = (rand_index + 1) & 255;
                rand_count += usize::from(tables::RANDOMIZATION[rand_index]);
            }
            if count == 4 {
                count = 0;
                out.extend(std::iter::repeat_n(last, usize::from(byte)));
                continue;
            }
            if byte == last {
                count += 1;
            } else {
                count = 1;
                last = byte;
            }
            out.push(byte);
        }
    }
    out.truncate(len);
    for &b in &out {
        crc = crc32_byte(crc, b);
    }
    if let Some(stored) = stored_crc
        && stored != !crc
        && out.len() == len
    {
        return Err("Arsenic: the CRC does not agree".into());
    }
    Ok(out)
}

fn crc32_byte(crc: u32, b: u8) -> u32 {
    let mut c = crc ^ u32::from(b);
    for _ in 0..8 {
        c = if c & 1 != 0 {
            (c >> 1) ^ 0xEDB8_8320
        } else {
            c >> 1
        };
    }
    c
}

/// CRC-16 as StuffIt's classic archives keep it: polynomial $A001,
/// reflected, nought to begin.
pub fn crc16(bytes: &[u8]) -> u16 {
    let mut crc = 0u16;
    for &b in bytes {
        crc ^= u16::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xA001
            } else {
                crc >> 1
            };
        }
    }
    crc
}
