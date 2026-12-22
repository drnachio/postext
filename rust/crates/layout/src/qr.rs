//! QR symbols for printed links, without a renderer or a host codec.
//!
//! ISO/IEC 18004 byte mode, versions 1 to 40. Follow the selection,
//! strength upgrade and mask scoring in Postext's original video/qr.ts,
//! which credits [Project Nayuki](https://www.nayuki.io/page/qr-code-generator-library).
//! The matrix contains no quiet zone, colour or physical measurements.
mod blocks;
mod matrix;
mod penalty;

/// Requested minimum error correction. Encoding may increase it within
/// the chosen version, preserving the symbol's physical module count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Correction {
    /// Low.
    L,
    /// Medium.
    #[default]
    M,
    /// Quartile.
    Q,
    /// High.
    H,
}

impl Correction {
    /// The uppercase letter used in project presets and the exchange VDT.
    pub fn name(self) -> &'static str {
        match self {
            Self::L => "L",
            Self::M => "M",
            Self::Q => "Q",
            Self::H => "H",
        }
    }

    /// Parse a preset letter. An unknown value has no level.
    pub fn parse(token: &str) -> Option<Self> {
        match token {
            "L" => Some(Self::L),
            "M" => Some(Self::M),
            "Q" => Some(Self::Q),
            "H" => Some(Self::H),
            _ => None,
        }
    }
}

/// One horizontal dark run, in whole modules relative to the symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// First dark column, zero-based.
    pub x: usize,
    /// Row from the top, zero-based.
    pub y: usize,
    /// Number of consecutive dark modules in the row.
    pub width: usize,
}

/// A reusable monochrome symbol, bit-packed in row order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
    size: u8,
    correction: Correction,
    bits: Box<[u8]>,
}

impl Symbol {
    /// Encode the UTF-8 bytes exactly. Return `None` if the address is
    /// too long even at version 40 for the requested strength.
    pub fn encode(text: &str, minimum: Correction) -> Option<Self> {
        let plan = blocks::Plan::select(text.len(), minimum)?;
        let words = plan.interleave(text.as_bytes());
        let modules = matrix::render(plan.version, plan.level, &words);
        let mut bits = vec![0u8; modules.len().div_ceil(8)];
        for (i, &dark) in modules.iter().enumerate() {
            bits[i / 8] |= (dark & 1) << (7 - (i & 7));
        }
        Some(Self { size: (17 + 4 * plan.version) as u8, correction: plan.level, bits: bits.into() })
    }

    /// Width and height in modules.
    pub fn size(&self) -> usize {
        self.size as usize
    }
    /// Actual level after the optional strength increase.
    pub fn correction(&self) -> Correction {
        self.correction
    }
    /// Version in the range 1 to 40.
    pub fn version(&self) -> usize {
        (self.size() - 17) / 4
    }
    /// A module from the top left. Out-of-bounds coordinates are light.
    pub fn dark(&self, x: usize, y: usize) -> bool {
        x < self.size() && y < self.size() && self.bit(y * self.size() + x)
    }
    fn bit(&self, i: usize) -> bool {
        self.bits[i / 8] & (0x80 >> (i & 7)) != 0
    }
    /// Packed bits, most significant first. Rows are contiguous without
    /// byte alignment. Unused low bits in the last byte are zero.
    pub fn bits(&self) -> &[u8] {
        &self.bits
    }
    /// Every dark run exactly once, in row order. No allocation.
    pub fn runs(&self) -> impl Iterator<Item = Run> + '_ {
        let side = self.size();
        let limit = side * side;
        let mut i = 0;
        std::iter::from_fn(move || {
            while i < limit && !self.bit(i) {
                i += 1;
            }
            if i == limit {
                return None;
            }
            let first = i;
            let y = i / side;
            let end = (y + 1) * side;
            while i < end && self.bit(i) {
                i += 1;
            }
            Some(Run { x: first % side, y, width: i - first })
        })
    }
}
