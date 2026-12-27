//! Words in another language than their paragraph's, on a line with both
//! directions. Each stretch of them is a Span with its /Lang, so that a
//! screen reader changes voice for a quotation. A run that names its
//! language takes it. Another one takes the language that its letters
//! suggest, if the book is in another script. Digits, stops and spaces go
//! with the words on both sides of them when those agree.
use super::super::{Output, metadata::is_language, tags::spoken};
use super::Page;
use crate::{GlyphRun, PlacedLine, language::tag, markup::Text};
use std::ops::Range;

/// The languages of the line that is being painted.
#[derive(Default)]
pub(super) struct Tongues {
    /// Runs in logical order, by their place in the text of the line.
    stretches: Vec<(Range<usize>, String)>,
    /// The stretch painted last, the element around it and its own one.
    open: Option<(usize, usize, usize)>,
}

/// The language that a letter suggests, and its script.
fn suggested(c: char) -> Option<(&'static str, &'static str)> {
    match c {
        '\u{600}'..='\u{6ff}'
        | '\u{750}'..='\u{77f}'
        | '\u{870}'..='\u{8ff}'
        | '\u{fb50}'..='\u{fdff}'
        | '\u{fe70}'..='\u{fefe}' => Some(("ar", "arab")),
        '\u{590}'..='\u{5ff}' | '\u{fb1d}'..='\u{fb4f}' => Some(("he", "hebr")),
        _ => None,
    }
}

/// None for a run without a letter, and "" for one in the language around it.
fn own<'t>(
    run: &GlyphRun,
    words: &str,
    text: Option<&'t Text>,
    passage: Option<&'t str>,
    around: &str,
) -> Option<&'t str> {
    if run.space || run.is_leader() {
        return None;
    }
    if run.chip.is_some() || run.equation.is_some() {
        return Some("");
    }
    let tagged = tag::normalized(around);
    let parts = tag::parts(&tagged);
    let span = run.span.and_then(|k| text?.spans.get(k as usize));
    let named = span.and_then(|s| s.attrs.get("lang")).map(|l| l.trim()).filter(|l| is_language(l));
    if let Some(named) = named.or(passage) {
        let primary = named.split(['-', '_']).next().unwrap_or_default();
        return Some(if primary.eq_ignore_ascii_case(parts.language) { "" } else { named });
    }
    for c in words.chars() {
        match postext_bidi::class_code(c as u32) {
            postext_bidi::L => return Some(""),
            postext_bidi::R | postext_bidi::AL => {
                let script = if parts.script == "aran" { "arab" } else { parts.script };
                return Some(suggested(c).filter(|s| s.1 != script).map_or("", |s| s.0));
            }
            _ => (),
        }
    }
    None
}

impl Tongues {
    pub fn clear(&mut self) {
        self.stretches.clear();
        self.open = None;
    }
    fn read(&mut self, line: &PlacedLine, text: Option<&Text>, passage: Option<&str>, around: &str) {
        self.clear();
        let runs = &line.line.runs;
        if runs.iter().all(|r| r.level == 0) {
            return;
        }
        let mut order: Vec<&GlyphRun> = runs.iter().collect();
        order.sort_by_key(|r| (r.text.start, r.text.end));
        let own: Vec<_> =
            order.iter().map(|r| own(r, &line.line.text[r.text.clone()], text, passage, around)).collect();
        let mut joined = false;
        let mut before = None;
        for (i, run) in order.iter().enumerate() {
            let after = || own[i..].iter().find_map(|l| *l);
            let lang = own[i].or_else(|| before.filter(|_| before == after()));
            before = own[i].or(before);
            let Some(lang) = lang.filter(|l| !l.is_empty()) else {
                joined = false;
                continue;
            };
            match self.stretches.last_mut().filter(|s| joined && s.1 == lang) {
                Some(last) => last.0.end = run.text.end,
                None => self.stretches.push((run.text.clone(), lang.to_owned())),
            }
            joined = true;
        }
    }
}

impl<'a> Output<'a> {
    pub(super) fn tongues(&self, p: &mut Page<'a>, line: &'a PlacedLine) {
        let (Some(i), Some(_)) = (p.state.item, p.state.tag) else { return p.tongues.clear() };
        let read = self.book.items[i].read;
        // The element of a passage names its language. Only what differs from
        // that one needs a Span.
        let spoken = spoken(&self.book, i);
        let passage = spoken.or_else(|| {
            let own = line.role.is_text() && !matches!(read.first.role, crate::vdt::Role::Note(_));
            let named = read.block.language.as_deref().filter(|l| own && is_language(l));
            named.filter(|l| !tag::same(l, &self.book.view.styles().body.text.language))
        });
        let around = spoken.unwrap_or(&self.book.meta.language);
        p.tongues.read(line, self.words_of(i, p.state.words(line.role)), passage, around);
    }
    /// The element that holds a run: a Span if it is in another language.
    pub(super) fn tongue(&mut self, p: &mut Page<'a>, node: Option<usize>, run: &GlyphRun) -> Option<usize> {
        let parent = node?;
        let at = run.text.start;
        let Some(k) = p.tongues.stretches.iter().position(|s| s.0.contains(&at)) else { return node };
        if let Some((.., span)) = p.tongues.open.filter(|o| (o.0, o.1) == (k, parent)) {
            return Some(span);
        }
        let span = self.tags.tongue(parent, &p.tongues.stretches[k].1);
        p.tongues.open = Some((k, parent, span));
        Some(span)
    }
}
