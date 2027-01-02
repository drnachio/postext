use super::annotations::Passages;
use crate::utf16::Utf16 as _;
use crate::{
    Error, Languages, ParagraphStyle, Result,
    markup::{Inline, Span, Text},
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
    /// The standalone API can explicitly request either tokenization.
    /// A book decides from the actual inline material instead.
    pub standalone: Option<super::standalone::Kind>,
    pub requested: Option<std::sync::Arc<[Option<super::faces::Variant>; 4]>>,
    pub units: Vec<u16>,
    pub map: Vec<u32>,
    pub spans: Vec<SpanIn>,
    pub breaks: Vec<Opportunity>,
    pub addresses: Vec<Range<usize>>,
    pub slash_breaks: bool,
    /// Set line by line, a compound breaks at its hyphen. The optimal
    /// lines keep it whole, and only measure its parts.
    pub whole_compounds: bool,
    /// Word joints counted by the solver that must never end a line.
    /// Includes short compounds and protected punctuation in public traces.
    pub halves: Vec<u32>,
    authored: Vec<u32>,
    free: Vec<u32>,
    pub character_spaces: Vec<u32>,
    /// Spaces of a label that belong to its words.
    pub(super) kept: Vec<usize>,
    /// A horizontal plain paragraph with isolated U+3000 opportunities.
    pub hang_spaces: bool,
    pub boundaries: Vec<u32>,
    /// Breaks after a dash that closes a run of text.
    joins: Vec<u32>,
    pub clusters: Vec<u32>,
    pub link_edges: Vec<u32>,
    pub hidden: Vec<usize>,
    /// Authored vertical settings in prepared UTF-16 coordinates.
    pub oriented: Vec<(Range<usize>, u8)>,
    pub stacked: Vec<u32>,
    pub fixed: Vec<u32>,
    /// Calls of notes, in a text whose stacks are avoided. They are no part
    /// of the words a line ends on.
    pub calls: Vec<Range<usize>>,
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
    /// Cost of ending a line at the spaces that resist it.
    pub costs: Vec<(u32, f64)>,
    /// Labels of references and calls of notes, when letters can be made
    /// longer: theirs are not.
    pub rigid: Vec<Range<u32>>,
    /// Note calls in the gap over the line.
    over: Vec<Range<usize>>,
    /// Figures and labels that take no space from CJK neighbours.
    pub apart: Vec<postext_measure::cjk::units::Apart>,
    /// Whether the notes of this text are folded into two rows.
    pub folds: bool,
    pub notes: Vec<postext_measure::cjk::notes::Note>,
    pub inserted: Vec<super::annotations::Inserted>,
    /// Book titles marked without brackets.
    pub titles: Vec<(u32, u32)>,
    /// Emphasized characters set with dots instead of slanting.
    pub(super) upright: Vec<Range<usize>>,
    /// What the runs of the text ask to have drawn with them.
    pub decor: Vec<Option<std::sync::Arc<super::decor::Decor>>>,
}

fn linguistic<'a>(
    lang: &mut Languages,
    word: &'a str,
    style: &ParagraphStyle,
    run: Option<&Span>,
) -> Result<Cow<'a, str>> {
    if !style.hyphenate || word.len() < style.rules.minimum.unwrap_or(4) {
        return Ok(Cow::Borrowed(word));
    }
    let dictionary = run.and_then(Span::passage_language).map_or(&*style.dictionary, |tag| {
        // The patterns of the text also serve a passage in its language.
        if Languages::resolve(tag).is_none() && crate::language::tag::same(tag, &style.text.language) {
            &style.dictionary
        } else {
            tag
        }
    });
    Ok(Cow::Owned(lang.hyphenate(word, dictionary, &style.rules)?))
}

/// The runs of formatted text, each of which is divided on its own. An
/// intact word may cross several.
struct Runs<'a> {
    text: &'a Text,
    plain_code: bool,
    /// Citations and page numbers stand apart from the words beside them.
    own: bool,
    next: usize,
    end: usize,
}
impl<'a> Runs<'a> {
    fn new(text: &'a Text, style: &ParagraphStyle) -> Option<Self> {
        let formatted = !text.spans.is_empty() && !super::plain_words(text, style);
        let (plain_code, own) = (style.inline_code.is_none(), super::links::formatted(text, &style.text));
        formatted.then_some(Self { text, plain_code, own, next: 0, end: 0 })
    }

    /// End of the run at a position that only moves forward.
    fn end(&mut self, at: usize) -> usize {
        let spans = &self.text.spans;
        while self.end <= at && self.next < spans.len() {
            let mut last = &spans[self.next];
            self.next += 1;
            while let Some(more) =
                spans.get(self.next).filter(|s| super::links::joined(last, s, (self.plain_code, self.own)))
            {
                last = more;
                self.next += 1;
            }
            self.end = last.range.end;
        }
        if self.end <= at { usize::MAX } else { self.end }
    }

    fn span(&self, at: usize) -> Option<&'a Span> {
        let spans = &self.text.spans;
        spans.get(spans.partition_point(|s| s.range.end <= at))
    }

    /// Text a line may leave or enter at a dash.
    fn words(&self, at: usize) -> bool {
        self.span(at).is_some_and(|s| {
            !matches!(s.role, Inline::Math(_) | Inline::Object(..)) && (self.plain_code || s.role != Inline::Code)
        })
    }
}

/// Whether a soft hyphen of the source divides its word: only between two
/// letters, marks or digits. Beside a bracket or a stop it is not printed.
pub(super) fn divides(before: Option<char>, mut after: impl Iterator<Item = char>) -> bool {
    let word = |c: char| c.is_alphanumeric() || unicode_normalization::char::is_combining_mark(c);
    before.is_some_and(word) && after.find(|&c| c != '\u{ad}').is_some_and(word)
}

/// The first `units` of a word.
fn head(word: &str, units: usize) -> &str {
    if units >= word.len() {
        return word;
    }
    crate::source::byte_of(word, units).map_or(word, |at| &word[..at])
}

/// Letters of the scripts written without spaces, whose words come from a
/// list. A line ends between two of them as it does at a word space.
pub(super) fn word_list(c: u16) -> bool {
    matches!(c, 0xe01..=0xecf | 0x1000..=0x109f | 0x1780..=0x17dd | 0xa9e0..=0xaa7f)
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
    pub fn plain_words(&self, text: &Text, style: &ParagraphStyle) -> bool {
        self.boundaries.is_empty()
            && self
                .standalone
                .map_or_else(|| super::plain_words(text, style), |kind| kind == super::standalone::Kind::Plain)
    }

    pub fn plain_greedy(&self, text: &Text, style: &ParagraphStyle) -> bool {
        self.boundaries.is_empty()
            && self.standalone.map_or_else(
                || super::plain_greedy(text, style),
                |kind| !style.optimal && kind == super::standalone::Kind::Plain,
            )
    }

    pub(super) fn break_classes(&self) -> postext_measure::rich::BreakClasses<'_> {
        postext_measure::rich::BreakClasses {
            authored: &self.authored,
            free: &self.free,
            cluster_ends: &self.clusters,
            ..Default::default()
        }
    }

    // A cut made only to fit an overwide word has no ordinary
    // opportunity. Like a free joint, it divides the word without
    // adding a mark or repeating a hard hyphen on the next line.
    pub(super) fn joint(&self, at: usize) -> Option<bool> {
        if self.free.binary_search(&(at as u32)).is_ok()
            || self.address_joint(at)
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
            } else if bp.bare
                && at > 0
                && (self.units[at - 1] == u16::from(b'/') && !self.inside_address(at - 1)
                    || word_list(self.units[at - 1]))
            {
                self.free.push(bp.at);
            }
        }
    }

    /// Whether the dictionary cuts words that their language shapes whole.
    pub(super) fn divided(&self, style: &ParagraphStyle) -> bool {
        !style.writing.vertical() && !style.text.shaping_language().is_empty() && self.breaks.iter().any(|b| !b.bare)
    }

    /// A paragraph whose dictionary cuts its words is measured word by word,
    /// and there only a pair with three letters on each side of its slash
    /// parts at it.
    fn keep_short_pairs(&mut self) {
        let mut breaks = std::mem::take(&mut self.breaks);
        breaks.retain(|b| {
            let at = b.at as usize;
            let (head, tail) = self.units.split_at(at);
            !b.bare
                || head.last() != Some(&u16::from(b'/'))
                || self.authored_break(at)
                || self.inside_address(at - 1)
                || super::slash::ordinary(head, tail.iter().map_while(|&u| char::from_u32(u.into())))
        });
        self.breaks = breaks;
    }

    /// A justified paragraph without a style takes the break of a compound
    /// between two letters on each side of its hyphen: none ends on `e-`.
    fn keep_long_halves(&mut self) {
        let units = &self.units;
        let letter = |at: Option<usize>| {
            at.and_then(|i| units.get(i)).and_then(|&u| char::from_u32(u.into())).is_some_and(char::is_alphabetic)
        };
        let short = |b: &Opportunity| {
            let at = b.at as usize;
            b.bare && units[at - 1] == u16::from(b'-') && !(letter(at.checked_sub(3)) && letter(Some(at + 1)))
        };
        self.halves.extend(self.breaks.iter().filter(|b| short(b)).map(|b| b.at));
        self.breaks.retain(|b| !short(b));
    }

    /// Whether a line ending here ends between two words of a script
    /// written without spaces.
    pub(super) fn word_end(&self, at: usize) -> bool {
        at > 0 && word_list(self.units[at - 1]) && self.free.binary_search(&(at as u32)).is_ok()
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
        (passages, literal_word): (&Passages<'_>, bool),
    ) -> Result<()> {
        self.folds = passages.folds;
        self.decor = super::decor::read(text, style);
        self.units.clear();
        self.map.clear();
        self.spans.clear();
        self.breaks.clear();
        self.halves.clear();
        self.addresses.clear();
        self.character_spaces.clear();
        // Without the setting, only justified text without a style in it
        // keeps a compound whole.
        let plain_request = self.standalone == Some(super::standalone::Kind::Plain);
        let styled_request = self.standalone == Some(super::standalone::Kind::Styled);
        self.whole_compounds = !styled_request
            && raw.contains('-')
            && super::keeps_compounds(style)
            && super::repeat::compound(raw)
            && (plain_request
                || super::unstyled(text, style)
                    && !text.spans.iter().any(Span::address)
                    && !raw.split_whitespace().any(super::address::address));
        let slash = raw.contains('/');
        let plain_slashes =
            slash && !styled_request && (plain_request || self.whole_compounds || super::plain_words(text, style));
        self.slash_breaks = slash && style.slashes && (style.hyphenate || !plain_slashes);
        self.boundaries.clear();
        self.joins.clear();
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
        self.upright.clear();
        self.stacked.clear();
        self.fixed.clear();
        self.calls.clear();
        self.label = None;
        self.scripts.clear();
        self.apart.clear();
        self.moved.clear();
        self.over.clear();
        self.rigid.clear();
        self.notes.clear();
        self.inserted.clear();
        self.titles.clear();
        self.groups.clear();
        let named = &passages.named;
        let folded = |c: &crate::CharacterStyle| style.annotations.as_ref().is_some_and(|a| std::ptr::eq(&a.fold, c));
        let em = |v: Option<crate::TextLength>| v.map_or(0., |v| v.pixels(style.text.size));
        self.groups.extend(named.iter().map(|t| SlotGroup {
            // A folded note is set solid.
            letter_spacing: match t.style {
                Some(s) if folded(s) => -style.text.tracking,
                own => em(own.and_then(|s| s.tracking)),
            },
            word_spacing: em(t.style.and_then(|s| s.word_spacing)),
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
        let mut earlier = None;
        let brackets = if passages.marked {
            let stop = offset + crate::Offset::len_of(raw).utf16;
            super::annotations::brackets(text, style, offset..stop)
        } else {
            vec![]
        };
        let mut brackets = brackets.iter().peekable();
        let mut before_previous = None;
        let mut previous = None;
        let mut remaining = raw;
        let mut runs = Runs::new(text, style);
        let mut compound = false;
        let mut inside = false;
        let mut rest = 0;
        while !remaining.is_empty() {
            let space = remaining.chars().next().unwrap().is_whitespace();
            // A word that crosses several runs is looked through once.
            let n = if inside {
                rest
            } else {
                remaining.find(|c: char| c.is_whitespace() != space).unwrap_or(remaining.len())
            };
            if !inside {
                compound = !space && !style.compounds && super::repeat::compound(&remaining[..n]);
            }
            let mut token = &remaining[..n];
            let mut run = None;
            if let Some(runs) = &mut runs
                && !space
            {
                token = head(token, runs.end(original) - original);
                run = runs.span(original);
                if inside && !runs.words(original - 1) {
                    earlier = None;
                    before_previous = None;
                    previous = None;
                }
            }
            remaining = &remaining[token.len()..];
            inside = token.len() < n;
            rest = n - token.len();
            let url = !plain_request && !space && (run.is_some_and(Span::address) || super::address::address(token));
            let beginning = self.units.len();
            let whole = space || url || reference_at(text, original..original + token.utf16_len());
            let formatted = if whole || compound { Cow::Borrowed(token) } else { linguistic(lang, token, style, run)? };
            // The letters of a joining script connect: no soft hyphen divides
            // such a word, not even one its author typed.
            let joining = formatted.contains('\u{ad}')
                && postext_measure::rich::tokenize::joining_script_in(&token.encode_utf16().collect::<Vec<_>>());
            let mut authored = token.chars().peekable();
            let mut chars = formatted.chars().peekable();
            while let Some(c) = chars.next() {
                let present = authored.peek() == Some(&c);
                if present {
                    while let Some(b) = brackets.next_if(|b| b.at <= original) {
                        self.insert(b);
                    }
                    authored.next();
                }
                let next = chars.peek().copied();
                // A code word and its enclosing paragraph must use the same
                // UTF-16 offsets. Preserve authored controls for shaping even
                // when the entire word has zero advance. Discretionaries
                // inserted by the language dictionary are still projected.
                if matches!(c, '\u{ad}' | '\u{200b}')
                    // A standalone tab field preserves its literal terminator.
                    && !(present && c == '\u{200b}' && next.is_none() && remaining.starts_with('\t') && self.standalone.is_some())
                    && !(present && (literal_word || (style.inline_code.is_some() && code_at(text, original))))
                {
                    if present {
                        self.hidden.push(original);
                    }
                    if !((url || joining) && c == '\u{ad}')
                        && (present
                            || c != '\u{200b}'
                            || plain_slashes && (self.slash_breaks || style.text.host_shaping))
                        && previous.is_some_and(|p: char| !p.is_whitespace())
                        && next.is_some_and(|p| !p.is_whitespace())
                        && (c != '\u{ad}' || !present || divides(previous, chars.clone()))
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
                        && (c == '-'
                            && self.units.len() > beginning + 1
                            && (previous.is_some_and(char::is_alphabetic) && next.is_some_and(char::is_alphabetic)
                                || self.whole_compounds
                                    && previous.is_some_and(char::is_alphanumeric)
                                    && next.is_some_and(char::is_alphanumeric))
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
                    earlier = before_previous;
                    before_previous = previous;
                    previous = Some(c);
                }
                if present {
                    original += c.len_utf16()
                }
            }
            if url {
                self.addresses.push(beginning..self.units.len());
            } else if inside
                && !space
                && style.dashes
                && let Some(runs) = &runs
                && let Some(mark @ ('—' | '–')) = previous
                && runs.words(original - 1)
                && runs.words(original)
                && !run.is_some_and(|s| matches!(s.role, Inline::Reference(_)))
                && super::dash::allowed(mark, earlier, before_previous, remaining.chars().next())
            {
                self.joins.push(self.units.len() as u32);
            }
        }
        for b in brackets {
            self.insert(b);
        }
        self.map.push(original as u32);

        let listed = self.units.iter().any(|&c| word_list(c));
        if listed {
            for word in lang.word_breaks(raw)? {
                let at = self.map.partition_point(|&v| (v as usize) < offset + word.utf16);
                self.breaks.push(Opportunity { at: at as u32, bare: true });
            }
            self.breaks.sort_unstable_by_key(|p| (p.at, !p.bare));
            self.breaks.dedup_by_key(|p| p.at);
        }
        if !raw.is_ascii() {
            let mut at = offset;
            for (_, g) in crate::graphemes::graphemes(raw) {
                at += g.utf16_len();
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
        let lined = passages.marked && style.annotations.as_ref().is_some_and(|a| a.lined);
        if !self.inserted.is_empty() || self.folds || lined {
            self.annotate(text, lined);
        }
        self.breaks.retain(|p| p.at > 0 && (p.at as usize) < self.units.len());
        if plain_slashes && !self.whole_compounds && self.divided(style) {
            self.keep_short_pairs();
        }
        if style.optimal
            && style.hard_hyphen
            && (style.compounds || !style.hyphenate)
            && style.align == crate::Alignment::Justify
            && style.text.shaping_language().is_empty()
            && raw.contains('-')
            && super::unstyled(text, style)
        {
            self.keep_long_halves();
        }
        let mut next = 0;
        let fold = named.iter().position(|t| t.style.is_some_and(folded));
        let mut previous_span = None;
        let mut linked = false;
        let look = (style.inline_code.is_none(), super::links::formatted(text, &style.text));
        let mut small_caps = style.small_caps;
        let mut capitals = vec![];
        let mut pairs = Vec::new();
        let mut previous_script = false;
        for span in text.spans.iter().skip(text.spans.partition_point(|s| s.range.end <= offset)) {
            if span.range.start >= original {
                break;
            }
            let start = self.unit(span.range.start).min(self.units.len());
            let end = self.map.partition_point(|&v| (v as usize) < span.range.end).min(self.units.len());
            if start > next {
                self.gap(next..start, fold)
            }
            if start < end {
                let character = self.character(style, span);
                small_caps |= span.marks.small_caps || character.is_some_and(|c| c.small_caps);
                if character.is_some_and(|c| c.uppercase) {
                    capitals.push(start..end);
                }
                let reference = match span.role {
                    Inline::Reference(_) => style.references,
                    _ => (false, false),
                };
                if style.kashida.is_some() && matches!(span.role, Inline::Reference(_) | Inline::Footnote(_)) {
                    self.rigid.push(start as u32..end as u32);
                }
                let bold = span.marks.bold || reference.0;
                let italic = span.marks.italic || reference.1 || character.is_some_and(|c| c.italic);
                let link = matches!(span.role, Inline::Link(_));
                let dotted = super::decor::dotted(style, span) && {
                    let parts = self.emphasized(start..end);
                    parts.iter().any(|p| p.1) && {
                        for (range, eastern) in parts {
                            if eastern {
                                self.upright.push(range.clone());
                            }
                            self.span(range, bold, !eastern);
                        }
                        true
                    }
                };
                if dotted {
                    linked = link;
                } else if start == next
                    && (!linked || !link)
                    && previous_span.is_some_and(|prev| super::links::joined(prev, span, look))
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
                    let own = if named.is_empty() { None } else { style.type_of(span, character) };
                    if let Some(i) = own.and_then(|t| named.iter().position(|n| *n == t)) {
                        self.spans.last_mut().unwrap().font_slot += (NATIVE_FONT_SLOTS * (i + 1)) as u8;
                    }
                    linked = link;
                }
                previous_span = (!dotted).then_some(span);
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
                // A blank in the pattern of a call belongs to it: the line does
                // not part there, nor does it stretch. That of a number at the
                // start of a note keeps its width.
                let blank = |u: &u16| *u == 0x20;
                if matches!(span.role, Inline::Footnote(_)) {
                    self.units[start..end].iter_mut().filter(|u| blank(u)).for_each(|u| *u = 0xa0);
                } else if self.standalone.is_none() && start == 0 && text.numbered(0) {
                    if super::cjk::route(raw, style, false) == super::cjk::Route::Cells {
                        self.fixed.extend((0..end).filter(|&i| blank(&self.units[i])).map(|i| i as u32));
                    } else {
                        self.units[..end].iter_mut().filter(|u| blank(u)).for_each(|u| *u = 0xa0);
                    }
                }
                let shift = match &span.role {
                    Inline::Footnote(_) if !style.note_inline => -0.333,
                    Inline::Mark(name) if &**name == "smallcaps" => {
                        small_caps = true;
                        0.
                    }
                    _ if span.script().is_some() => {
                        if span.script() == Some("sup") {
                            -0.333
                        } else {
                            0.15
                        }
                    }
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
                        self.fixed.extend(start as u32..end as u32);
                        0.0
                    }
                    _ => 0.0,
                };
                let call = matches!(span.role, Inline::Footnote(_));
                if call && style.stacks.is_some() {
                    self.calls.push(start..end);
                }
                let whole = call || matches!(span.role, Inline::Reference(_));
                let (over, moved) = if call { style.call_position(span) } else { (false, 0.) };
                if over {
                    self.over.push(start..end);
                }
                if shift != 0. || whole {
                    let (start, end) = (start as u32, end as u32);
                    self.apart.push(postext_measure::cjk::units::Apart { start, end, whole, over });
                }
                if moved != 0. {
                    self.moved.push((start..end, moved));
                }
                if shift != 0.0 {
                    self.spans.last_mut().unwrap().font_slot += 4;
                    let mut amount = shift;
                    let script = !whole && !span.marks.small_caps;
                    if script
                        && previous_script
                        && let Some((prev, last)) = self.scripts.last_mut()
                        && prev.end == start
                        && *last * shift < 0.
                        && self.stacked.last().copied() != Some(prev.start as u32)
                    {
                        // Only the two words touching the seam share a pen.
                        // A space starts a separate token even in a script.
                        let from = self.units[prev.clone()]
                            .iter()
                            .rposition(|&u| is_breaking_space_u16(u))
                            .map_or(prev.start, |i| prev.start + i + 1);
                        let to = self.units[start..end]
                            .iter()
                            .position(|&u| is_breaking_space_u16(u))
                            .map_or(end, |i| start + i);
                        if from < start && start < to {
                            pairs.push(from as u32..to as u32);
                            self.stacked.push(start as u32);
                            if amount > 0. { amount = 0.25 } else { *last = 0.25 }
                        }
                    }
                    previous_script = script;
                    self.scripts.push((start..end, amount));
                }
            }
            next = end;
        }
        // Neither the optimal solver nor the greedy fallback may divide
        // a stacked pair. Measure both complete words before sharing the
        // larger advance, without losing the source of either word.
        if !pairs.is_empty() {
            let mut pairs = pairs.into_iter().peekable();
            self.breaks.retain(|b| {
                while pairs.next_if(|r| r.end <= b.at).is_some() {}
                pairs.peek().is_none_or(|r| b.at <= r.start)
            });
        }
        if next < self.units.len() {
            self.gap(next..self.units.len(), fold)
        }
        self.stand_arabic(style);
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
        self.keep_label_spaces(text);
        if listed {
            self.keep_repetition_spaces();
        }
        self.costs.clear();
        if style.spaces.any() && !style.writing.vertical() {
            let run = |s: &Span| s.passage_language().map(|tag| (s.range.clone(), super::ties::Language::of(tag)));
            let runs: Vec<_> = text.spans.iter().filter_map(run).collect();
            self.costs = style.spaces.spaces(&self.units, &runs);
        }
        use postext_measure::rich::tokenize::{is_breaking_space_u16, is_character_space_run};
        // Text with cuts of the dictionary is set word by word, where every
        // breaking space parts two words.
        if self.fixed.is_empty()
            && self.units.iter().any(|&u| u >= 0x1680 && is_breaking_space_u16(u))
            && self.plain_words(text, style)
            && !self.divided(style)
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

    /// Whether a break that consumes these units costs anything.
    pub(super) fn resists(&self, range: Range<usize>) -> bool {
        let at = self.costs.partition_point(|&(at, _)| (at as usize) < range.start);
        self.costs.get(at).is_some_and(|&(at, _)| (at as usize) < range.end)
    }

    /// Whether a unit belongs to a label whose letters keep their length.
    pub(super) fn is_rigid(&self, unit: usize) -> bool {
        let at = self.rigid.partition_point(|r| r.end as usize <= unit);
        self.rigid.get(at).is_some_and(|r| r.start as usize <= unit)
    }

    /// Cells keep the spacing of the grid in any face. A folded note keeps
    /// its own, which has none.
    pub(super) fn clear_groups(&mut self) {
        if self.folds {
            for g in &mut self.groups {
                *g = SlotGroup { letter_spacing: g.letter_spacing, ..Default::default() };
            }
        } else {
            self.groups.fill(Default::default());
        }
    }

    pub(super) fn character_space(&self, at: usize) -> bool {
        self.character_spaces.binary_search(&(at as u32)).is_ok()
    }

    pub fn orientation(&self, at: usize) -> Option<&(Range<usize>, u8)> {
        self.oriented
            .get(self.oriented.partition_point(|(range, _)| range.end <= at))
            .filter(|(range, _)| range.contains(&at))
    }

    /// Parts of an emphasized run, and whether each is East Asian.
    fn emphasized(&self, range: Range<usize>) -> Vec<(Range<usize>, bool)> {
        let mut out: Vec<(Range<usize>, bool)> = vec![];
        let mut at = range.start;
        let text = String::from_utf16_lossy(&self.units[range]);
        for g in text.graphemes(true) {
            let end = at + g.utf16_len();
            let eastern = g.chars().next().is_some_and(super::decor::eastern);
            match out.last_mut() {
                Some(last) if last.1 == eastern => last.0.end = end,
                _ => out.push((at..end, eastern)),
            }
            at = end;
        }
        out
    }

    /// Whether a character of an emphasized run stands upright.
    pub fn stands(&self, at: usize) -> bool {
        self.upright.get(self.upright.partition_point(|r| r.end <= at)).is_some_and(|r| r.contains(&at))
    }

    /// What a run of the text asks to have drawn with it.
    pub fn look(&self, span: usize) -> Option<&std::sync::Arc<super::decor::Decor>> {
        self.decor.get(span)?.as_ref()
    }

    pub fn shift(&self, at: usize) -> f64 {
        self.scripts
            .get(self.scripts.partition_point(|(range, _)| range.end <= at))
            .filter(|(range, _)| range.contains(&at))
            .map_or(0., |p| p.1)
    }

    /// Note calls that stand over the text and take no room in the line.
    pub fn over(&self, at: usize) -> Option<&Range<usize>> {
        self.over.get(self.over.partition_point(|r| r.end <= at)).filter(|r| r.contains(&at))
    }

    /// Whether what stands here keeps its width on a tracked line.
    pub fn fixed(&self, at: usize) -> bool {
        self.example(at).is_some()
            || self.over(at).is_some()
            || self.advances.binary_search_by_key(&(at as u32), |v| v.0).is_ok()
    }

    pub fn has_over(&self) -> bool {
        !self.over.is_empty()
    }

    /// Distance of a note call from the line of its text.
    pub fn offset(&self, at: usize) -> f64 {
        let i = self.moved.partition_point(|(range, _)| range.end <= at);
        self.moved.get(i).filter(|(range, _)| range.contains(&at)).map_or(0., |p| p.1)
    }

    /// A line that ends on the dash of a run is a divided one.
    pub(super) fn after_joined_dash(&self, at: usize) -> bool {
        self.joins.binary_search(&(at as u32)).is_ok()
            // The quotation solver can have made an explicit dash
            // opportunity into a boundary between two shaping runs.
            || at > 0 && matches!(self.units.get(at - 1), Some(0x2013 | 0x2014))
                && self.boundaries.binary_search(&(at as u32)).is_ok()
                && self.breaks.binary_search_by_key(&(at as u32), |p| p.at).is_ok()
    }

    /// Where a line may end between two runs, at no cost.
    pub(super) fn openings(&self) -> Cow<'_, [u32]> {
        if self.joins.is_empty() {
            return Cow::Borrowed(&self.boundaries);
        }
        let mut all = [&*self.boundaries, &self.joins].concat();
        all.sort_unstable();
        all.dedup();
        Cow::Owned(all)
    }

    /// The word opens with a dash, a hyphen or a slash right after a box of
    /// code, a formula or a label. A line does not end after that mark.
    pub(super) fn leads_after_box(&self, at: usize) -> bool {
        let Some(mark) = at.checked_sub(1).filter(|&i| i > 0) else { return false };
        matches!(self.units[mark], 0x2d | 0x2f | 0x2013 | 0x2014)
            && (self.example(mark - 1).is_some() && self.example(mark).is_none() || self.units[mark - 1] == 0xfffc)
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
    pub(super) fn span(&mut self, range: Range<usize>, bold: bool, italic: bool) {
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
        let end = match range.end.checked_sub(1) {
            // An added bracket has a place in the text and no extent.
            Some(last) if last >= range.start => {
                self.map[last] as usize + usize::from(self.inserted.is_empty() || self.bracket(last).is_none())
            }
            _ => start,
        };
        start..end.max(start)
    }
}
