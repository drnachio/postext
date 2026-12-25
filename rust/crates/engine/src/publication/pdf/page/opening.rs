//! Plan the tagged replacement in source order. The glyphs can arrive
//! in another order (for example, an opening quote in the body).
//! A link boundary divides the replacement, even inside a single word.
use super::super::Output;
use crate::{Error, Initial, Result, source::byte_of, vdt::LineRole};

impl Output<'_> {
    pub(super) fn plan_opening(&mut self, i: usize, root: usize, cap: &Initial) -> Result<()> {
        let read = self.book.items[i].read;
        let text = read.text.ok_or(Error::InvalidPosition)?;
        let units = cap.word_rest + cap.exchange_plain.len();
        let mut start = 0;
        let mut from = 0;
        let mut owner = None;
        // A sentinel after the word flushes its last part. Runs differing
        // only in weight or color retain a single replacement.
        let boundaries = text
            .spans
            .iter()
            .enumerate()
            .take_while(|(_, s)| s.range.start < units)
            .map(|(k, s)| (s.range.start, Some(k)))
            .chain(std::iter::once((units, None)));
        for (end, span) in boundaries {
            let link = span.filter(|&k| self.link(i, super::Words::Line(LineRole::Body), k).is_some());
            if end > start && (end == units || owner != link) {
                let bytes = byte_of(&cap.word[from..], end - start).ok_or(Error::InvalidPosition)?;
                let word = &cap.word[from..from + bytes];
                let limit = text.original_range(start..end).ok_or(Error::InvalidPosition)?.end;
                let separator = if end == units { read.initial_separator() } else { "" };
                let parent = match owner {
                    None => Some(root),
                    Some(k) => self.tags.inline(Some(root), k, "Link"),
                };
                self.tags.opening(parent, i, limit, word, separator);
                start = end;
                from += bytes;
            }
            owner = link;
        }
        Ok(())
    }
}
