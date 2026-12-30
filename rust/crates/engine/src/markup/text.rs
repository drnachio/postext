mod lines;
mod reading;
use super::model::Jump;
use super::{Attributes, Inline, Marks, Span, Text};
use crate::Offset;
use crate::utf16::Utf16 as _;
pub(super) use reading::{BAR, Start};
use std::ops::Range;

/// Emit in logical order. Store jumps instead of a source index per character.
#[derive(Default)]
pub(super) struct Builder {
    value: String,
    first: usize,
    units: usize,
    next: usize,
    jumps: Vec<Jump>,
    spans: Vec<Span>,
    apart: bool,
}

impl Builder {
    pub(super) fn position(&self) -> usize {
        self.units
    }
    pub fn new(size: usize) -> Self {
        Self { value: String::with_capacity(size), ..Self::default() }
    }

    /// Start a run of its own, even with the marks of the last one.
    pub fn part(&mut self) {
        self.apart = true;
    }

    pub fn push(
        &mut self,
        text: &str,
        at: usize,
        marks: &Marks,
        role: Inline,
        attrs: &Attributes,
        replacement: Option<Range<usize>>,
    ) {
        if text.is_empty() {
            return;
        }
        let units = Offset::len_of(text).utf16;
        if self.units == 0 {
            self.first = at;
        } else if at != self.next {
            self.jumps.push(Jump { display: self.units as u32, original: at as u32, escaped: false, reading: false });
        }
        self.value.push_str(text);
        if !std::mem::take(&mut self.apart)
            && replacement.is_none()
            && let Some(s) = self.spans.last_mut()
            && s.replacement.is_none()
            && s.marks == *marks
            && s.role == role
            && s.attrs == *attrs
            && !matches!(role, Inline::Ruby(..))
            // Adjacent combining groups remain two independent vertical cells.
            && !(at != self.next && matches!(&role, Inline::Mark(name) if &**name == "tcy"))
        {
            s.range.end += units;
        } else {
            self.spans.push(Span {
                range: self.units..self.units + units,
                marks: marks.clone(),
                role,
                attrs: attrs.clone(),
                replacement,
            });
        }
        self.next = at + units;
        self.units += units;
    }

    /// Code suppresses inline punctuation and emphasis parsing. Its
    /// breaking spaces still follow the paragraph's whitespace rules.
    /// Keep a source jump for every discarded run, including tabs.
    pub(super) fn code(&mut self, mut text: &str, mut at: usize, marks: &Marks, attrs: &Attributes, role: Inline) {
        while !text.is_empty() {
            let n = text.find([' ', '\t']).unwrap_or(text.len());
            if n > 0 {
                self.push(&text[..n], at, marks, role.clone(), attrs, None);
                at += Offset::len_of(&text[..n]).utf16;
                text = &text[n..];
                continue;
            }
            if !self.is_empty() && !self.ends_with(' ') && !self.ends_with('\t') {
                self.push(" ", at, marks, role.clone(), attrs, None);
            }
            let rest = text.trim_start_matches([' ', '\t']);
            at += text.len() - rest.len();
            text = rest;
        }
    }

    /// The last code space is visible before a following run, but
    /// collapses at the end of a block, including nested emphasis.
    pub(super) fn finish_inline(mut self) -> Text {
        if self.spans.last().is_some_and(|s| s.role == Inline::Code) {
            self.trim_space();
        }
        self.finish()
    }

    /// Take the source positions of a text made of `pieces`, each given by
    /// where it starts in that text and in the source.
    pub(super) fn relocate(&mut self, pieces: &[(usize, usize)]) {
        let place = |at: usize| {
            let i = pieces.partition_point(|p| p.0 <= at).saturating_sub(1);
            (pieces.get(i).map_or(at, |p| at - p.0 + p.1), pieces.get(i + 1).map_or(usize::MAX, |p| p.0))
        };
        let runs = std::mem::take(&mut self.jumps);
        let first = Jump { display: 0, original: self.first as u32, escaped: false, reading: false };
        let ends = runs.iter().map(|j| j.display as usize).chain([self.units]).collect::<Vec<_>>();
        let mut next = None;
        for (run, end) in [first].iter().chain(&runs).zip(ends) {
            let (mut display, mut at) = (run.display as usize, run.original as usize);
            let mut reading = run.reading;
            while display < end {
                let (original, limit) = place(at);
                if next.is_none() {
                    self.first = original;
                } else if next != Some(original) || reading {
                    let (display, original) = (display as u32, original as u32);
                    self.jumps.push(Jump { display, original, escaped: run.escaped, reading });
                }
                let n = (end - display).min(limit - at);
                (display, at, reading) = (display + n, at + n, false);
                next = Some(original + n);
            }
        }
        for range in self.spans.iter_mut().filter_map(|s| s.replacement.as_mut()) {
            *range = place(range.start).0..place(range.end.max(1) - 1).0 + 1;
        }
    }

    pub fn plain(&mut self, text: &str, at: usize) {
        self.push(text, at, &Marks::default(), Inline::Text, &Attributes::new(), None);
    }

    pub fn ends_with(&self, c: char) -> bool {
        self.value.ends_with(c)
    }
    /// Take back the space that ends the text.
    pub(super) fn trim_space(&mut self) {
        if self.value.ends_with(' ')
            && let Some(s) = self.spans.last_mut()
        {
            self.value.pop();
            self.units -= 1;
            s.range.end -= 1;
            if s.range.is_empty() {
                self.spans.pop();
            }
            while self.jumps.last().is_some_and(|j| j.display as usize >= self.units) {
                self.jumps.pop();
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.value.is_empty()
    }

    pub fn finish(self) -> Text {
        Text {
            value: self.value.into(),
            units: self.units,
            first: self.first,
            jumps: self.jumps.into(),
            expansions: Default::default(),
            label: 0,
            given: None,
            editing: false,
            spans: self.spans.into(),
        }
    }
}

impl Text {
    pub(super) fn set_map(&mut self, positions: impl Iterator<Item = usize>) {
        let mut jumps = Vec::new();
        let mut next = 0;
        for (display, original) in positions.enumerate() {
            if display == 0 {
                self.first = original;
            } else if original != next {
                jumps.push(Jump { display: display as u32, original: original as u32, escaped: false, reading: false });
            }
            next = original + 1;
        }
        self.jumps = jumps.into();
    }

    // A literal backslash in code occupies its own display position.
    // Only gaps in the source map can hide a backslash (EF-178). Walk
    // the source once for all jumps, after resolving quotes and rewrites.
    pub(super) fn mark_escapes(&mut self, raw: &str) {
        if self.jumps.is_empty() || !raw.contains('\\') {
            return;
        }
        let mut offsets = raw.encode_utf16().enumerate().peekable();
        let mut previous = 0;
        let mut display = 0;
        let mut original = self.first;
        for jump in std::sync::Arc::make_mut(&mut self.jumps) {
            let at = jump.original as usize;
            if at > original + (jump.display as usize - display) {
                while let Some((_, c)) = offsets.next_if(|(i, _)| *i < at) {
                    previous = c
                }
                jump.escaped = previous == b'\\' as u16
                    && offsets.peek().is_some_and(|&(i, c)| i == at && c <= 127 && (c as u8).is_ascii_punctuation());
            }
            display = jump.display as usize;
            original = at;
        }
    }

    /// Take a new wording, each unit of which stands for one of the old.
    pub(super) fn rewrite(&mut self, value: String, from: &[usize]) {
        let original = self.clone();
        self.set_map(from.iter().map(|&i| original.original(i).unwrap()));
        self.carry_boundaries(&original);
        if from.len() != self.units() {
            for span in std::sync::Arc::make_mut(&mut self.spans) {
                span.range =
                    from.partition_point(|&i| i < span.range.start)..from.partition_point(|&i| i < span.range.end);
            }
            if self.spans.iter().any(|s| s.range.is_empty()) {
                self.spans = self.spans.iter().filter(|s| !s.range.is_empty()).cloned().collect();
            }
        }
        self.units = from.len();
        self.value = value.into();
    }

    pub(super) fn carry_boundaries(&mut self, from: &Self) {
        self.editing = from.editing;
        if !from.jumps.iter().any(|j| j.escaped || j.reading) {
            return;
        }
        let mut mapped = from.jumps.iter().filter(|j| j.escaped || j.reading).peekable();
        for jump in std::sync::Arc::make_mut(&mut self.jumps) {
            while mapped.next_if(|j| j.original < jump.original).is_some() {}
            if let Some(old) = mapped.next_if(|j| j.original == jump.original) {
                jump.escaped = old.escaped;
                jump.reading = old.reading;
            }
        }
    }
}

impl Text {
    /// The same words in capitals. Labels of references and formulas are
    /// left as they are.
    pub(crate) fn in_capitals(&self) -> Self {
        let mut b = Builder::new(self.value.len());
        let mut map = Vec::with_capacity(self.units());
        for (span, part) in self.runs() {
            let kept = matches!(span.role, Inline::Reference(_) | Inline::Math(_));
            let upper = if kept { None } else { crate::paragraph::capitalized(part).ok() };
            let at = self.original(span.range.start).unwrap_or_default();
            b.push(
                upper.as_deref().unwrap_or(part),
                at,
                &span.marks,
                span.role.clone(),
                &span.attrs,
                span.replacement.clone(),
            );
            map.extend(span.range.clone().map(|pos| self.original(pos).unwrap_or(at)));
        }
        let mut text = b.finish();
        text.set_map(map.into_iter());
        text.carry_boundaries(self);
        text.expansions = self.expansions.clone();
        text.label = self.label;
        text.editing = self.editing;
        text.given.clone_from(&self.given);
        text
    }

    /// Keep a generated label outside the description's Markdown mapping.
    pub(crate) fn captioned(&self, prefix: &str, label: Marks, italic: bool) -> Self {
        let mut text = self.expanded(prefix, &Default::default());
        let spans = std::sync::Arc::make_mut(&mut text.spans);
        let description = if !prefix.is_empty() {
            spans[0].marks = label;
            if spans[0].marks.italic {
                slant(&mut spans[0]);
            }
            &mut spans[1..]
        } else {
            spans
        };
        if italic {
            for span in description.iter_mut().filter(|s| !s.marks.italic) {
                span.marks.italic = true;
                slant(span);
            }
        }
        text
    }

    /// The description of a table that goes on, with the words that say so.
    /// A label without words takes back the space of its `separator`, which
    /// a caption that ends there does without.
    pub(crate) fn continued(&self, separator: &str, suffix: &str) -> Self {
        if !separator.is_empty()
            && let [label] = &self.spans[..]
        {
            let units = separator.utf16_len();
            let mut text = self.clone();
            text.value = format!("{}{separator}", self.value).into();
            text.units += units;
            let range = label.range.start..text.units;
            text.spans = vec![Span { range, ..label.clone() }].into();
            return text.suffixed(suffix, "");
        }
        let wide = suffix.chars().next().is_some_and(super::part::wide);
        self.suffixed(suffix, if self.value.is_empty() || wide { "" } else { " " })
    }

    fn suffixed(&self, suffix: &str, joiner: &str) -> Self {
        let words = format!("{joiner}{suffix}");
        let units = words.utf16_len();
        let mut text = self.clone();
        let mut spans = text.spans.to_vec();
        spans.push(Span {
            range: text.units..text.units + units,
            marks: Marks { italic: true, ..Marks::default() },
            role: Inline::Text,
            attrs: Attributes::new(),
            replacement: Some(0..0),
        });
        spans.last_mut().into_iter().for_each(slant);
        text.value = format!("{}{words}", text.value).into();
        text.units += units;
        text.spans = spans.into();
        text
    }

    #[cfg(feature = "csl")]
    pub(crate) fn labelled(prefix: &str, text: &str, label: Marks, description: Marks) -> Self {
        let mut b = Builder::new(prefix.len() + text.len());
        b.push(prefix, 0, &label, Inline::Text, &Attributes::new(), None);
        b.push(text, prefix.utf16_len(), &description, Inline::Text, &Attributes::new(), None);
        b.finish()
    }

    // With math disabled, every literal character remains an editable
    // scalar. Preserve projection jumps across marks and other objects.
    pub(crate) fn literal_math(&self) -> Self {
        let mut b = Builder::new(self.value.len());
        let mut map = Vec::with_capacity(self.units());
        for (span, part) in self.runs() {
            let at = self.original(span.range.start).unwrap_or_default();
            if let Inline::Math(tex) = &span.role {
                let value = format!("${tex}$");
                let n = Offset::len_of(&value).utf16;
                let range = span.replacement.clone().filter(|r| r.len() != n);
                b.push(&value, at, &span.marks, Inline::Text, &span.attrs, range);
                map.extend(at..at + n);
            } else {
                b.push(part, at, &span.marks, span.role.clone(), &span.attrs, span.replacement.clone());
                map.extend(span.range.clone().map(|pos| self.original(pos).unwrap_or(at)));
            }
        }
        let mut text = b.finish();
        text.set_map(map.into_iter());
        text.carry_boundaries(self);
        text.expansions = self.expansions.clone();
        text.label = self.label;
        text.editing = self.editing;
        text.given.clone_from(&self.given);
        text
    }
    pub(crate) fn display_math(tex: &str, length: usize, enabled: bool) -> Self {
        let mut b = Builder::new(4);
        if enabled {
            b.push("\u{fffc}", 0, &Marks::default(), Inline::Math(tex.into()), &Attributes::new(), Some(0..length));
        } else {
            // The lines of a formula that is not read run on, as those of any text.
            let mut value = String::with_capacity(tex.len() + 4);
            for c in ["$$", tex, "$$"].concat().chars() {
                if !matches!(c, ' ' | '\t' | '\n' | '\r') {
                    value.push(c);
                } else if !value.ends_with(' ') {
                    value.push(' ');
                }
            }
            let replacement = (Offset::len_of(&value).utf16 != length).then_some(0..length);
            b.push(&value, 0, &Marks::default(), Inline::Text, &Attributes::new(), replacement);
        }
        b.finish()
    }

    pub(crate) fn note(&self, label: &str, gap: char, superscript: bool) -> Self {
        let mut text = self.expanded(&format!("{label}{gap}"), &Default::default());
        let n = label.utf16_len();
        let mut spans = text.spans.to_vec();
        if n > 0 {
            let mut first = spans[0].clone();
            first.range = 0..n;
            if superscript {
                first.role = Inline::Mark("sup".into());
            }
            spans[0].range = n..n + 1;
            spans[0].role = Inline::Mark("fixed-gap".into());
            spans.insert(0, first);
        }
        text.spans = spans.into();
        text.given = None;
        text
    }

    /// Whether a place is in the number at the start of a note.
    pub(crate) fn numbered(&self, at: usize) -> bool {
        let gap = |s: &Span| matches!(&s.role, Inline::Mark(name) if &**name == "fixed-gap");
        self.spans.get(1).is_some_and(|s| s.range.start > at && gap(s))
    }

    /// A web address that links to itself, in parentheses after a space
    /// where it follows the words of a link.
    pub(crate) fn address(printed: &str, href: &str, marks: &Marks, inline: bool, at: usize) -> Self {
        let mut b = Builder::new(printed.len() + 3);
        let none = Attributes::new();
        if inline {
            b.push(" (", at, marks, Inline::Text, &none, Some(at..at));
        }
        b.push(printed, at, marks, Inline::Link(href.into()), &none, Some(at..at));
        if inline {
            b.push(")", at, marks, Inline::Text, &none, Some(at..at));
        }
        b.finish()
    }

    pub(crate) fn called(key: std::sync::Arc<str>, label: &str) -> Self {
        let mut b = Builder::new(label.len());
        b.push(label, 0, &Marks::default(), Inline::Footnote(key), &Attributes::new(), None);
        b.finish()
    }

    /// A heading's number in the place of its title, whose source starts at
    /// `at`. No authored text belongs to it.
    pub(crate) fn counter(number: &str, at: usize) -> Self {
        let mut b = Builder::new(number.len());
        b.push(number, at, &Marks::default(), Inline::Text, &Attributes::new(), Some(at..at));
        b.finish()
    }

    /// One generated prompt, still addressable through its complete source run.
    pub(crate) fn substitute(&self, prefix: &str, text: &str) -> Self {
        let mut b = Builder::new(text.len() + prefix.len());
        b.push(prefix, 0, &Marks::default(), Inline::Text, &Attributes::new(), Some(0..0));
        let source = self.original_range(0..self.units()).unwrap_or_default();
        b.push(text, source.start, &Marks::default(), Inline::Text, &Attributes::new(), Some(source));
        b.finish()
    }

    /// Resolve generated labels while retaining the authored ranges.
    pub(crate) fn expanded(&self, prefix: &str, changes: &std::collections::BTreeMap<usize, String>) -> Self {
        self.decorated(prefix, changes, None, None, None)
    }

    pub(crate) fn decorated(
        &self,
        prefix: &str,
        changes: &std::collections::BTreeMap<usize, String>,
        statement: Option<&crate::math::numbering::CountedStatement>,
        end_mark: Option<(&crate::math::numbering::EndMark, usize)>,
        substitutions: Option<&std::collections::BTreeMap<usize, Text>>,
    ) -> Self {
        self.annotated(prefix, changes, statement, end_mark, substitutions, None)
    }

    /// `after` holds generated text for the end of a run, such as the
    /// printed address of a link. Its place is just past the run.
    pub(crate) fn annotated(
        &self,
        prefix: &str,
        changes: &std::collections::BTreeMap<usize, String>,
        statement: Option<&crate::math::numbering::CountedStatement>,
        end_mark: Option<(&crate::math::numbering::EndMark, usize)>,
        substitutions: Option<&std::collections::BTreeMap<usize, Text>>,
        after: Option<&std::collections::BTreeMap<usize, Text>>,
    ) -> Self {
        if prefix.is_empty()
            && changes.is_empty()
            && statement.is_none()
            && end_mark.is_none()
            && substitutions.is_none()
            && after.is_none()
        {
            return self.clone();
        }
        let mut b = Builder::new(self.value.len() + prefix.len());
        let mut projection = vec![];
        if !prefix.is_empty() {
            b.push(prefix, 0, &Marks::default(), Inline::Text, &Attributes::new(), Some(0..0));
            projection.resize(prefix.utf16_len(), 0);
        }
        if let Some(counted) = statement {
            let head = &counted.label;
            let mut push = |s: &str, m: &Marks| {
                b.push(s, 0, m, Inline::Text, &Attributes::new(), Some(0..0));
                projection.resize(projection.len() + s.utf16_len(), 0);
            };
            // Words of one face are one text: `(note).` is shaped as a word.
            let note = Marks { italic: counted.body_italic, ..Default::default() };
            if head.note.is_empty() {
                push(&head.head, &head.marks);
                push(&head.suffix, &head.marks);
            } else if note == head.marks {
                push(&format!("{} ({}){}", head.head, head.note, head.suffix), &note);
            } else {
                push(&head.head, &head.marks);
                push(&format!(" ({})", head.note), &note);
                push(&head.suffix, &head.marks);
            }
            if counted.detached.is_none() || end_mark.is_some() {
                push(" ", &Marks::default());
            }
        }
        let mut source = self.value.chars();
        let mut start = 0;
        let mut consume_full_stop = false;
        for (i, s) in self.spans.iter().enumerate() {
            let from = start;
            let mut used = 0;
            while used < s.range.len() {
                let Some(c) = source.next() else { break };
                start += c.len_utf8();
                used += c.len_utf16();
            }
            let drop = usize::from(
                consume_full_stop
                    && self.value[from..start].starts_with('.')
                    && !self.value[from..start].starts_with(".."),
            );
            consume_full_stop = false;
            let at = self.original(s.range.start + drop).unwrap_or_default();
            if let Some(repl) = substitutions.and_then(|m| m.get(&i)) {
                let range = s.replacement.clone().or_else(|| self.original_range(s.range.clone()));
                for (run, value) in repl.runs() {
                    b.push(value, at, &run.marks, run.role.clone(), &run.attrs, range.clone());
                }
                projection.resize(projection.len() + repl.units(), at);
                // A folded note keeps its own full stop beside the sentence's.
                let fold = crate::style::annotations::FOLD;
                let apart = repl.spans.last().is_some_and(|r| r.attrs.get(fold) != s.attrs.get(fold));
                consume_full_stop = repl.value.ends_with('.') && !apart;
            } else if let Some(value) = changes.get(&i) {
                let replacement = s.replacement.clone().or_else(|| self.original_range(s.range.clone()));
                if matches!(s.role, Inline::Math(_)) {
                    b.push("\u{fffc}", at, &s.marks, Inline::Math(value.as_str().into()), &s.attrs, replacement);
                    projection.push(at);
                } else {
                    let marks = if let Inline::Footnote(_) = s.role { &s.marks.upright() } else { &s.marks };
                    b.push(value, at, marks, s.role.clone(), &s.attrs, replacement);
                    projection.resize(projection.len() + value.utf16_len(), at);
                }
            } else {
                b.push(&self.value[from + drop..start], at, &s.marks, s.role.clone(), &s.attrs, s.replacement.clone());
                projection.extend((s.range.start + drop..s.range.end).map(|pos| self.original(pos).unwrap_or(at)));
            }
            if let Some(added) = after.and_then(|m| m.get(&i)) {
                let end = self.original(s.range.end - 1).map_or(at, |last| last + 1);
                for (run, value) in added.runs() {
                    b.push(value, end, &run.marks, run.role.clone(), &run.attrs, Some(end..end));
                }
                projection.resize(projection.len() + added.units(), end);
            }
        }
        if let Some((mark, end)) = end_mark {
            use crate::math::numbering::EndMark;
            if !b.is_empty() {
                b.push(" ", end, &Marks::default(), Inline::Text, &Attributes::new(), Some(end..end));
            }
            let (value, role, italic) = match mark {
                EndMark::Math(tex) => ("\u{fffc}", Inline::Math((*tex).into()), false),
                EndMark::Text { value, italic } => (value.as_ref(), Inline::Mark("proof-end".into()), *italic),
            };
            b.push(value, end, &Marks { italic, ..Default::default() }, role, &Attributes::new(), Some(end..end));
            // Include the exclusive terminal boundary. Even the final
            // generated character must never extend the manuscript.
            projection.resize(b.position() + 1, end);
        }
        let mut text = b.finish();
        text.set_map(projection.into_iter());
        text.carry_boundaries(self);
        text.expansions = self.expansions.clone();
        text.editing = self.editing;
        text.given.clone_from(&self.given);
        text
    }
}

impl Text {
    // Drop a consumed display prefix without changing the manuscript
    // offsets of the suffix. Return its span origin for link lookup.
    pub(crate) fn remainder(&self, start: usize) -> crate::Result<(Self, usize)> {
        let byte = crate::source::byte_of(&self.value, start).ok_or(crate::Error::InvalidPosition)?;
        let first = self.original(start).ok_or(crate::Error::InvalidPosition)?;
        let skip = self.spans.partition_point(|s| s.range.end <= start);
        let spans = self.spans[skip..]
            .iter()
            .cloned()
            .map(|mut span| {
                span.range = span.range.start.saturating_sub(start)..span.range.end - start;
                span
            })
            .collect();
        let jumps = self
            .jumps
            .iter()
            .filter(|j| j.display as usize > start)
            .map(|&j| Jump { display: j.display - start as u32, ..j })
            .collect();
        Ok((
            Self {
                value: self.value[byte..].into(),
                units: self.units - start,
                first,
                jumps,
                expansions: self.expansions.clone(),
                label: self.label.saturating_sub(start),
                editing: self.editing,
                given: self.given_from(start).map(Into::into),
                spans,
            },
            skip,
        ))
    }
}

/// One written line of a longer text, with the position it was cut from.
pub(crate) struct Fragment {
    pub text: Text,
    /// UTF-16 offset in the whole text.
    pub start: usize,
    /// Number of spans that end before it.
    pub spans: usize,
}

impl Text {
    /// Cut the text at every occurrence of a separator, which belongs to
    /// neither side. A single walk serves a poem of any length.
    pub(crate) fn fragments(&self, separator: char) -> Vec<Fragment> {
        let mut out = Vec::new();
        let (mut start, mut span, mut jump) = (0, 0, 0);
        for value in self.value.split(separator) {
            let units = value.utf16_len();
            let end = start + units;
            span += self.spans[span..].partition_point(|s| s.range.end <= start);
            jump += self.jumps[jump..].partition_point(|j| j.display as usize <= start);
            let spans = self.spans[span..]
                .iter()
                .take_while(|s| s.range.start < end)
                .cloned()
                .map(|mut s| {
                    s.range = s.range.start.saturating_sub(start)..s.range.end.min(end) - start;
                    s
                })
                .collect();
            let jumps = self.jumps[jump..]
                .iter()
                .take_while(|j| j.display as usize <= end)
                .map(|&j| Jump { display: j.display - start as u32, ..j })
                .collect();
            let text = Self {
                value: value.into(),
                units,
                first: self.original(start).unwrap_or(self.first),
                jumps,
                expansions: self.expansions.clone(),
                label: self.label.saturating_sub(start).min(units),
                given: None,
                editing: self.editing,
                spans,
            };
            out.push(Fragment { text, start, spans: span });
            start = end + separator.len_utf16();
        }
        out
    }

    /// The words with the brackets of the titles inside them.
    pub(crate) fn with(&self, brackets: &[(usize, std::sync::Arc<str>)]) -> std::sync::Arc<str> {
        if brackets.is_empty() {
            return self.value.clone();
        }
        let mut out = String::with_capacity(self.value.len() + 8);
        let mut from = 0;
        for (at, bracket) in brackets {
            let to = crate::source::byte_of(&self.value, *at).unwrap_or(self.value.len());
            out.push_str(&self.value[from..to]);
            out.push_str(bracket);
            from = to;
        }
        out.push_str(&self.value[from..]);
        out.into()
    }

    // Contents retain emphasis but discard field objects, references
    // and formulas. Their source belongs to the original heading. The
    // brackets of the titles inside become part of the words.
    pub(crate) fn contents_title(&self, brackets: &[(usize, std::sync::Arc<str>)]) -> Self {
        // A break between two ideographs is an ideographic space.
        if self.value.contains('\u{2028}') {
            let mut flat = self.clone();
            flat.value = super::part::continuous(&self.value);
            return flat.contents_title(brackets);
        }
        let mut b = Builder::new(self.value.len());
        let mut gap = false;
        let mut brackets = brackets.iter().peekable();
        for (span, raw) in self.runs() {
            while let Some((_, bracket)) = brackets.next_if(|b| b.0 <= span.range.start) {
                if std::mem::take(&mut gap) && !b.is_empty() {
                    b.plain(" ", b.units);
                }
                b.plain(bracket, b.units);
            }
            if matches!(span.role, Inline::Object(..) | Inline::Reference(_) | Inline::Math(_)) {
                continue;
            }
            let marks = Marks { bold: span.marks.bold, italic: span.marks.italic, ..Marks::default() };
            for part in raw.split_inclusive([' ', '\n', '\r', '\t', '\u{2029}']) {
                let piece = part.trim_end_matches([' ', '\n', '\r', '\t', '\u{2029}']);
                if !piece.is_empty() {
                    if gap && !b.is_empty() {
                        b.plain(" ", b.units);
                    }
                    b.push(piece, b.units, &marks, Inline::Text, &Attributes::new(), None);
                    gap = false;
                }
                gap |= piece.len() != part.len();
            }
        }
        for (_, bracket) in brackets {
            b.plain(bracket, b.units);
        }
        let title = b.finish();
        if title.value.is_empty() { Self::plain(self.value.trim(), 0) } else { title }
    }

    /// Its first `end` units.
    pub(crate) fn head(&self, end: usize) -> Self {
        let mut b = Builder::new(self.value.len());
        for (span, part) in self.runs().filter(|(s, _)| s.range.start < end) {
            let part = crate::source::byte_of(part, end - span.range.start).map_or(part, |n| &part[..n]);
            b.push(part, b.units, &span.marks, span.role.clone(), &span.attrs, None);
        }
        b.finish()
    }

    /// Some of its units, with their runs.
    pub(crate) fn part(&self, range: Range<usize>) -> Self {
        let mut b = Builder::new(self.value.len());
        for (span, part) in self.runs().filter(|(s, _)| s.range.start < range.end && s.range.end > range.start) {
            let byte =
                |n: usize| crate::source::byte_of(part, n.saturating_sub(span.range.start)).unwrap_or(part.len());
            let part = &part[byte(range.start)..byte(range.end)];
            b.part();
            b.push(part, b.units, &span.marks, span.role.clone(), &span.attrs, None);
        }
        b.finish()
    }

    pub(crate) fn contents_text(&self, label: Option<&str>, subtitle: Option<&str>) -> Self {
        let mut b = Builder::new(self.value.len() + 8);
        for (span, part) in self.runs() {
            b.push(part, b.units, &span.marks, Inline::Text, &Attributes::new(), None);
        }
        if let Some(number) = label.filter(|s| !s.is_empty()) {
            b.plain(" ", b.units);
            b.plain(number, b.units);
        }
        if let Some(sub) = subtitle {
            b.plain("\n", b.units);
            b.plain(sub, b.units);
        }
        b.finish()
    }
}

// Make a temporary run list for the text beside an initial. Its display
// positions are shorter, but every source position still addresses the
// unmodified manuscript. A lead-in can split a hyperlink. Return the
// original span number for each entry of the temporary run list.
impl Text {
    pub(crate) fn beside_initial(
        &self,
        removed: Range<usize>,
        lead: Option<(usize, bool, bool)>,
    ) -> crate::Result<(Self, Vec<usize>)> {
        let start = crate::source::byte_of(&self.value, removed.start).ok_or(crate::Error::InvalidPosition)?;
        let end = crate::source::byte_of(&self.value, removed.end).ok_or(crate::Error::InvalidPosition)?;
        let mut value = String::with_capacity(self.value.len() - (end - start));
        value.push_str(&self.value[..start]);
        value.push_str(&self.value[end..]);
        let (words, small, upper) = lead.unwrap_or_default();
        let boundary = if words == 0 {
            0
        } else {
            let mut in_word = false;
            let mut total = 0;
            value
                .char_indices()
                .find_map(|(i, c)| {
                    if c.is_whitespace() {
                        if in_word && total == words {
                            return Some(i);
                        }
                        in_word = false;
                    } else if !in_word {
                        in_word = true;
                        total += 1
                    }
                    None
                })
                .unwrap_or(value.len())
        };
        let limit = value[..boundary].utf16_len();
        if upper && boundary != 0 {
            let head = crate::paragraph::capitalized(&value[..boundary])?;
            value.replace_range(..boundary, &head);
        }
        let units = self.units - removed.len();
        let at = |n: usize| n - n.saturating_sub(removed.start).min(removed.len());
        let mut spans = Vec::with_capacity(self.spans.len());
        let mut indices = Vec::with_capacity(self.spans.len());
        for (i, s) in self.spans.iter().enumerate() {
            let a = at(s.range.start);
            let b = at(s.range.end);
            if a >= b {
                continue;
            }
            let mut tail = s.clone();
            tail.range = a..b;
            if small && a < limit && matches!(s.role, Inline::Text | Inline::Code | Inline::Link(_) | Inline::Mark(_)) {
                let mut head = tail.clone();
                head.range.end = b.min(limit);
                head.marks.small_caps = true;
                spans.push(head);
                indices.push(i);
                tail.range.start = b.min(limit);
            }
            if !tail.range.is_empty() {
                spans.push(tail);
                indices.push(i);
            }
        }
        let mut jumps = Vec::with_capacity(self.jumps.len() + 1);
        let mut first = self.first;
        let next = self.original(removed.end).ok_or(crate::Error::InvalidPosition)?;
        if removed.start == 0 {
            first = next;
        } else {
            jumps.extend(self.jumps.iter().copied().take_while(|j| (j.display as usize) < removed.start));
            jumps.push(Jump { display: removed.start as u32, original: next as u32, escaped: false, reading: false });
        }
        jumps.extend(
            self.jumps
                .iter()
                .filter(|j| j.display as usize > removed.end)
                .map(|&j| Jump { display: j.display - removed.len() as u32, ..j }),
        );
        Ok((
            Self {
                value: value.into(),
                spans: spans.into(),
                units,
                first,
                jumps: jumps.into(),
                expansions: self.expansions.clone(),
                label: 0,
                // 1.x counts the places from the letter after the initial.
                editing: self.editing,
                given: self.given.clone(),
            },
            indices,
        ))
    }
}

/// The italics of these words are those of a style, not emphasis.
fn slant(span: &mut Span) {
    span.attrs.insert(crate::style::annotations::SLANTED.into(), String::new());
}
