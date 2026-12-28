//! Text for reading applications. Atomic objects keep one unit in the
//! original string so text positions and cluster indices remain valid.
use super::{Chip, InlineBoxKind, Line};
use std::borrow::Cow;

impl Chip {
    /// Logical words of a label, the accessible description of an empty
    /// field, or the resolved CSS colour of a swatch. An unresolved
    /// swatch returns `?`. An unnamed empty box has an empty name.
    pub fn accessible_name(&self) -> Cow<'_, str> {
        if self.kind == InlineBoxKind::Swatch {
            return if self.named_swatch { Cow::Owned(self.background.css_hex()) } else { Cow::Borrowed("?") };
        }
        if let Some(alt) = &self.alt {
            return Cow::Borrowed(alt);
        }
        // A formula in the box has its TeX as its name.
        let label = self.label.as_ref().map_or(Cow::Borrowed(""), |l| l.line.accessible_text());
        let fallback = || {
            self.attrs
                .get("tooltip")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .or(self.field.as_deref())
                .or_else(|| self.attrs.get(crate::exercises::print::BLANK).map(String::as_str))
                .unwrap_or_default()
        };
        if label.is_empty() { Cow::Borrowed(fallback()) } else { label }
    }
}

impl Line {
    /// Read the line in logical text order, expanding each typed label,
    /// formula and colour sample once. The result borrows [Self::text] when
    /// there are no replacements. For a caret, source mapping, or
    /// glyph lookup always use the original line offsets.
    pub fn accessible_text(&self) -> Cow<'_, str> {
        // The hyphen that a paragraph gives is no part of its text.
        let text = if self.given_hyphen { self.text.strip_suffix('-').unwrap_or(&self.text) } else { &*self.text };
        if !text.contains(['\u{2064}', '\u{e1a0}', '\u{fffc}']) {
            return Cow::Borrowed(text);
        }
        let mut boxes = self
            .runs
            .iter()
            .filter_map(|r| {
                let name = if let Some(chip) = &r.chip {
                    chip.accessible_name()
                } else {
                    Cow::Borrowed(r.equation.as_ref()?.formula.tex())
                };
                Some((&r.text, name))
            })
            .collect::<Vec<_>>();
        if boxes.is_empty() {
            return Cow::Borrowed(text);
        }
        boxes.sort_unstable_by_key(|(r, _)| r.start);
        let mut out = String::with_capacity(text.len());
        let mut at = 0;
        for (range, name) in boxes {
            if at > range.start || range.is_empty() {
                continue;
            }
            out.push_str(&text[at..range.start]);
            out.push_str(&name);
            at = range.end;
        }
        out.push_str(&text[at..]);
        Cow::Owned(out)
    }
}
