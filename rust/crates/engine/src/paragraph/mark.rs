//! An unwrapped label keeps edge spaces. Resolve its bidi levels before
//! measuring. A directional run break inside a word does not reset the
//! script of a neutral suffix such as the period in a Latin abbreviation.
use super::{
    Composer, Context, Faces, Line,
    annotations::Passages,
    faces,
    ink::{self, LineSpec, Piece},
    kept::{Key, Kind},
};
use crate::utf16::Utf16 as _;
use crate::{ParagraphStyle, Result, markup::Text};
use postext_measure::rich::tokenize::is_breaking_space_u16;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Measure {
    Word,
    Literal,
    Design,
}
/// A wrapped design moves whole words before it divides a word.
/// Group directional and font fragments back into authored words.
/// Keeping the first run of spaces matters on an indented label.
/// A word that cannot fit on an empty row needs the paragraph
/// breaker's dictionaries and grapheme-level emergency handling.
fn whole_words(pieces: &[Piece], width: f64, rows: &mut Vec<std::ops::Range<usize>>) {
    let (mut begin, mut current, mut used) = (0, 0, 0.);
    while current < pieces.len() {
        let start = pieces[current].units.start;
        let space = pieces[current].space;
        let mut advance = 0.;
        while current < pieces.len() && pieces[current].space == space {
            advance += pieces[current].width;
            current += 1;
        }
        if !space && advance > width {
            rows.clear();
            return;
        }
        if used + advance > width && start > begin {
            rows.push(begin..start);
            begin = if space { pieces[current - 1].units.end } else { start };
            used = if space { 0. } else { advance };
        } else {
            used += advance;
        }
    }
    if let Some(last) = pieces.last() {
        rows.push(begin..last.units.end);
    }
}

/// A design text parts at its spaces: the hyphen, dash or slash inside a
/// word is no place to break it.
fn dashed(units: &[u16], at: usize) -> bool {
    let before = at.checked_sub(1).and_then(|i| units.get(i));
    before.is_some_and(|&u| matches!(u, 0x2d | 0x2f | 0x2010 | 0x2012..=0x2014))
}

/// A marker down a column or a word on a tab is a run of cells, not a line
/// of text: every mark keeps its whole cell, wherever it stands in the run,
/// and no space parts the scripts.
pub(crate) fn uncompressed(style: &ParagraphStyle) -> ParagraphStyle {
    let mut style = style.clone();
    let cjk = Arc::make_mut(&mut style.cjk);
    if !cjk.is_object() {
        *cjk = serde_json::json!({});
    }
    cjk["punctuationWidth"] = "fullwidth".into();
    cjk["compressAdjacent"] = false.into();
    cjk["trimLineStart"] = false.into();
    cjk["hangingPunctuation"] = "none".into();
    cjk["paragraphStartBracket"] = "none".into();
    cjk["spaceAfterQuestion"] = false.into();
    cjk["latinSpacing"] = serde_json::json!({ "value": 0, "unit": "em" });
    style
}

/// Marks already set. The items of a book repeat a few of them.
#[derive(Default)]
pub(super) struct Marks(std::collections::HashMap<(Box<str>, u64), Vec<Setting>>);

/// A style and what the mark gives in it.
type Setting = (ParagraphStyle, Option<Arc<Line>>);

impl Marks {
    /// Different labels kept before the store is emptied.
    const LIMIT: usize = 1024;

    fn get(&self, key: &(Box<str>, u64), style: &ParagraphStyle) -> Option<Option<Arc<Line>>> {
        self.0.get(key)?.iter().find(|(s, _)| s == style).map(|(_, line)| line.clone())
    }
    fn keep(&mut self, key: (Box<str>, u64), style: &ParagraphStyle, line: Option<Arc<Line>>) {
        if self.0.len() >= Self::LIMIT {
            self.0.clear();
        }
        let looks = self.0.entry(key).or_default();
        if looks.len() >= 16 {
            looks.clear();
        }
        looks.push((style.clone(), line));
    }
}

impl Composer {
    /// Label runs split at word separators and direction changes.
    /// Sum the font advances before scaling each run to pixels.
    pub(crate) fn design_mark(
        &mut self,
        text: &Text,
        style: &ParagraphStyle,
        width: f64,
        rows: Option<&mut Vec<std::ops::Range<usize>>>,
    ) -> Result<Option<Arc<Line>>> {
        // Asking for the rows can change how the line is set.
        let wanted = rows.is_some();
        let kind = if wanted { Kind::Rows } else { Kind::Text };
        let key = Key {
            text,
            length: text.units(),
            style,
            measures: &super::Measures::uniform(&width),
            kind,
            more: [None; 2],
        };
        let (line, breaks) = match self.kept.rows.get(&key) {
            Some(set) => set,
            None => {
                let mut breaks = vec![];
                let line = self.measured_mark(text, style, width, Measure::Design, wanted.then_some(&mut breaks))?;
                self.kept.rows.keep(&key, (line.clone(), breaks.clone()));
                (line, breaks)
            }
        };
        if let Some(rows) = rows {
            *rows = breaks;
        }
        Ok(line)
    }
    /// Where a hyphen can divide a word: its bytes before and after each
    /// point. Without `ruled`, only as the dictionary says, and without
    /// `typed`, the soft hyphens of the word itself are left out.
    pub(crate) fn syllables(
        &mut self,
        word: &str,
        style: &ParagraphStyle,
        (ruled, typed): (bool, bool),
    ) -> Result<Vec<(usize, usize)>> {
        let plain;
        let rules = if ruled {
            &style.rules
        } else {
            plain = style.rules.limits();
            &plain
        };
        let clean = if typed { word.to_owned() } else { word.replace('\u{ad}', "") };
        let divided = self.languages.hyphenate(&clean, &style.dictionary, rules)?;
        let mut points = vec![];
        let mut at = 0;
        for c in divided.chars() {
            while !typed && word[at..].starts_with('\u{ad}') {
                at += 2;
            }
            if word[at..].starts_with(c) {
                at += c.len_utf8();
                if c == '\u{ad}' && super::input::divides(word[..at - 2].chars().next_back(), word[at..].chars()) {
                    points.push((at - 2, at));
                }
            } else if c == '\u{ad}' {
                points.push((at, at));
            }
        }
        Ok(points)
    }
    /// Where words end that no space parts, as in Thai: bytes of `text`.
    pub(crate) fn listed_words(&mut self, text: &str) -> Result<Vec<usize>> {
        if !text.encode_utf16().any(super::input::word_list) {
            return Ok(vec![]);
        }
        let breaks = self.languages.word_breaks(text)?;
        let clusters: Vec<_> = text.grapheme_indices(true).map(|(at, _)| at).collect();
        let bytes = breaks.iter().filter_map(|b| crate::source::byte_of(text, b.utf16));
        Ok(bytes.filter(|at| clusters.binary_search(at).is_ok()).collect())
    }
    /// The word space of the running text.
    pub(crate) fn word_space(&mut self, style: &ParagraphStyle) -> Result<f64> {
        let mut stacks = super::faces::Stacks::default();
        Ok(super::faces::Faces::new(&mut self.worker, style, &[], &mut stacks)?.space)
    }

    pub(crate) fn mark(&mut self, raw: &str, style: &ParagraphStyle, width: f64) -> Result<Option<Arc<Line>>> {
        let key = (Box::from(raw), width.to_bits());
        if let Some(line) = self.marks.get(&key, style) {
            return Ok(line);
        }
        let line = self.shaped_mark(raw, style, width, false)?;
        self.marks.keep(key, style, line.clone());
        Ok(line)
    }

    /// Keep a code word's leading and trailing spaces with the word.
    /// Interior spaces have already been separated by the code breaker.
    pub(super) fn shaped_mark(
        &mut self,
        raw: &str,
        style: &ParagraphStyle,
        width: f64,
        literal: bool,
    ) -> Result<Option<Arc<Line>>> {
        self.measured_mark(
            &Text::plain(raw, 0),
            style,
            width,
            if literal { Measure::Literal } else { Measure::Word },
            None,
        )
    }
    fn measured_mark(
        &mut self,
        text: &Text,
        style: &ParagraphStyle,
        width: f64,
        measure: Measure,
        rows: Option<&mut Vec<std::ops::Range<usize>>>,
    ) -> Result<Option<Arc<Line>>> {
        let raw = text.value.as_ref();
        let literal = measure == Measure::Literal;
        if raw.is_empty() {
            return Ok(None);
        }
        // Vertical composition has its own rotation, compression and
        // combined-number policy. Hard breaks still delimit paragraphs.
        // A design label in Chinese or Japanese closes its punctuation as
        // the text does, on one line however long it is.
        let cells = measure == Measure::Design
            && rows.is_none()
            && super::cjk::route(raw, style, true) == super::cjk::Route::Cells;
        // Inline chips need the paragraph shaper for their label, frame
        // and margins. The design fits the resulting row as a whole.
        let chips = measure == Measure::Design && raw.contains('\u{e1a0}');
        let width = if cells { width.max((raw.len() + 1) as f64 * style.text.size * 3.) } else { width };
        if chips
            || cells
            || style.writing.vertical()
            || raw.contains(['\n', '\u{2028}', '\u{2029}'])
            || style.small_caps
        {
            let plain;
            let style = if measure == Measure::Word && style.writing.vertical() {
                plain = uncompressed(style);
                &plain
            } else {
                style
            };
            let measures = super::Measures::uniform(&width);
            let words = raw.trim_end_matches(' ');
            if words.len() == raw.len() || words.is_empty() || measure != Measure::Word || !style.writing.vertical() {
                return Ok(self.text(text, text.units(), style, &measures)?.lines.first().cloned());
            }
            // A line leaves out the blanks at its end. Those of a mark part it
            // from the words after it.
            let held = Text::plain(&format!("{words}{}", "\u{a0}".repeat(raw.len() - words.len())), 0);
            return Ok(self.text(&held, held.units(), style, &measures)?.lines.first().cloned());
        }
        let mut stacks = faces::Stacks::default();
        let passages = Passages::unmarked(text, style);
        let faces = Faces::new(&mut self.worker, style, &passages.named, &mut stacks)?;
        self.input.prepare(&mut self.languages, text, raw, 0, style, (&passages, literal))?;
        if self.input.units.is_empty() {
            return Ok(None);
        }
        let ctx = Context { label: None, faces: &faces, input: &self.input, style, text, length: text.units() };
        let levels = self.direction.prepare(&ctx).map(|p| p.whole(self.input.units.len()));
        let mut pieces: Vec<Piece> = Vec::new();
        let projected;
        let display = if self.input.hidden.is_empty() {
            raw
        } else {
            projected = String::from_utf16(&self.input.units).map_err(|_| crate::Error::InvalidPosition)?;
            &projected
        };
        let mut at = 0;
        let mut script = 0;
        let mut spans = self.input.spans.iter().peekable();
        let mut slot = 0;
        for g in display.graphemes(true) {
            let end = at + g.utf16_len();
            let space = measure != Measure::Literal && is_breaking_space_u16(self.input.units[at]);
            let level = levels.map_or(0, |v| v[at]);
            if space {
                script = 0;
            }
            while let Some(span) = spans.next_if(|s| s.start as usize <= at) {
                slot = usize::from(span.font_slot);
            }
            if let Some(last) = pieces.last_mut()
                && last.slot == slot
                && last.level == level
                && !space
                && !last.space
            {
                last.units.end = end;
            } else {
                // A design sets each stretch of one direction by itself: a
                // sign after a Latin word does not take the shape for it.
                let turns = measure == Measure::Design && pieces.last().is_some_and(|last| last.level != level);
                let mut piece = Piece::new(at..end, slot, level, space, 0.);
                piece.context_script = if turns { 0 } else { script };
                pieces.push(piece);
            }
            let tag = ink::script(g);
            if tag != 0 {
                script = tag;
            }
            at = end;
        }
        if measure == Measure::Design && ink::latin_line(style, raw) {
            // Numbers and signs have the room of the shapes that are painted.
            for p in pieces.iter_mut().filter(|p| !p.space && p.context_script == 0) {
                p.context_script = u32::from_be_bytes(*b"Latn");
            }
        }
        let mut natural = 0.;
        for p in &mut pieces {
            p.width = if measure == Measure::Design {
                self.ink.design_advance(&mut self.worker, &ctx, p)?
            } else {
                self.ink.measure(&mut self.worker, &ctx, p)?
            };
            natural += p.width;
        }
        if natural > width
            && let Some(rows) = rows
            && !super::cjk::design_cells(raw, style.writing.vertical())
            && ctx.input.hidden.is_empty()
            && !ctx.input.breaks.iter().any(|b| b.bare && !dashed(&ctx.input.units, b.at as usize))
            && ctx.input.units.len() == text.units()
        {
            whole_words(&pieces, width, rows);
        }
        let spec = LineSpec {
            pieces: &pieces,
            width,
            indent: 0.,
            natural,
            ratio: None,
            tracking: 0.,
            hyphenated: false,
            hard: false,
            last: true,
        };
        self.ink.line(&mut self.worker, &ctx, spec).map(Some)
    }

    // Reuse the same shaped leader for contents rows and body tabs.
    // A leader cannot itself open another field or paragraph.
    pub(crate) fn fit_leader(
        &mut self,
        pattern: &str,
        style: &ParagraphStyle,
        room: f64,
        trim: bool,
    ) -> Result<Option<Arc<Line>>> {
        if pattern.is_empty()
            || pattern.contains(['\t', '\n', '\r', '\u{2028}', '\u{2029}'])
            || room <= 0.
            || style.text.size <= crate::style::UNSEEN
        {
            return Ok(None);
        }
        let size = (room * 2.).clamp(1., 1e8);
        let Some(one) = self.mark(pattern, style, size)? else { return Ok(None) };
        if one.natural <= 0. {
            return Ok(None);
        }
        let n = (room / one.natural).floor() as usize;
        if n < 3 {
            return Ok(None);
        }
        if n.saturating_mul(pattern.len()) > 65536 {
            return Err(crate::Error::Limit("leader length"));
        }
        // A font may kern the unit against itself. Check the shaped run
        // and narrow the count if its advance exceeds the available space.
        let mut lo = 3;
        let mut hi = n;
        let mut best = None;
        let mut count = n;
        while lo <= hi {
            let Some(line) = self.mark(&pattern.repeat(count), style, size)? else { break };
            if line.natural <= room + 0.01 {
                best = Some(line);
                lo = count + 1;
            } else {
                hi = count - 1;
            }
            count = (lo + hi).div_ceil(2);
        }
        if trim && let Some(line) = best.as_ref() {
            let text = line.text.trim_end();
            if text.len() != line.text.len() {
                return self.mark(text, style, size);
            }
        }
        Ok(best)
    }
}
