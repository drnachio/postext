//! Paragraph composition and preview. Native callers share the rich-text
//! solver with WASM and retain geometric output in directly addressable Rust
//! slices. A worker can set many paragraphs without reopening its fonts.
mod accessible;
mod address;
mod annotations;
pub(crate) mod baseline;
pub(crate) use annotations::{Added, added, titled};
pub(crate) use upright::stretches;
mod canvas;
mod capitals;
pub(crate) mod cell;
pub(crate) use address::address;
pub(crate) use capitals::{capitalized, uppercase as upper_unit};
pub(crate) mod chip;
mod code;
pub use code::CodeBox;
pub(crate) mod swatch;
pub(crate) mod vertical;
pub use chip::{Chip, InlineBoxKind};
pub(crate) mod cjk;
pub use cjk::design_cells;
pub(crate) mod conum;
mod dash;
pub(crate) mod decor;
pub use decor::{LineMark, LineMarkKind, LinkUnderline};
mod direction;
mod equation;
mod slash;
pub use equation::{Equation, EquationGlyph};
pub(crate) mod faces;
mod fit;
mod forced;
mod general;
mod given;
mod ideographic;
mod ink;
pub(crate) use ink::orientation;
mod input;
pub(crate) mod kept;
mod label;
pub(crate) use label::joins;
mod leader;
mod links;
pub(crate) mod listing;
pub(crate) mod mark;
mod model;
mod overline;
pub use overline::EmphasisRule;
pub(crate) mod number;
pub(crate) mod pen;
mod planned;
mod rich;
mod ruby;
mod script;
mod segments;
mod shorten;
pub(crate) use shorten::Inputs as Prepared;
pub(crate) mod spaces;
mod spread;
pub use ruby::{Kunten, Reading, ReadingRun, RubyPosition};
pub(crate) use ruby::{annotation_style as ruby_style, written_kunten};
pub use segments::MeasuredSegment;
mod repeat;
pub(crate) mod stacks;
mod standalone;
pub(crate) use standalone::Objects;
pub use standalone::ParagraphSession;
pub(crate) mod symbol;
mod tabs;
pub(crate) mod ties;
mod upright;
pub(crate) mod verse;
pub use tabs::{TabLeader, TabLeaderKind, TabPlacement};

use crate::utf16::Utf16 as _;
use crate::{Block, Error, FontLibrary, Languages, ParagraphStyle, Result, Typesetter, markup::Text};
use faces::Faces;
use ink::{Context, Ink};
use input::Input;
use kept::Kind;
pub(crate) use model::Cell;
pub use model::{
    Glyph, GlyphRun, HangingSpaces, Initial, InitialNotice, Line, ListingLine, Measures, Opening, Paragraph, TaskMark,
    WordDivision,
};
use postext_measure::RichParagraphMeasurer;
use std::sync::Arc;

/// A wrapped separator opens the following line. All other unprinted
/// spaces at the end of the line belong to this line's caret positions.
/// Keep them outside the printed measure and the justification ratio.
fn typed_spaces(lines: &mut [Arc<Line>], text: &Text, length: usize, advance: f64) {
    let units: Vec<_> = text.value.encode_utf16().collect();
    for i in 0..lines.len() {
        let line = &lines[i];
        let end = line.plain.end;
        let next = lines.get(i + 1).map(|l| l.plain.start);
        let limit = next.unwrap_or(units.len()).min(units.len());
        let available = units.get(end..limit).unwrap_or_default();
        let spaces = available.iter().take_while(|&&u| u == 32).count();
        let wraps = next == Some(end + spaces);
        let count = spaces.saturating_sub(usize::from(wraps));
        if count == 0 && !line.plain.is_empty() {
            continue;
        }
        let line = Arc::make_mut(&mut lines[i]);
        let start = text.original(end).unwrap_or(length).min(length);
        let source = start..(start + count).min(length);
        line.hanging_spaces = Some(Arc::new(HangingSpaces { source, advance }));
        let after = end + count;
        let at = if after == units.len() { length } else { text.original(after).unwrap_or(length) };
        line.source.end = at.clamp(line.source.start, length.max(line.source.start));
    }
}

// The 1.x plain greedy path keeps the consumed word separator
// in the exchange string. Formatted and bidirectional runs take
// the rich path. Inspect the paragraph once when caching a record.
pub(crate) fn plain_greedy(text: &Text, style: &ParagraphStyle) -> bool {
    !style.optimal && !(style.spaces.any() && spaces::ruled(&text.value, style)) && plain_words(text, style)
}
pub(crate) fn plain_words(text: &Text, style: &ParagraphStyle) -> bool {
    !text.value.contains('\u{ad}') && unstyled(text, style)
}
/// The same for a text that can have soft hyphens of its author.
pub(crate) fn unstyled(text: &Text, style: &ParagraphStyle) -> bool {
    use postext_bidi::{AL, FSI, R, RLE, RLI, RLO, class_code};
    // The language-aware breaker measures an intact word across
    // potential cuts. At a real cut, both sides get measured again.
    let whole = !style.text.shaping_language().is_empty() && !style.writing.vertical() && !keeps_compounds(style);
    // Rows of the generated lists are set as formatted text: a word wider
    // than its column is divided with a hyphen.
    !style.rtl
        // A paragraph that gives its lines is set as formatted text.
        && !text.is_given()
        && !(style.repeat_hyphen && repeat::compound(&text.value))
        && style.rows.is_none()
        && (!style.writing.vertical() || !vertical::needs_cells(&text.value, style))
        && style.text.word_spacing == 0.
        && style.text.tracking == 0.
        && style.zone.is_none()
        && text.spans.iter().all(|s| {
            // The joints of a printed address belong to its run.
            s.marks == Default::default()
                && !s.address()
                && (matches!(s.role, crate::Inline::Text | crate::Inline::Link(_) | crate::Inline::Tabs(_))
                    || matches!(&s.role,crate::Inline::Mark(n)if &**n=="tab")
                    // Code without a style of its own is ordinary text.
                    || (s.role == crate::Inline::Code && style.inline_code.is_none()))
        })
        // So do those of an address among the words.
        && !text.value.split_whitespace().any(address::address)
        && !text.value.chars().any(|c| {
            matches!(c, '\n' | '\u{2028}' | '\u{2029}' | '\u{2007}')
                || (whole && matches!(c, '-' | '\u{2010}'..='\u{2015}'))
                || (!c.is_ascii() && matches!(class_code(c as u32), R | AL | RLE | RLO | RLI | FSI))
        })
        && matches!(cjk::route(&text.value, style, true), cjk::Route::Words | cjk::Route::Mixed)
}

/// Whether the style asks for the lines of postext 1.4, where justified
/// text without a style in it never ends one at the hyphen of a compound.
pub(crate) fn keeps_compounds(style: &ParagraphStyle) -> bool {
    style.optimal
        && style.align == crate::Alignment::Justify
        && !style.hard_hyphen
        && !style.repeat_hyphen
        && (style.compounds || !style.hyphenate)
}

// The direction of a box says nothing about the majority script of
// the words in it. A Latin story in an RTL frame can still tighten.
// Use the same Unicode joining table as the rich word measurer.
pub(crate) fn mostly_joining(value: &str) -> bool {
    use postext_measure::rich::tokenize::joins_letters;
    use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
    if value.is_ascii() {
        return false;
    }
    let (mut letters, mut joining) = (0usize, 0usize);
    // The bytes that are left limit the letters that are left.
    let mut left = value.len();
    for c in value.chars() {
        left -= c.len_utf8();
        let letter = match c {
            '\0'..='\u{7f}' => c.is_ascii_alphabetic(),
            // The letters of Arabic, without the marks.
            '\u{620}'..='\u{64a}' => true,
            _ => c.general_category_group() == GeneralCategoryGroup::Letter,
        };
        if letter {
            letters += 1;
            joining += usize::from(joins_letters(c));
            if joining > (letters + left) / 2 {
                return true;
            }
            if joining + left <= letters / 2 {
                return false;
            }
        }
    }
    joining > letters / 2
}

type Label = (crate::Color, Option<crate::Alignment>);

enum Setting<'a> {
    /// Public measurement may read the solver's output directly when
    /// the paragraph needs no placement of annotations, objects or cells.
    Unplaced {
        capture: &'a mut standalone::Capture,
        objects: Objects<'a>,
        traces: Option<&'a mut standalone::Traces>,
    },
    InlineLabel,
    Strip {
        label: Option<Label>,
    },
    /// One written line, always read as formatted text.
    Verse,
    Normal {
        split_words: bool,
        label: Option<Label>,
    },
    Shorter(shorten::Profile, Option<&'a mut shorten::Inputs>),
}

struct Widths<'a> {
    sizes: Vec<f64>,
    indents: Vec<f64>,
    avoid: &'a [u32],
    looseness: i32,
    whole_words: bool,
}
impl<'a> Widths<'a> {
    fn new(style: &ParagraphStyle, measures: &Measures<'a>, start: usize) -> Result<Self> {
        let count = measures.widths.len().max(measures.indents.len()).max(2).saturating_sub(start).max(1);
        if measures.widths.is_empty() || count > 1_000_000 {
            return Err(Error::Layout("a paragraph needs a finite set of widths".into()));
        }
        let mut sizes = Vec::with_capacity(count);
        let mut indents = Vec::with_capacity(count);
        for i in start..start + count {
            let width = measures.widths[i.min(measures.widths.len() - 1)];
            let indent = if measures.indents.is_empty() {
                style.line_indent(i == 0, width)
            } else {
                measures.indents[i.min(measures.indents.len() - 1)]
            };
            let size = width - indent - style.inset - style.end_inset.unwrap_or(style.inset);
            if !size.is_finite() || !indent.is_finite() || width <= 0.0 || width > 1e8 {
                return Err(Error::Layout("invalid line measure".into()));
            }
            sizes.push(size.max(0.));
            indents.push(indent);
        }
        Ok(Self {
            sizes,
            indents,
            avoid: measures.avoid_hyphens,
            looseness: measures.looseness,
            whole_words: measures.whole_words,
        })
    }
    fn at(&self, index: usize) -> (f64, f64) {
        let i = index.min(self.sizes.len() - 1);
        (self.sizes[i], self.indents[i])
    }
}

/// A reusable worker. Its caches are private to the worker and never
/// determine line breaks. Font and dictionary data are shareable.
pub struct Composer {
    worker: Typesetter,
    languages: Languages,
    rich: RichParagraphMeasurer,
    cjk: postext_measure::CjkComposer,
    direction: direction::Cache,
    ink: Ink,
    pub(crate) drawings: crate::layout::Drawings,
    input: Input,
    labels: Option<Box<ruby::Labels>>,
    marks: mark::Marks,
    kept: kept::Kept,
    lettering: Option<Box<(crate::comics::lettering::panel::Letterer, crate::comics::lettering::LetterPainter)>>,
}
impl Composer {
    /// Create a worker using the supplied font library.
    pub fn new(fonts: FontLibrary) -> Self {
        Self::with_languages(fonts, Languages::new())
    }
    /// Share a set of already compiled language dictionaries.
    pub fn with_languages(fonts: FontLibrary, languages: Languages) -> Self {
        Self {
            worker: Typesetter::new(fonts),
            languages,
            rich: RichParagraphMeasurer::new(),
            cjk: postext_measure::CjkComposer::new(),
            direction: Default::default(),
            ink: Ink::default(),
            drawings: Default::default(),
            input: Input::default(),
            labels: None,
            marks: Default::default(),
            kept: Default::default(),
            lettering: None,
        }
    }
    /// Use the measures of another worker, when its faces and dictionaries
    /// are the same. The texts it kept are found by all that sets them.
    pub(crate) fn take_over(&mut self, last: Self) {
        if !last.fonts().serves_as(self.fonts()) || !last.languages.extends(&self.languages) {
            return;
        }
        let Self { worker, rich, cjk, direction, ink, .. } = last;
        *self = Self {
            worker,
            rich,
            cjk,
            direction,
            ink: ink.words_only(),
            ..Self::with_languages(FontLibrary::new(), self.languages.clone())
        };
    }
    pub(crate) fn lettering(
        &mut self,
    ) -> (&mut Typesetter, &mut crate::comics::lettering::panel::Letterer, &mut crate::comics::lettering::LetterPainter)
    {
        let (solve, paint) = self.lettering.get_or_insert_with(Default::default).as_mut();
        (&mut self.worker, solve, paint)
    }
    /// Access direct shaping and font registration on this worker.
    pub fn typesetter(&mut self) -> &mut Typesetter {
        self.labels = None;
        self.marks = Default::default();
        self.kept = Default::default();
        &mut self.worker
    }
    pub(crate) fn has_glyph(&mut self, font: crate::FontId, letter: char) -> Result<bool> {
        self.worker.has_glyph(font, letter)
    }
    /// Fonts used in returned paragraphs.
    pub fn fonts(&self) -> &FontLibrary {
        self.worker.fonts()
    }
    /// Another worker with the same faces and dictionaries, for a thread.
    pub(crate) fn beside(&self) -> Self {
        Self::with_languages(self.fonts().clone(), self.dictionaries().clone())
    }
    /// The same as [Self::languages] for reading. What is set stays valid.
    pub(crate) fn dictionaries(&self) -> &Languages {
        &self.languages
    }
    /// Mutable access for attaching or preloading dictionaries.
    pub fn languages(&mut self) -> &mut Languages {
        self.labels = None;
        self.marks = Default::default();
        self.kept = Default::default();
        &mut self.languages
    }
    /// Names of the cited authors, which are not divided. Tells whether they
    /// are others than before.
    #[cfg(feature = "csl")]
    pub(crate) fn keep_names<'a>(&mut self, names: impl Iterator<Item = &'a str>) -> bool {
        self.keep_name_words(Languages::words_of(names).into())
    }
    #[cfg(feature = "csl")]
    pub(crate) fn name_words(&self) -> Arc<std::collections::BTreeSet<String>> {
        self.languages.names()
    }
    #[cfg(feature = "csl")]
    pub(crate) fn keep_name_words(&mut self, words: Arc<std::collections::BTreeSet<String>>) -> bool {
        let changed = self.languages.keep_names(words);
        if changed {
            self.labels = None;
            self.marks = Default::default();
            self.kept = Default::default();
        }
        changed
    }
    /// Drop measurement and layout caches while retaining resources.
    pub fn clear_cache(&mut self) {
        self.worker.clear_cache();
        self.labels = None;
        self.marks = Default::default();
        self.kept = Default::default();
        self.ink = Ink::default();
        self.drawings = Default::default();
        self.input = Input::default();
        self.rich = RichParagraphMeasurer::new();
        self.cjk = postext_measure::CjkComposer::new();
        self.direction = Default::default();
    }
    /// Set a plain, in-memory paragraph without parsing Markdown.
    pub fn plain(&mut self, text: &str, style: &ParagraphStyle, width: f64) -> Result<Paragraph> {
        self.short(&Text::plain(text, 0), style, width)
    }
    /// A text that later revisions ask for again, set in one measure.
    pub(crate) fn short(&mut self, text: &Text, style: &ParagraphStyle, width: f64) -> Result<Paragraph> {
        self.again(text, text.units(), style, &Measures::uniform(&width))
    }
    /// A paragraph that later revisions can ask for in the same lines.
    pub(crate) fn again(
        &mut self,
        text: &Text,
        length: usize,
        style: &ParagraphStyle,
        measures: &Measures<'_>,
    ) -> Result<Paragraph> {
        self.keep(kept::Key { text, length, style, measures, kind: Kind::Text, more: [None; 2] })
    }
    /// The paragraph that [Self::again] gives, when it has `count` lines and
    /// the last one is not too short. Lines in another number are divided and
    /// not drawn. `inputs` belongs to one text with one style, in which only
    /// the tracking changes from one call to the next.
    pub(crate) fn exactly(
        &mut self,
        count: usize,
        (text, length): (&Text, usize),
        style: &ParagraphStyle,
        measures: &Measures<'_>,
        inputs: &mut Option<Prepared>,
    ) -> Result<Option<Paragraph>> {
        // Lines that are not drawn would pass for none at all.
        if count == 0 {
            return Ok(None);
        }
        let closes = style.justify_breaks && text.value.contains(forced::BREAKS);
        if style.fill.is_some() || style.tighten.is_some() || closes || text.is_given() {
            let set = self.again(text, length, style, measures)?;
            return Ok(Some(set).filter(|p| p.lines.len() == count && !p.runt));
        }
        let key = kept::Key { text, length, style, measures, kind: Kind::Text, more: [None; 2] };
        if let Some(p) = self.kept.paragraphs.get(&key) {
            return Ok(Some(p).filter(|p| p.lines.len() == count && !p.runt));
        }
        if self.kept.declined.get(&key) == Some(count) {
            return Ok(None);
        }
        if let Some(inputs) = inputs {
            inputs.turn(style);
        }
        let goal = Setting::Shorter(shorten::Profile::exactly(count), inputs.as_mut());
        let set = self.setting(text, length, style, measures, goal)?;
        match &set {
            Some(p) => self.kept.paragraphs.keep(&key, p.clone()),
            None => self.kept.declined.keep(&key, count),
        }
        Ok(set)
    }
    pub(crate) fn contents_look(&mut self, look: kept::Look) -> usize {
        self.kept.look(look)
    }
    /// A row of a list of contents with its folio and its second line. Its
    /// source ends at `end`. Returns the leader as text too.
    pub(crate) fn contents_row(
        &mut self,
        look: usize,
        (title, style): (&Text, &ParagraphStyle),
        more: [Option<&Arc<str>>; 2],
        (width, end): (f64, usize),
        set: impl FnOnce(&mut Self) -> Result<Option<(Paragraph, Option<Arc<str>>)>>,
    ) -> Result<Option<(Paragraph, Option<Arc<str>>)>> {
        let measures = Measures::uniform(&width);
        let key = kept::Key { text: title, length: end, style, measures: &measures, kind: Kind::Contents(look), more };
        if let Some(row) = self.kept.contents.get(&key) {
            return Ok(Some(row));
        }
        let row = set(self)?;
        if let Some(row) = &row {
            self.kept.contents.keep(&key, row.clone());
        }
        Ok(row)
    }
    fn keep(&mut self, key: kept::Key<'_>) -> Result<Paragraph> {
        if let Some(p) = self.kept.paragraphs.get(&key) {
            return Ok(p);
        }
        let kept::Key { text, length, style, measures, kind, .. } = key;
        let width = measures.widths.first().copied().unwrap_or_default();
        let p = match kind {
            Kind::Text | Kind::Rows | Kind::Contents(_) => self.text(text, length, style, measures),
            Kind::Cell(gap) => self.set_cell(text, length, style, width, gap),
            Kind::Legend(label) => self.set_legend(text, length, style, width, label),
            Kind::Strip(label) => self.set_strip_legend(text, length, style, width, label),
        }?;
        self.kept.paragraphs.keep(&key, p.clone());
        Ok(p)
    }
    /// Measure a parsed block at one width.
    pub fn paragraph(&mut self, b: &Block, style: &ParagraphStyle, width: f64) -> Result<Paragraph> {
        self.compose(b, style, &Measures::uniform(&width))
    }
    /// Measure a parsed block with individually specified line widths.
    pub fn compose(&mut self, b: &Block, style: &ParagraphStyle, measures: &Measures<'_>) -> Result<Paragraph> {
        if let crate::BlockKind::Math(tex) = &b.kind {
            let text = Text::display_math(tex, b.length.utf16, style.math.enabled);
            return self.text(&text, b.length.utf16, &style.equation(&crate::Setting::Null), measures);
        }
        self.text(&b.text, b.length.utf16, style, measures)
    }
    /// A short resource legend without hyphenation breaks at word and
    /// style boundaries. A long word can overhang the narrow picture.
    pub(crate) fn strip_legend(
        &mut self,
        text: &Text,
        length: usize,
        style: &ParagraphStyle,
        width: f64,
        label: Option<Label>,
    ) -> Result<Paragraph> {
        self.keep(kept::Key {
            text,
            length,
            style,
            measures: &Measures::uniform(&width),
            kind: Kind::Strip(label),
            more: [None; 2],
        })
    }
    fn set_strip_legend(
        &mut self,
        text: &Text,
        length: usize,
        style: &ParagraphStyle,
        width: f64,
        label: Option<Label>,
    ) -> Result<Paragraph> {
        if !style.writing.vertical() {
            return self.set_legend(text, length, style, width, label);
        }
        let measures = Measures::uniform(&width);
        self.setting(text, length, style, &measures, Setting::Strip { label })?
            .ok_or_else(|| Error::Layout("unconditional strip legend declined".into()))
    }
    pub(crate) fn legend(
        &mut self,
        text: &Text,
        length: usize,
        style: &ParagraphStyle,
        width: f64,
        label: Option<Label>,
    ) -> Result<Paragraph> {
        self.keep(kept::Key {
            text,
            length,
            style,
            measures: &Measures::uniform(&width),
            kind: Kind::Legend(label),
            more: [None; 2],
        })
    }
    fn set_legend(
        &mut self,
        text: &Text,
        length: usize,
        style: &ParagraphStyle,
        width: f64,
        label: Option<Label>,
    ) -> Result<Paragraph> {
        let measures = Measures::uniform(&width);
        if label.is_some() {
            // A generated label can be wider than a whole picture tier.
            // Keep normal hyphenation governed by the style. A last-resort
            // break at a protected space or syllable still has to fit.
            self.once(text, length, style, &measures, true, label)
        } else {
            // A description keeps the lines it first takes, with no
            // attempt to save a short last one.
            self.once(text, length, style, &measures, style.hyphenate, None)
        }
    }
    pub(crate) fn text(
        &mut self,
        text: &Text,
        length: usize,
        style: &ParagraphStyle,
        measures: &Measures<'_>,
    ) -> Result<Paragraph> {
        let natural = self.once(text, length, style, measures, true, None)?;
        if let Some(count) = style.fill
            && natural.lines.len() == 1
        {
            return self.spread(natural, count, (text, length), style, measures);
        }
        let Some(maximum) = style.tighten.filter(|_| !text.is_given()) else { return Ok(natural) };
        if !natural.runt || measures.looseness != 0 || natural.lines.len() < 2 {
            return Ok(natural);
        }
        let goal = shorten::Profile::target(&natural, style.max_space);
        let mut attempt = style.clone();
        let maximum = if mostly_joining(&text.value) { 0. } else { maximum };
        let mut rung = 0.0;
        let mut m = measures.clone();
        m.looseness = -1;
        let mut inputs = Prepared::of(text);
        loop {
            attempt.text.tracking = style.text.tracking - rung / 1000.0 * style.text.size;
            if let Some(cache) = &mut inputs {
                cache.turn(&attempt);
            }
            if let Some(mut candidate) =
                self.setting(text, length, &attempt, &m, Setting::Shorter(goal, inputs.as_mut()))?
            {
                candidate.tightened = Some(rung);
                return Ok(candidate);
            }
            if rung >= maximum {
                break;
            }
            rung = (rung + 5.0).min(maximum);
        }
        Ok(natural)
    }

    fn once(
        &mut self,
        text: &Text,
        length: usize,
        style: &ParagraphStyle,
        measures: &Measures<'_>,
        split_words: bool,
        label: Option<Label>,
    ) -> Result<Paragraph> {
        self.setting(text, length, style, measures, Setting::Normal { split_words, label })?
            .ok_or_else(|| Error::Layout("unconditional paragraph declined".into()))
    }

    fn setting(
        &mut self,
        text: &Text,
        length: usize,
        style: &ParagraphStyle,
        measures: &Measures<'_>,
        setting: Setting<'_>,
    ) -> Result<Option<Paragraph>> {
        let inline_label = matches!(setting, Setting::InlineLabel);
        let strip = matches!(setting, Setting::Strip { .. });
        let verse = matches!(setting, Setting::Verse);
        let mut unplaced = None;
        let mut trace = None;
        let mut objects = Objects::default();
        let (split_words, label, target, mut inputs) = match setting {
            Setting::Unplaced { capture, objects: supplied, traces } => {
                objects = supplied;
                trace = traces;
                unplaced = Some(capture);
                (true, None, None, None)
            }
            Setting::InlineLabel => (false, None, None, None),
            Setting::Verse => (true, None, None, None),
            Setting::Strip { label } => (label.is_some() || style.hyphenate, label, None, None),
            Setting::Normal { split_words, label } => (split_words, label, None, None),
            Setting::Shorter(goal, cache) => (true, None, Some(goal), cache),
        };
        if length > u32::MAX as usize || text.units() > u32::MAX as usize {
            return Err(Error::Limit("paragraph units"));
        }
        if [style.text.size, style.text.leading].iter().any(|n| crate::style::extent(*n) != Some(*n)) {
            return Err(Error::Layout("invalid font size or line height".into()));
        }
        let literal;
        let text = if !style.math.enabled && text.value.contains('\u{fffc}') {
            literal = text.literal_math();
            &literal
        } else {
            text
        };
        let projected = tabs::project(text, style);
        let text = projected.as_ref().unwrap_or(text);
        let mut aligned = false;
        let readings = ruby::prepare(self, text, style)?;
        let marks = ruby::prepare_kunten(self, text, style)?;
        let chips = self.chips(text, style, objects)?;
        let examples = self.examples(text, style)?;
        let mut stacks = faces::Stacks::default();
        stacks.requested.clone_from(&self.input.requested);
        let passages = annotations::Passages::read(text, style);
        let mut faces = Faces::new(&mut self.worker, style, &passages.named, &mut stacks)?;
        if strip {
            // The named snippet font supplies the alphabetic baseline
            // even when the centre probe uses its replacement glyph.
            faces.central_em = self.worker.fonts.family_center(faces.ids[0][0]);
        }
        let equations = equation::measure(
            text,
            style,
            measures.widths.first().copied().unwrap_or_default(),
            &faces,
            &mut self.worker,
        )?;
        let mut earlier = None;
        // Keep one logical string and source map even when the generated
        // counter is set on a separate line with its own alignment.
        let first =
            label.and_then(|(_, align)| align).map(|align| ParagraphStyle { align, hyphenate: false, ..style.clone() });
        let label = label.and_then(|(color, _)| text.spans.first().map(|s| (s.range.end, color)));
        let closes = style.justify_breaks && style.align == crate::Alignment::Justify;
        let short = std::cell::Cell::new(false);
        let mut compose = |segment: forced::Segment<'_>,
                           lines: &mut Vec<Arc<Line>>,
                           trial: shorten::Trial<'_>|
         -> Result<_> {
            let forced::Segment { raw, offset, last, start, looseness, given } = segment;
            let own = first.as_ref().filter(|_| offset == 0);
            let style = if let Some(own) = own {
                own
            } else if !last && style.runt.0 > 0. {
                earlier.get_or_insert_with(|| {
                    let mut intermediate = style.clone();
                    intermediate.runt.0 = 0.;
                    intermediate
                })
            } else {
                style
            };
            let split_words = split_words && own.is_none();
            let shifted;
            let mut widths = Widths::new(style, measures, start)?;
            if text.editing && raw.bytes().all(|c| c == b' ') {
                let height = style.text.leading;
                let baseline = height * if style.writing.vertical() { 0.5 } else { 0.8 };
                let mut blank = Line::spacer(style, 0., height, baseline);
                blank.measure = widths.sizes[0];
                blank.offset = widths.indents[0] + style.inset;
                blank.plain = offset..offset;
                let at = if offset == 0 {
                    0
                } else if offset == text.units() {
                    length
                } else {
                    text.original(offset).unwrap_or_default()
                };
                blank.source = at..at;
                lines.push(Arc::new(blank));
                return Ok((false, false));
            }
            let whole;
            let mut line = None;
            let style = if let Some(hyphen) = given {
                let last = offset + raw.utf16_len() >= text.units();
                (line, widths, whole) = given::whole(style, &widths, hyphen, last);
                &whole
            } else {
                style
            };
            widths.looseness = looseness;
            if start > 0 && !widths.avoid.is_empty() {
                shifted = widths
                    .avoid
                    .iter()
                    .filter_map(|&n| n.checked_sub(start as u32).filter(|&n| n > 0))
                    .collect::<Vec<_>>();
                widths.avoid = &shifted;
            }
            let prepared = inputs.as_deref_mut().is_some_and(|cache| cache.select(offset, &mut self.input));
            if !prepared {
                self.input.prepare(&mut self.languages, text, raw, offset, style, (&passages, false))?;
            }
            // The unplaced plain API also uses the formatted solver if
            // the dictionary found a cut. Reuse the prepared input and
            // only accept saved breaks in that solver's coordinates.
            if let Some(capture) = unplaced.as_deref()
                && self.input.standalone == Some(standalone::Kind::Plain)
                && (!self.input.whole_compounds && self.input.divided(style)
                    || standalone::formatted(
                        &mut self.worker,
                        &mut self.ink,
                        &Context { label, faces: &faces, input: &self.input, style, text, length },
                        &widths,
                    )?)
            {
                self.input.standalone = Some(standalone::Kind::Styled);
                self.rich.exchange_breaks(false, &capture.formatted_breaks, 0);
            }
            let plain = !(verse || text.is_given())
                && text.spans.len() == 1
                && text.spans[0].marks == Default::default()
                && matches!(text.spans[0].role, crate::Inline::Text);
            let a = readings.partition_point(|s| s.base.end <= offset);
            let stop = *self.input.map.last().unwrap() as usize;
            let annotated = readings.get(a).is_some_and(|s| s.base.start < stop)
                || !inline_label && passages.cells(text, offset..stop);
            let route = if annotated {
                cjk::Route::Cells
            } else if inline_label {
                // A chip shapes its own words as one label. Automatic
                // spacing applies at its edges in the outer paragraph.
                cjk::Route::Words
            } else {
                match cjk::route(raw, style, plain) {
                    cjk::Route::Mixed => {
                        let formatted = match self.input.standalone {
                            Some(kind) => kind != standalone::Kind::Plain,
                            None if style.text.tracking != 0. => true,
                            None => standalone::formatted(
                                &mut self.worker,
                                &mut self.ink,
                                &Context { label, faces: &faces, input: &self.input, style, text, length },
                                &widths,
                            )?,
                        };
                        if formatted { cjk::Route::Quoted } else { cjk::Route::Words }
                    }
                    other => other,
                }
            };
            if route == cjk::Route::Cells {
                // Cells keep the spacing of the grid in any face.
                self.input.clear_groups();
            }
            let wide_spaces = raw.contains('\u{3000}');
            self.input.hang_spaces = route == cjk::Route::Words
                && wide_spaces
                && plain
                && !style.writing.vertical()
                && self.input.plain_words(text, style);
            let fields = !annotated && !style.writing.vertical() && raw.contains('\t') && self.input.label.is_none();
            // Cells space a chip as they space its words, without the
            // least gap of its style.
            let cells = route == cjk::Route::Cells && !fields;
            self.input
                .set_chips(&chips, if cells { f64::INFINITY } else { faces.cell_space + style.text.word_spacing });
            self.input.set_equations(&equations, widths.at(0).0);
            objects.formulas(text, &mut self.input);
            self.input.set_code(&examples);
            if !prepared
                && (route == cjk::Route::Quoted
                    || (route == cjk::Route::Words
                        && style.writing.vertical()
                        && style.dashes
                        && raw.contains(['—', '–']))
                    || (wide_spaces && !self.input.hang_spaces && route == cjk::Route::Words))
            {
                cjk::quote_breaks(&mut self.input, style);
            }
            self.input.classify();
            let ctx = Context { label, faces: &faces, input: &self.input, style, text, length };
            if self.input.units.is_empty() {
                return Ok((false, false));
            }
            let first_line = lines.len();
            let words = matches!(route, cjk::Route::Words | cjk::Route::Quoted) && !fields;
            self.ink.close = match line {
                Some(line) => {
                    let justify = line.justify && !fields;
                    let given = Some(forced::Given { justify, ..line });
                    Some(forced::Close { given, ..Default::default() })
                }
                None => (closes && !last && words).then(forced::Close::default),
            };
            if let Some(t) = trace.as_deref() {
                t.begin(offset, &mut self.rich);
            }
            let result = if fields {
                aligned = true;
                None
            } else if route == cjk::Route::Cells {
                cjk::set(
                    &mut self.worker,
                    &mut self.cjk,
                    &mut self.direction,
                    &mut self.languages,
                    &mut self.ink,
                    &ctx,
                    &widths,
                    &readings,
                    &marks,
                    lines,
                    unplaced.as_deref_mut(),
                )?
            } else {
                let trial =
                    if let Some(output) = unplaced.as_deref_mut().filter(|o| o.direct && !style.writing.vertical()) {
                        shorten::Trial::Unplaced(output)
                    } else {
                        trial
                    };
                rich::set(&mut self.worker, &mut self.rich, &mut self.ink, &ctx, &widths, lines, trial)?
            };
            if let Some(t) = trace.as_deref_mut() {
                t.record(offset, if result.is_some() && words { &self.rich.out_breaks } else { &[] });
            }
            let status = if let Some(short) = result {
                (last && short, false)
            } else {
                // A failed optimal trial may already have populated its
                // break buffer. It cannot describe the fallback lines.
                if style.optimal
                    && words
                    && trace.is_none()
                    && !text.is_given()
                    && let Some(output) = unplaced.as_deref_mut()
                {
                    self.rich.out_breaks.clear();
                    output.retry = true;
                    return Ok((false, false));
                }
                let set = if fields { tabs::set } else { general::set };
                let (short, emergency) = set(
                    &mut self.worker,
                    general::Segmentation {
                        rich: &mut self.rich,
                        lang: &mut self.languages,
                        direction: &mut self.direction,
                    },
                    &mut self.ink,
                    &ctx,
                    &widths,
                    lines,
                    split_words,
                )?;
                (last && short, emergency)
            };
            if given == Some(true) {
                for line in lines[first_line..].iter_mut().filter(|l| l.inserted_hyphen) {
                    Arc::make_mut(line).given_hyphen = true;
                }
            }
            short.set(self.ink.close.take().is_some_and(|c| c.short));
            Ok(status)
        };
        let kept = text.kept_lines();
        let set = if !kept.is_empty() {
            Some(given::set(&text.value, &kept, measures.looseness, |piece, lines| {
                compose(piece, lines, shorten::Trial::Paint)
            })?)
        } else {
            shorten::set(&text.value, measures.looseness, target, |piece, lines, trial| {
                if piece.last || !closes {
                    return compose(piece, lines, trial);
                }
                forced::close(piece, lines, |piece, lines| {
                    Ok((compose(piece, lines, shorten::Trial::Paint)?, short.replace(false)))
                })
            })?
        };
        let Some(forced::Outcome { mut lines, runt, emergency }) = set else { return Ok(None) };
        if text.editing {
            typed_spaces(&mut lines, text, length, faces.cell_space);
        }
        if aligned {
            self.leaders(&mut lines, style)?;
        }
        let depth = lines.iter().map(|l: &Arc<Line>| l.height).sum();
        Ok(Some(Paragraph {
            opening: None,
            lines: lines.into(),
            depth,
            substituted: faces.substituted,
            emergency,
            runt,
            tightened: None,
        }))
    }
}
