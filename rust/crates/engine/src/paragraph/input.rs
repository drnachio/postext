use crate::{
    Error, Languages, ParagraphStyle, Result,
    markup::{Inline, Text},
};
use postext_measure::{
    SpanIn,
    rich::{
        Opportunity,
        tokenize::{NATIVE_FONT_SLOTS, SlotGroup},
    },
};
use std::borrow::Cow;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub(super) struct Input {
    pub units: Vec<u16>,
    pub map: Vec<u32>,
    pub spans: Vec<SpanIn>,
    pub breaks: Vec<Opportunity>,
    pub addresses: Vec<Range<usize>>,
    pub slash_breaks: bool,
    authored: Vec<u32>,
    free: Vec<u32>,
    pub character_spaces: Vec<u32>,
    /// A horizontal plain paragraph with isolated U+3000 opportunities.
    pub hang_spaces: bool,
    pub boundaries: Vec<u32>,
    pub clusters: Vec<u32>,
    pub link_edges: Vec<u32>,
    pub hidden: Vec<usize>,
    /// Authored vertical settings in prepared UTF-16 coordinates.
    pub oriented: Vec<(Range<usize>, u8)>,
    pub stacked: Vec<u32>,
    pub fixed: Vec<u32>,
    pub label: Option<(u32, bool)>,
    /// Spacing of the named character styles, one per group of slots.
    pub groups: Vec<SlotGroup>,
    pub chips: Vec<(u32, std::sync::Arc<super::Chip>)>,
    pub equations: Vec<(u32, std::sync::Arc<super::Equation>)>,
    pub advances: Vec<(u32, f64)>,
    pub code: Vec<super::code::Example>,
    pub inline: Vec<postext_measure::rich::InlineWord>,
    scripts: Vec<(Range<usize>, f64)>,
    /// Note calls that stand to one side of the line, in pixels.
    moved: Vec<(Range<usize>, f64)>,
    /// Figures and labels that take no space from CJK neighbours.
    pub apart: Vec<postext_measure::cjk::units::Apart>,
}

fn linguistic<'a>(lang: &mut Languages, word: &'a str, style: &ParagraphStyle) -> Result<Cow<'a, str>> {
    if !style.hyphenate || word.len() < style.rules.minimum.unwrap_or(4) || (!style.compounds && word.contains('-')) {
        return Ok(Cow::Borrowed(word));
    }
    Ok(Cow::Owned(lang.hyphenate(word, &style.dictionary, &style.rules)?))
}

/// The label of a reference is never divided by the dictionary.
fn reference_at(text: &Text, word: Range<usize>) -> bool {
    text.spans[text.spans.partition_point(|s| s.range.end <= word.start)..]
        .iter()
        .take_while(|s| s.range.start < word.end)
        .any(|s| matches!(s.role, Inline::Reference(_)))
}

fn code_at(text: &Text, at: usize) -> bool {
    text.spans
        .get(text.spans.partition_point(|s| s.range.end <= at))
        .is_some_and(|s| s.range.contains(&at) && matches!(s.role, Inline::Code))
}

impl Input {
    pub(super) fn break_classes(&self) -> postext_measure::rich::BreakClasses<'_> {
        postext_measure::rich::BreakClasses { authored: &self.authored, free: &self.free, cluster_ends: &self.clusters }
    }

    // A cut made only to fit an overwide word has no ordinary
    // opportunity. Like a free joint, it divides the word without
    // adding a mark or repeating a hard hyphen on the next line.
    pub(super) fn joint(&self, at: usize) -> Option<bool> {
        if self.free.binary_search(&(at as u32)).is_ok()
            || (self.inside_address(at) && self.breaks.binary_search_by_key(&(at as u32), |b| b.at).is_ok())
            || (self.slash_breaks && at > 0 && self.units[at - 1] == u16::from(b'/') && !self.inside_address(at - 1))
        {
            return Some(false);
        }
        super::dash::division(self, at)
    }

    pub(super) fn classify(&mut self) {
        self.authored.clear();
        self.free.clear();
        for bp in &self.breaks {
            let at = bp.at as usize;
            if self.authored_break(at) {
                if bp.bare {
                    self.free.push(bp.at);
                } else {
                    self.authored.push(bp.at);
                }
            } else if bp.bare && at > 0 && self.units[at - 1] == u16::from(b'/') && !self.inside_address(at - 1) {
                self.free.push(bp.at);
            }
        }
    }

    /// An authored soft hyphen or zero-width space consumes source
    /// text. A dictionary insertion has no such gap in the projection.
    pub(super) fn authored_break(&self, at: usize) -> bool {
        at > 0 && at < self.map.len() && self.map[at] > self.map[at - 1] + 1
    }

    pub fn prepare(
        &mut self,
        lang: &mut Languages,
        text: &Text,
        raw: &str,
        offset: usize,
        style: &ParagraphStyle,
        literal_word: bool,
    ) -> Result<()> {
        self.units.clear();
        self.map.clear();
        self.spans.clear();
        self.breaks.clear();
        self.addresses.clear();
        self.character_spaces.clear();
        let slash = raw.contains('/');
        let plain_slashes = slash && super::plain_words(text, style);
        self.slash_breaks = slash && style.slashes && (style.hyphenate || !plain_slashes);
        self.boundaries.clear();
        self.clusters.clear();
        self.link_edges.clear();
        // Marks, previews and ordinary text reuse this storage. No inline
        // advance or object from the previous call belongs to the new text.
        self.hang_spaces = false;
        self.chips.clear();
        self.advances.clear();
        self.code.clear();
        self.inline.clear();
        self.equations.clear();
        self.hidden.clear();
        self.oriented.clear();
        self.stacked.clear();
        self.fixed.clear();
        self.label = None;
        self.scripts.clear();
        self.apart.clear();
        self.moved.clear();
        self.groups.clear();
        let named = style.character_groups(text);
        let em = |v: Option<crate::TextLength>| v.map_or(0., |v| v.pixels(style.text.size));
        self.groups.extend(named.iter().map(|s| SlotGroup {
            letter_spacing: em(s.tracking),
            word_spacing: em(s.word_spacing),
            reads_script: 0,
        }));
        let mut original = offset;
        if raw.len() > 16 << 20 || text.units() > u32::MAX as usize {
            return Err(Error::Limit("paragraph length"));
        }
        self.units.reserve(raw.len());
        self.map.reserve(raw.len() + 1);

        // A local projection for soft hyphens, slash joints and inline
        // substitutions. No spelling in the editable source is changed.
        let mut before_previous = None;
        let mut previous = None;
        let mut remaining = raw;
        while !remaining.is_empty() {
            let space = remaining.chars().next().unwrap().is_whitespace();
            let n = remaining.find(|c: char| c.is_whitespace() != space).unwrap_or(remaining.len());
            let token = &remaining[..n];
            remaining = &remaining[n..];
            let url = !space && super::address::address(token);
            let beginning = self.units.len();
            let whole = space || url || reference_at(text, original..original + token.len());
            let formatted = if whole { Cow::Borrowed(token) } else { linguistic(lang, token, style)? };
            let mut authored = token.chars().peekable();
            let mut chars = formatted.chars().peekable();
            let compound = token.contains('-');
            while let Some(c) = chars.next() {
                let present = authored.peek() == Some(&c);
                if present {
                    authored.next();
                }
                let next = chars.peek().copied();
                // A code word and its enclosing paragraph must use the same
                // UTF-16 offsets. Preserve authored controls for shaping even
                // when the entire word has zero advance. Discretionaries
                // inserted by the language dictionary are still projected.
                if matches!(c, '\u{ad}' | '\u{200b}')
                    && !(present && (literal_word || (style.inline_code.is_some() && code_at(text, original))))
                {
                    if present {
                        self.hidden.push(original);
                    }
                    if !(url && c == '\u{ad}')
                        && (present || c != '\u{200b}' || (plain_slashes && self.slash_breaks))
                        && previous.is_some_and(|p: char| !p.is_whitespace())
                        && next.is_some_and(|p| !p.is_whitespace())
                    {
                        self.add_break(c == '\u{200b}');
                    }
                } else {
                    if !present {
                        return Err(Error::Layout("hyphenation changed the token".into()));
                    }
                    if url && next.is_some() && super::address::joint(&self.units[beginning..], c) {
                        self.add_break(true);
                    }
                    if super::direction::control(c) {
                        self.hidden.push(original);
                    }
                    for (i, &unit) in c.encode_utf16(&mut [0; 2]).iter().enumerate() {
                        self.units.push(unit);
                        self.map.push((original + i) as u32);
                    }
                    if !url
                        && next.is_some()
                        && (style.hard_hyphen
                            && compound
                            && c == '-'
                            && previous.is_some_and(char::is_alphabetic)
                            && next.is_some_and(char::is_alphabetic)
                            || style.dashes
                                && matches!(c, '—' | '–')
                                && super::dash::allowed(c, before_previous, previous, next)
                            || c == '/'
                                && if plain_slashes {
                                    next.is_some_and(super::slash::plain_after)
                                } else {
                                    self.slash_breaks && super::slash::ordinary(&self.units[beginning..], chars.clone())
                                })
                    {
                        self.add_break(true)
                    }
                    before_previous = previous;
                    previous = Some(c);
                }
                if present {
                    original += c.len_utf16()
                }
            }
            if url {
                self.addresses.push(beginning..self.units.len());
            }
        }
        self.map.push(original as u32);

        if raw.chars().any(|c|matches!(c,'\u{e01}'..='\u{ecf}'|'\u{1000}'..='\u{109f}'|'\u{1780}'..='\u{17dd}'|'\u{a9e0}'..='\u{aa7f}')) {
            for word in lang.word_breaks(raw)? {
                let at=self.map.partition_point(|&v|(v as usize)<offset+word.utf16);
                self.breaks.push(Opportunity{at:at as u32,bare:true});
            }
            self.breaks.sort_unstable_by_key(|p|(p.at,!p.bare));
            self.breaks.dedup_by_key(|p|p.at);
        }
        if !raw.is_ascii() {
            let mut at = offset;
            for g in raw.graphemes(true) {
                at += g.encode_utf16().count();
                // A hidden discretionary has a source position but no
                // glyph. Do not charge a second tracking advance at the
                // same displayed cluster boundary.
                let end = self.map.partition_point(|&v| (v as usize) < at) as u32;
                if end > 0 && self.clusters.last() != Some(&end) {
                    self.clusters.push(end);
                }
            }
            self.breaks.retain(|p| self.clusters.binary_search(&p.at).is_ok());
        }
        self.breaks.retain(|p| p.at > 0 && (p.at as usize) < self.units.len());
        let mut next = 0;
        let mut previous_span = None;
        let mut linked = false;
        let mut small_caps = style.small_caps;
        let mut capitals = vec![];
        for span in text.spans.iter().skip(text.spans.partition_point(|s| s.range.end <= offset)) {
            if span.range.start >= original {
                break;
            }
            let start = self.map.partition_point(|&v| (v as usize) < span.range.start).min(self.units.len());
            let end = self.map.partition_point(|&v| (v as usize) < span.range.end).min(self.units.len());
            if start > next {
                self.span(next..start, false, false)
            }
            if start < end {
                let character = style.character(span);
                small_caps |= span.marks.small_caps || character.is_some_and(|c| c.small_caps);
                if character.is_some_and(|c| c.uppercase) {
                    capitals.push(start..end);
                }
                let reference = match span.role {
                    Inline::Reference(_) => style.references,
                    _ => (false, false),
                };
                let bold = span.marks.bold || reference.0;
                let italic = span.marks.italic || reference.1 || character.is_some_and(|c| c.italic);
                let link = matches!(span.role, Inline::Link(_));
                if start == next
                    && (!linked || !link)
                    && previous_span.is_some_and(|prev| super::links::joined(prev, span, style.inline_code.is_none()))
                    && let Some(s) = self.spans.last_mut()
                {
                    s.len += (end - start) as u32;
                    linked |= link;
                    // Kerning belongs to the whole word. Retain the link
                    // boundary when it coincides with a measured segment.
                    if self.breaks.binary_search_by_key(&(start as u32), |b| b.at).is_ok() {
                        self.link_edges.push(start as u32);
                    }
                } else {
                    self.span(start..end, bold, italic);
                    if let Some(i) = character.and_then(|c| named.iter().position(|n| std::ptr::eq(*n, c))) {
                        self.spans.last_mut().unwrap().font_slot += (NATIVE_FONT_SLOTS * (i + 1)) as u8;
                    }
                    linked = link;
                }
                previous_span = Some(span);
                if style.writing.vertical() {
                    use postext_measure::cjk::units::{ORIENT_SIDEWAYS, ORIENT_TCY, ORIENT_UPRIGHT};
                    let orient = match &span.role {
                        Inline::Mark(name) => match &**name {
                            "tcy" => Some(ORIENT_TCY),
                            "upright" => Some(ORIENT_UPRIGHT),
                            "sideways" => Some(ORIENT_SIDEWAYS),
                            _ => None,
                        },
                        // The formatted call is a distinct number even
                        // beside a sideways word ending in a digit.
                        Inline::Footnote(_) => {
                            let units = &self.units[start..end];
                            let limit = super::cjk::upright_digits(style);
                            postext_measure::cjk::classes::upright_digit_candidates(units, limit)
                                .next()
                                .filter(|&(at, len)| at == 0 && usize::from(len) == units.len())
                                .map(|_| ORIENT_TCY)
                        }
                        _ => None,
                    };
                    if let Some(value) = orient {
                        self.oriented.push((start..end, value));
                    }
                }
                let shift = match &span.role {
                    Inline::Footnote(_) if !style.note_inline => -0.333,
                    Inline::Mark(name) if &**name == "smallcaps" => {
                        small_caps = true;
                        0.
                    }
                    Inline::Mark(name) if &**name == "sup" => -0.333,
                    Inline::Mark(name) if &**name == "sub" => 0.15,
                    Inline::Mark(name) if &**name == "label-lead" => {
                        self.fixed.push(start as u32);
                        0.
                    }
                    Inline::Mark(name) if &**name == "label-gap" => {
                        let right = matches!(text.spans.first().map(|s|&s.role),Some(Inline::Mark(name)) if name.as_ref()=="label-lead");
                        self.label = Some((start as u32, right));
                        self.fixed.push(start as u32);
                        0.
                    }
                    Inline::Mark(name) if &**name == "fixed-gap" => {
                        self.fixed.push(start as u32);
                        0.0
                    }
                    _ => 0.0,
                };
                let whole = matches!(span.role, Inline::Reference(_) | Inline::Footnote(_));
                if shift != 0. || whole {
                    let (start, end) = (start as u32, end as u32);
                    self.apart.push(postext_measure::cjk::units::Apart { start, end, whole });
                }
                if let Some(marker) = style.note_marker.as_ref().filter(|m| m.shift != 0.)
                    && matches!(span.role, Inline::Footnote(_))
                {
                    self.moved.push((start..end, marker.shift));
                }
                if shift != 0.0 {
                    self.spans.last_mut().unwrap().font_slot += 4;
                    let mut amount = shift;
                    if let Some((prev, last)) = self.scripts.last_mut()
                        && prev.end == start
                        && *last * shift < 0.
                        && self.stacked.last().copied() != Some(prev.start as u32)
                    {
                        self.stacked.push(start as u32);
                        if amount > 0. { amount = 0.25 } else { *last = 0.25 }
                    }
                    self.scripts.push((start..end, amount));
                }
            }
            next = end;
        }
        if next < self.units.len() {
            self.span(next..self.units.len(), false, false)
        }
        if !self.oriented.is_empty() {
            let spans = &self.oriented;
            self.breaks.retain(|b| {
                let at = b.at as usize;
                spans
                    .get(spans.partition_point(|(range, _)| range.end <= at))
                    .is_none_or(|(range, _)| at <= range.start)
            });
        }
        if style.uppercase {
            self.uppercase(0..self.units.len());
        }
        for range in capitals {
            self.uppercase(range);
        }
        if small_caps {
            self.small_caps(text, style);
        }
        use postext_measure::rich::tokenize::{is_breaking_space_u16, is_character_space_run};
        if self.fixed.is_empty()
            && self.units.iter().any(|&u| u >= 0x1680 && is_breaking_space_u16(u))
            && super::plain_words(text, style)
        {
            let mut start = 0;
            while start < self.units.len() {
                if !is_breaking_space_u16(self.units[start]) {
                    start += 1;
                    continue;
                }
                let mut end = start + 1;
                while end < self.units.len() && is_breaking_space_u16(self.units[end]) {
                    end += 1;
                }
                if is_character_space_run(&self.units[start..end]) {
                    self.character_spaces.extend(start as u32..end as u32);
                }
                start = end;
            }
        }
        Ok(())
    }

    pub(super) fn character_space(&self, at: usize) -> bool {
        self.character_spaces.binary_search(&(at as u32)).is_ok()
    }

    pub fn orientation(&self, at: usize) -> Option<&(Range<usize>, u8)> {
        self.oriented
            .get(self.oriented.partition_point(|(range, _)| range.end <= at))
            .filter(|(range, _)| range.contains(&at))
    }

    pub fn shift(&self, at: usize) -> f64 {
        self.scripts
            .get(self.scripts.partition_point(|(range, _)| range.end <= at))
            .filter(|(range, _)| range.contains(&at))
            .map_or(0., |p| p.1)
    }

    /// Distance of a note call from the line of its text.
    pub fn offset(&self, at: usize) -> f64 {
        let i = self.moved.partition_point(|(range, _)| range.end <= at);
        self.moved.get(i).filter(|(range, _)| range.contains(&at)).map_or(0., |p| p.1)
    }

    fn add_break(&mut self, bare: bool) {
        let at = self.units.len() as u32;
        if let Some(last) = self.breaks.last_mut()
            && last.at == at
        {
            last.bare |= bare;
            return;
        }
        self.breaks.push(Opportunity { at, bare });
    }
    fn span(&mut self, range: Range<usize>, bold: bool, italic: bool) {
        self.spans.push(SpanIn {
            start: range.start as u32,
            len: range.len() as u32,
            bold,
            italic,
            font_slot: u8::from(bold) + 2 * u8::from(italic),
        })
    }
    pub fn plain(&self, range: Range<usize>) -> Range<usize> {
        let start = self.map[range.start] as usize;
        let end = if range.is_empty() { start } else { self.map[range.end - 1] as usize + 1 };
        start..end
    }
}
