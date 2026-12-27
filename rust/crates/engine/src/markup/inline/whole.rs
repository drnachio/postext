//! Pieces that 1.x reads before the emphasis of a text: code, formulas,
//! calls of notes, references, pictures. A mark inside one closes nothing
//! outside it.
use super::{Context, Reader};
use std::ops::Range;

/// The pieces of one text that have a mark of emphasis inside.
#[derive(Default)]
pub(super) struct Pieces {
    /// The address of the text. Its parts are found in it by their own.
    text: usize,
    all: Vec<Range<usize>>,
}

/// The pieces as a part of the text sees them.
#[derive(Clone, Copy, Default)]
pub(super) struct Within<'a> {
    all: &'a [Range<usize>],
    at: usize,
}

impl Pieces {
    /// `part` is a slice of the text.
    pub fn within(&self, part: &str) -> Within<'_> {
        Within { all: &self.all, at: (part.as_ptr() as usize).wrapping_sub(self.text) }
    }
}

impl Within<'_> {
    pub fn after(self, bytes: usize) -> Self {
        Self { at: self.at.wrapping_add(bytes), ..self }
    }

    /// Whether this byte is inside a piece that starts in the part.
    pub fn holds(self, byte: usize) -> bool {
        let at = self.at.wrapping_add(byte);
        let next = self.all.partition_point(|piece| piece.end <= at);
        self.all.get(next).is_some_and(|piece| (self.at..=at).contains(&piece.start))
    }

    /// Whether `marks` is in these words, outside the pieces.
    pub fn shows(self, words: &str, marks: &str) -> bool {
        words.match_indices(marks).any(|(i, _)| !self.holds(i))
    }
}

impl Reader<'_, '_> {
    pub(super) fn pieces(&mut self, raw: &str) -> Pieces {
        const MARKS: [char; 5] = ['*', '_', '~', '^', '+'];
        let mut found = Pieces { text: raw.as_ptr() as usize, all: Vec::new() };
        if self.opts.balloon
            || self.context == Context::Design
            || !raw.contains(MARKS)
            || !raw.contains(['\x60', '$', '[', '<', '{'])
        {
            return found;
        }
        let kept = self.fuel;
        let mut pos = 0;
        while let Some(next) = raw[pos..].find(['\\', '\x60', '$', '[', '<', ':', '!']) {
            if self.fuel == 0 {
                break;
            }
            pos += next;
            let tail = &raw[pos..];
            let Some(len) = self.whole(tail, raw[..pos].chars().next_back()) else {
                // The words of a directive are read.
                let name = tail[1..].bytes().take_while(u8::is_ascii_alphabetic).count();
                let words = tail.starts_with(':') && tail[1 + name..].starts_with('[');
                pos += if words { name + 2 } else { 1 };
                continue;
            };
            if !tail.starts_with('\\') && tail[..len].contains(MARKS) {
                found.all.push(pos..pos + len);
            }
            pos += len;
        }
        self.fuel = kept;
        found
    }
}
