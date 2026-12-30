//! Public break addresses count items within each forced piece. The
//! solver may revisit an earlier piece to tighten or loosen the setting.
use crate::utf16::Utf16 as _;
use postext_measure::rich::RichParagraphMeasurer;

const STRIDE: u64 = 1 << 24;

struct Piece {
    offset: usize,
    blank: bool,
    requested: Vec<u32>,
    accepted: Vec<u32>,
}

pub(in crate::paragraph) struct Traces {
    pieces: Vec<Piece>,
    small: u8,
}

impl Traces {
    pub fn new(text: &str, fixed: &[u64], small: u8) -> Self {
        let mut offset = 0;
        let mut at = 0;
        let pieces = text
            .split(super::super::forced::BREAKS)
            .enumerate()
            .map(|(i, part)| {
                let end = (i as u64 + 1) * STRIDE;
                let mut requested = vec![];
                while let Some(&v) = fixed.get(at).filter(|v| **v < end) {
                    requested.push((v % STRIDE) as u32);
                    at += 1;
                }
                let piece = Piece { offset, blank: part.trim().is_empty(), requested, accepted: vec![] };
                offset += part.utf16_len() + 1;
                piece
            })
            .collect();
        Self { pieces, small }
    }

    pub fn begin(&self, offset: usize, worker: &mut RichParagraphMeasurer) {
        if let Ok(i) = self.pieces.binary_search_by_key(&offset, |p| p.offset) {
            worker.exchange_breaks(false, &self.pieces[i].requested, self.small);
        }
    }

    pub fn record(&mut self, offset: usize, items: &[u32]) {
        if let Ok(i) = self.pieces.binary_search_by_key(&offset, |p| p.offset) {
            let piece = &mut self.pieces[i];
            piece.accepted.clear();
            piece.accepted.extend_from_slice(items);
        }
    }

    pub fn collect(self) -> Vec<u64> {
        let mut all = vec![];
        for (i, piece) in self.pieces.into_iter().enumerate() {
            if piece.accepted.is_empty() && !piece.blank {
                return vec![];
            }
            all.extend(piece.accepted.into_iter().map(|b| i as u64 * STRIDE + u64::from(b)));
        }
        all
    }
}
