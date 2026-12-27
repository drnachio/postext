//! The styled range belongs to the original paragraph. It can cross
//! inline marks. Keep one float and the original source order instead
//! of rebuilding the first word from a sequence of painted lines.
use super::{
    N, Reader, Xml,
    assets::family,
    inline::{leave_link, marked},
    nest::link_runs,
};
use crate::{Error, Initial, Result, markup::Text, source::byte_of};
use std::fmt::Write;
use std::ops::Range;

pub(super) fn byte(text: &str, units: usize) -> Result<usize> {
    byte_of(text, units).ok_or(Error::InvalidPosition)
}

impl Reader<'_> {
    fn cap_tag(&self, out: &mut String, cap: &Initial) -> Result<()> {
        let run = cap.letter.runs.first().ok_or(Error::InvalidPosition)?;
        let face = self.book.view.fonts().get(run.font).ok_or(Error::InvalidPosition)?;
        let whole = &face.descriptor().family;
        let name = family(crate::font::instances::base_family(whole));
        write!(
            out,
            r#"<span class="pt-dropcap pt-dropcap-{}-{}" style="font-family:&quot;{}&quot;;font-weight:{};font-size:{}em;color:{};"#,
            cap.lines,
            cap.sink,
            Xml(&name),
            run.weight,
            N(cap.lines as f64 * 1.25),
            run.color.hex()
        )?;
        if run.italic {
            out.push_str("font-style:italic;")
        }
        if whole.contains('@') {
            let axes = super::css::settings(self.book.view.fonts(), whole);
            write!(out, "font-variation-settings:{};", Xml(&axes))?;
        }
        out.push_str("\">");
        Ok(())
    }

    // Only the prefix can precede the letter. Emit source slices covered
    // by each run, so a change of emphasis does not create two initials.
    fn marked_range(&self, out: &mut String, i: usize, t: &Text, range: Range<usize>, outer: bool) -> Result<()> {
        if range.is_empty() {
            return Ok(());
        }
        let mut open = None;
        for (k, (span, text)) in t.runs().enumerate() {
            if span.range.start >= range.end {
                break;
            }
            if span.range.end <= range.start {
                continue;
            }
            let a = byte(text, range.start.saturating_sub(span.range.start))?;
            let b = byte(text, range.end.min(span.range.end) - span.range.start)?;
            let link = !outer && self.enter_link(out, &mut open, (i, k), span, true)?;
            marked(out, span, &text[a..b], true, self.book.references(), false)?;
            if link {
                out.push_str("</a>");
            }
        }
        leave_link(out, &mut open);
        Ok(())
    }

    /// Return where the link starts that continues into the body.
    pub(super) fn opening(&self, out: &mut String, i: usize, t: &Text, cap: &Initial) -> Result<Option<usize>> {
        let range = &cap.exchange_plain;
        let mut k = 0;
        let mut link = None;
        while link.is_none() && t.spans.get(k).is_some_and(|s| s.range.start < range.end) {
            let rest = &t.value[byte(&t.value, t.spans[k].range.start)?..];
            let runs = link_runs(t, k, rest);
            k = runs.as_ref().map_or(k + 1, |r| r.end);
            link = runs.filter(|r| t.spans[r.end - 1].range.end > range.end);
        }
        let start = link.as_ref().map_or(range.start, |r| t.spans[r.start].range.start);
        // A quotation mark in the initial goes into a link that starts after
        // it, or the letter and the rest of its word would be two links.
        let from = start.min(range.start);
        let lead = &t.value[byte(&t.value, from)?..byte(&t.value, start)?];
        let link = link.filter(|_| !lead.contains(char::is_alphanumeric));
        self.marked_range(out, i, t, 0..from, false)?;
        let mut outer = false;
        if let Some(r) = link {
            outer = self.open_link(out, i, r.start, &t.spans[r.start], true)?;
        }
        self.marked_range(out, i, t, from..range.start, outer)?;
        self.cap_tag(out, cap)?;
        self.marked_range(out, i, t, range.clone(), outer)?;
        out.push_str("</span>");
        Ok(outer.then_some(start))
    }
}
/// Keep a generated break in the artwork only. A free joint inside a
/// URL can also be marked hyphenated and end in a literal ASCII dash.
pub(super) fn copy_text(line: &crate::PlacedLine) -> &str {
    &line.text()[copied(line)]
}
fn copied(line: &crate::PlacedLine) -> Range<usize> {
    let text = line.text();
    let start = usize::from(line.line.repeated_hyphen && text.starts_with('-'));
    start..text.len() - usize::from(line.line.inserted_hyphen && text[start..].ends_with('-'))
}

/// Whether the generated hyphen stands for the raised dot of a Catalan
/// `l·l`, which a copy of the text gets back.
pub(super) fn replaced_dot(line: &crate::PlacedLine) -> bool {
    line.line.inserted_hyphen
        && (line.text().ends_with("l-") || line.text().ends_with("L-"))
        && line.line.glyphs.iter().max_by_key(|g| g.cluster).is_some_and(|g| g.source_start < g.source_end)
}

/// A slice of a physical line in the selectable layer. A punctuation
/// prefix can precede the initial in the DOM while occupying a different
/// position in the text layer and in the original SVG.
pub(super) struct Piece<'a> {
    pub line: &'a crate::PlacedLine,
    pub range: Range<usize>,
    pub bounds: crate::Rect,
    pub after: &'a str,
    pub design: Option<&'a crate::markup::Text>,
    /// A surrounding design anchor already handles all lines of this field.
    pub linked: bool,
}
impl<'a> From<&'a crate::PlacedLine> for Piece<'a> {
    fn from(line: &'a crate::PlacedLine) -> Self {
        Self {
            line,
            range: copied(line),
            design: None,
            linked: false,
            bounds: line.advance_bounds(),
            after: if replaced_dot(line) {
                "·"
            } else if (line.role.is_text() && line.role != crate::vdt::LineRole::Body) || line.line.hyphenated {
                ""
            } else {
                "\n"
            },
        }
    }
}
impl<'a> Piece<'a> {
    pub fn split(f: &'a crate::Fragment) -> Option<(Self, Self)> {
        let cap = f.opening.as_deref()?.initial.as_ref()?;
        let n = cap.exchange_plain.start;
        if n == 0 {
            return None;
        }
        let prefix = &cap.word[..byte_of(&cap.word, n)?];
        let body = f.lines.iter().find(|l| l.role == crate::vdt::LineRole::Body)?;
        if !body.text().starts_with(prefix) {
            return None;
        }
        let part = |lead: bool| {
            let mut s = Piece::from(body);
            if lead {
                s.range.end = prefix.len();
                s.after = "";
            } else {
                s.range.start = prefix.len();
            }
            let mut min = f64::INFINITY;
            let mut max = f64::NEG_INFINITY;
            for g in body.line.glyphs.iter().filter(|g| ((g.cluster as usize) < n) == lead) {
                min = min.min(g.pen);
                max = max.max(g.pen + g.advance);
            }
            if min <= max {
                s.bounds.x = body.origin().x + min;
                s.bounds.width = max - min;
            }
            s
        };
        Some((part(true), part(false)))
    }
}
