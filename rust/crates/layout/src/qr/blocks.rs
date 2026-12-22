//! Construct byte-mode data words and interleave Reed–Solomon blocks.
use super::Correction;

const LEVELS: [Correction; 4] = [Correction::L, Correction::M, Correction::Q, Correction::H];

// Per-version block sizes from the existing Postext byte-mode tables.
// Entry zero is unused.
const ECC: [[u8; 41]; 4] = [
    [
        0, 7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28, 30, 30, 26, 28, 30,
        30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        0, 10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28, 28, 28, 28, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
    ],
    [
        0, 13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30, 30, 30, 30, 28, 30,
        30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        0, 17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24, 30, 30, 30, 30, 30,
        30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
];
const BLOCKS: [[u8; 41]; 4] = [
    [
        0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13, 14, 15, 16, 17, 18,
        19, 19, 20, 21, 22, 24, 25,
    ],
    [
        0, 1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25, 26, 28, 29,
        31, 33, 35, 37, 38, 40, 43, 45, 47, 49,
    ],
    [
        0, 1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27, 29, 34, 34, 35, 38, 40,
        43, 45, 48, 51, 53, 56, 59, 62, 65, 68,
    ],
    [
        0, 1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32, 35, 37, 40, 42, 45,
        48, 51, 54, 57, 60, 63, 66, 70, 74, 77, 81,
    ],
];

pub(super) struct Plan {
    pub version: usize,
    pub level: Correction,
    total: usize,
    ecc: usize,
    blocks: usize,
}

impl Plan {
    fn new(version: usize, level: Correction) -> Self {
        let mut modules = (16 * version + 128) * version + 64;
        if version >= 2 {
            let count = version / 7 + 2;
            modules -= (25 * count - 10) * count - 55;
            if version >= 7 {
                modules -= 36;
            }
        }
        Self {
            version,
            level,
            total: modules / 8,
            ecc: ECC[level as usize][version] as usize,
            blocks: BLOCKS[level as usize][version] as usize,
        }
    }

    fn capacity(&self) -> usize {
        self.total - self.ecc * self.blocks
    }
    fn fits(&self, bytes: usize) -> bool {
        // Four mode bits, an 8- or 16-bit count and four terminator bits.
        bytes <= self.capacity() - if self.version <= 9 { 2 } else { 3 }
    }
    pub fn select(bytes: usize, minimum: Correction) -> Option<Self> {
        let version = (1..=40).find(|&v| Self::new(v, minimum).fits(bytes))?;
        LEVELS[minimum as usize..].iter().rev().map(|&level| Self::new(version, level)).find(|p| p.fits(bytes))
    }

    pub fn interleave(&self, text: &[u8]) -> Vec<u8> {
        let mut data = Vec::with_capacity(self.capacity());
        if self.version <= 9 {
            data.push(0x40 | (text.len() >> 4) as u8);
        } else {
            data.push(0x40 | (text.len() >> 12) as u8);
            data.push((text.len() >> 4) as u8);
        }
        let mut pending = (text.len() as u8) << 4;
        for &b in text {
            data.push(pending | (b >> 4));
            pending = b << 4;
        }
        data.push(pending);
        let mut pad = 0xec;
        while data.len() < self.capacity() {
            data.push(pad);
            pad ^= 0xec ^ 0x11;
        }

        // Scatter the data and checksum of each block directly to its
        // final columns. The last data column omits the shorter blocks.
        let mut out = vec![0; self.total];
        let base = self.capacity() / self.blocks;
        let short = self.blocks - self.capacity() % self.blocks;
        let mut polynomial = [0; 30];
        let divisor = &mut polynomial[..self.ecc];
        generator(divisor);
        let mut at = 0;
        for block in 0..self.blocks {
            let len = base + usize::from(block >= short);
            let mut remainder = [0; 30];
            for (i, &word) in data[at..at + len].iter().enumerate() {
                let col = i * self.blocks + block;
                out[if i == base { col - short } else { col }] = word;
                let feedback = word ^ remainder[0];
                for j in 0..self.ecc {
                    let next = if j + 1 == self.ecc { 0 } else { remainder[j + 1] };
                    remainder[j] = next ^ multiply(divisor[j], feedback);
                }
            }
            at += len;
            for (i, &value) in remainder[..self.ecc].iter().enumerate() {
                out[self.capacity() + i * self.blocks + block] = value;
            }
        }
        out
    }
}

fn multiply(x: u8, y: u8) -> u8 {
    let mut product = 0u8;
    for bit in (0..8).rev() {
        product = (product << 1) ^ ((product >> 7) * 0x1d) ^ (((y >> bit) & 1) * x);
    }
    product
}

fn generator(out: &mut [u8]) {
    out[out.len() - 1] = 1;
    let mut root = 1;
    for _ in 0..out.len() {
        for i in 0..out.len() {
            out[i] = multiply(out[i], root) ^ out.get(i + 1).copied().unwrap_or(0);
        }
        root = multiply(root, 2);
    }
}
