//! What a composer asks more than once. It measures a word and then sets it,
//! so that the shaping of the first serves the second, and it looks for the
//! face of each character of both.
use rustybuzz::{BufferClusterLevel, BufferFlags, Direction, GlyphBuffer, Script};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

/// A power of two. A word takes the place of another one with its hash.
const SLOTS: usize = 1 << 11;
const LONGEST: usize = 48;

/// The characters of a plane in groups of 256, with two bits for each one:
/// whether it was looked for, and whether the font has it.
pub(crate) struct Coverage([OnceLock<Box<[AtomicU32; 16]>>; 256]);

impl Default for Coverage {
    fn default() -> Self {
        Self([const { OnceLock::new() }; 256])
    }
}

impl Coverage {
    pub fn has(&self, character: u32, find: impl FnOnce() -> bool) -> bool {
        let Some(group) = self.0.get((character >> 8) as usize) else { return find() };
        let group = group.get_or_init(Box::default);
        let (word, at) = (&group[(character >> 4 & 15) as usize], (character & 15) * 2);
        match word.load(Ordering::Relaxed) >> at & 3 {
            0 => {
                let has = find();
                word.fetch_or((1 | u32::from(has) << 1) << at, Ordering::Relaxed);
                has
            }
            known => known == 3,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Key {
    pub font: u32,
    pub direction: Direction,
    pub script: Option<Script>,
    pub language: u32,
    pub features: u32,
}

#[derive(Clone, Default)]
struct Word {
    key: Option<Key>,
    text: Vec<u16>,
    glyphs: Vec<i32>,
}

#[derive(Default)]
pub(crate) struct Recall(Vec<Word>);

/// Whether a text is shaped alike to measure it and to set it.
fn plain(text: &[u16]) -> bool {
    (1..=LONGEST).contains(&text.len()) && text.iter().all(|&c| c >= 0x20)
}

/// The clusters asked for a measured word. They do not change its glyphs.
pub(crate) fn clusters(text: &[u16], from: usize, to: usize, spaced: bool) -> Option<BufferClusterLevel> {
    (from == 0 && to == text.len() && !spaced && plain(text)).then_some(BufferClusterLevel::MonotoneGraphemes)
}

/// Whether a word is set with the options that it was measured with.
pub(crate) fn asked(text: &[u16], from: usize, to: usize, level: BufferClusterLevel, flags: BufferFlags) -> bool {
    from == 0
        && to == text.len()
        && matches!(level, BufferClusterLevel::MonotoneGraphemes)
        && flags.is_empty()
        && plain(text)
}

pub(crate) fn write(buffer: &GlyphBuffer, out: &mut Vec<i32>) {
    for (info, at) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
        let glyph = [info.glyph_id as i32, info.cluster as i32, at.x_advance, at.y_advance, at.x_offset, at.y_offset];
        out.extend_from_slice(&glyph);
    }
}

impl Recall {
    fn slot(key: &Key, text: &[u16]) -> usize {
        let mut hash = u64::from(key.font) ^ u64::from(key.features) << 16 ^ u64::from(key.language) << 32;
        for &c in text {
            hash = (hash ^ u64::from(c)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            hash ^= hash >> 29;
        }
        hash as usize & (SLOTS - 1)
    }
    pub fn keep(&mut self, key: Key, text: &[u16], buffer: &GlyphBuffer) {
        if self.0.is_empty() {
            self.0.resize(SLOTS, Word::default());
        }
        let word = &mut self.0[Self::slot(&key, text)];
        word.key = Some(key);
        word.text.clear();
        word.text.extend_from_slice(text);
        word.glyphs.clear();
        write(buffer, &mut word.glyphs);
    }
    pub fn find(&self, key: &Key, text: &[u16]) -> Option<&[i32]> {
        let word = self.0.get(Self::slot(key, text))?;
        (word.key.as_ref() == Some(key) && word.text == text).then_some(&word.glyphs)
    }
    /// Before a font number names another font.
    pub fn clear(&mut self) {
        self.0.clear();
    }
}
