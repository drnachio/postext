//! Pieces that 1.x reads before the emphasis of a text: code, formulas,
//! calls of notes, references, citations, pictures. A mark inside one closes nothing
//! outside it.
use super::{Context, Reader, close};
use postext_parse::edges::is_ruby_base_char;
use std::ops::Range;

/// The marks of emphasis.
pub(super) const MARKS: [char; 5] = ['*', '_', '~', '^', '+'];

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
}

impl Reader<'_, '_> {
    /// Where the bar and the last brace of `{base|reading}` are. A brace, a bar
    /// or a backslash in a piece of the base belongs to the piece. Any other
    /// brace in it makes the whole plain text, as does a base whose only
    /// letters to read are in an object, a formula or a call.
    pub(super) fn short_reading(&mut self, t: &str) -> Option<(usize, usize)> {
        let mut bar = None;
        let mut read = false;
        let mut pos = 1;
        while let Some(c) = t[pos..].chars().next() {
            self.fuel = self.fuel.checked_sub(1)?;
            let tail = &t[pos..];
            let mut take = c.len_utf8();
            match c {
                '}' => {
                    return bar.filter(|bar| read && pos > bar + 1).map(|bar| (bar, pos));
                }
                '{' | '\n' | '\u{2028}' => return None,
                '|' => bar = bar.or(Some(pos)),
                _ if bar.is_none() || c == '\\' => {
                    let mark = tail.strip_prefix(":mark").and_then(|words| close(words, '[', ']', &mut self.fuel));
                    let marked = mark.map(|end| end + 6);
                    let found = marked.or_else(|| self.whole(tail, t[..pos].chars().next_back()));
                    if let Some(len) = found {
                        take = len;
                        // The attributes of an object are part of it.
                        if ([":chip[", ":conum[", ":mark["].iter().any(|m| tail.starts_with(m))
                            || self.opts.icons && tail.starts_with(":icon["))
                            && tail[len..].starts_with('{')
                        {
                            take += self.find(&tail[len..], '}')? + 1;
                        }
                    }
                    // Neither of these is an object here.
                    let plain = tail.starts_with(":conum[") || !self.opts.icons && tail.starts_with(":icon[");
                    let words = marked.is_some() || found.is_none() || plain || matches!(c, '\\' | '\x60');
                    read |= bar.is_none() && words && tail[..found.unwrap_or(take)].chars().any(is_ruby_base_char);
                }
                _ => (),
            }
            pos += take;
        }
        None
    }

    pub(super) fn pieces(&mut self, raw: &str) -> Pieces {
        let mut found = Pieces { text: raw.as_ptr() as usize, all: Vec::new() };
        if self.opts.balloon
            || self.context == Context::Design
            || !raw.contains(MARKS)
            || !raw.contains(['\x60', '$', '[', '<', '{', '@'])
        {
            return found;
        }
        let kept = self.fuel;
        let mut pos = 0;
        while let Some(next) = raw[pos..].find(['\\', '\x60', '$', '[', '<', ':', '!', '@']) {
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
