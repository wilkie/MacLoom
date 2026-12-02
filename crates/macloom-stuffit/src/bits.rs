//! Bit readers, both orders, and canonical prefix codes.

/// Bits read low bit first from each byte, as method 13 reads them.
#[derive(Debug)]
pub struct LowFirst<'a> {
    bytes: &'a [u8],
    at: usize,
    bit: u32,
}

impl<'a> LowFirst<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            at: 0,
            bit: 0,
        }
    }

    /// The next bit; past the end, nought (a decoder's end marker comes
    /// first in a sound stream).
    pub fn bit(&mut self) -> u32 {
        let byte = self.bytes.get(self.at).copied().unwrap_or(0);
        let b = u32::from(byte >> self.bit) & 1;
        self.bit += 1;
        if self.bit == 8 {
            self.bit = 0;
            self.at += 1;
        }
        b
    }

    /// `n` bits, the first read the lowest.
    pub fn bits(&mut self, n: u32) -> u32 {
        (0..n).fold(0, |v, i| v | self.bit() << i)
    }

    /// The next whole byte, any bits of the current one passed over.
    pub fn byte(&mut self) -> u8 {
        if self.bit != 0 {
            self.bit = 0;
            self.at += 1;
        }
        let b = self.bytes.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        b
    }

    pub fn exhausted(&self) -> bool {
        self.at >= self.bytes.len()
    }
}

/// Bits read high bit first, as Arsenic reads them.
#[derive(Debug)]
pub struct HighFirst<'a> {
    bytes: &'a [u8],
    at: usize,
    bit: u32,
}

impl<'a> HighFirst<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            at: 0,
            bit: 0,
        }
    }

    pub fn bit(&mut self) -> u32 {
        let byte = self.bytes.get(self.at).copied().unwrap_or(0);
        let b = u32::from(byte >> (7 - self.bit)) & 1;
        self.bit += 1;
        if self.bit == 8 {
            self.bit = 0;
            self.at += 1;
        }
        b
    }

    /// `n` bits, the first read the highest.
    pub fn bits(&mut self, n: u32) -> u32 {
        (0..n).fold(0, |v, _| v << 1 | self.bit())
    }
}

/// A prefix code as a binary tree: each node its two branches, a leaf its
/// symbol.
#[derive(Clone, Debug)]
pub struct Code {
    nodes: Vec<Node>,
}

#[derive(Clone, Copy, Debug)]
enum Node {
    Branch([Option<usize>; 2]),
    Leaf(u16),
}

impl Code {
    fn empty() -> Self {
        Self {
            nodes: vec![Node::Branch([None, None])],
        }
    }

    /// A symbol given the code whose bits, read first to last, are `bits`
    /// taken from the high end (`len` of them).
    fn add(&mut self, symbol: u16, bits: u32, len: u32) -> Result<(), &'static str> {
        let mut node = 0;
        for i in (0..len).rev() {
            let b = (bits >> i & 1) as usize;
            let Node::Branch(br) = self.nodes[node] else {
                return Err("a code under another");
            };
            node = if let Some(n) = br[b] {
                n
            } else {
                let n = self.nodes.len();
                self.nodes.push(if i == 0 {
                    Node::Leaf(symbol)
                } else {
                    Node::Branch([None, None])
                });
                if let Node::Branch(br) = &mut self.nodes[node] {
                    br[b] = Some(n);
                }
                n
            };
        }
        Ok(())
    }

    /// The canonical code of these lengths: by length, then by symbol, the
    /// shortest all noughts; a length of 0 or less, no code.
    pub fn canonical(lengths: &[i32]) -> Result<Self, &'static str> {
        let mut code = Self::empty();
        let mut next = 0u32;
        let max = lengths.iter().copied().max().unwrap_or(0).clamp(0, 32);
        for len in 1..=max {
            for (symbol, &l) in lengths.iter().enumerate() {
                if l == len {
                    code.add(symbol as u16, next, len as u32)?;
                    next += 1;
                }
            }
            next <<= 1;
        }
        Ok(code)
    }

    /// A code from symbols' codes given low bit first (the first bit read
    /// the lowest), with their lengths.
    pub fn low_bit_first(codes: &[u16], lengths: &[u8]) -> Result<Self, &'static str> {
        let mut code = Self::empty();
        for (symbol, (&c, &len)) in codes.iter().zip(lengths).enumerate() {
            let len = u32::from(len);
            let reversed = (0..len).fold(0, |v, i| v << 1 | (u32::from(c) >> i & 1));
            code.add(symbol as u16, reversed, len)?;
        }
        Ok(code)
    }

    /// The next symbol, bit by bit from the root.
    pub fn read(&self, bits: &mut LowFirst<'_>) -> Result<u16, &'static str> {
        let mut node = 0;
        loop {
            match self.nodes[node] {
                Node::Leaf(s) => return Ok(s),
                Node::Branch(br) => {
                    if bits.exhausted() {
                        return Err("the stream ended inside a code");
                    }
                    node = br[bits.bit() as usize].ok_or("no such code")?;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_codes() {
        // Lengths 2, 1, 3, 3: codes 10, 0, 110, 111 (first bit first).
        let code = Code::canonical(&[2, 1, 3, 3]).unwrap();
        // Read low bit first: 0 (symbol 1), then 1,0 (symbol 0), then
        // 1,1,1 (symbol 3) -- bits 0, 1, 0, 1, 1, 1 = 0b111010.
        let data = [0b0011_1010];
        let mut r = LowFirst::new(&data);
        assert_eq!(code.read(&mut r), Ok(1));
        assert_eq!(code.read(&mut r), Ok(0));
        assert_eq!(code.read(&mut r), Ok(3));
    }
}
