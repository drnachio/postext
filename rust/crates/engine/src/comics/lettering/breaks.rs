//! Candidate boundaries in the prepared balloon. The final choice
//! depends on the available width of each band of its contour.
use super::{LetterText, penalty, prepare::east};
use crate::language::CjkWords;
pub use postext_measure::cjk::classes::CjkLineBreakLevel;
use postext_measure::{
    cjk::classes::{cjk_break_allowed, cjk_class_of, is_cjk_code_point, is_cjk_grapheme, is_label_end_prohibited},
    rich::tokenize::is_breaking_space_u16,
};
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
use unicode_segmentation::UnicodeSegmentation;

/// Penalty and positions of a legal line ending. All offsets are
/// UTF-16 boundaries into the prepared string, in logical order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BreakPoint {
    /// Position just past the last printed unit.
    pub end: usize,
    /// First unit of the next line, after a space or newline if any.
    pub next: usize,
    /// Added cost in the lettering fit. Negative values favor a cut.
    pub penalty: f64,
    /// A newline or the end of the string.
    pub forced: bool,
    /// A Chinese word interior or an inferred unknown compound.
    pub in_word: bool,
}

impl BreakPoint {
    fn forced(end: usize, next: usize) -> Self {
        Self { end, next, forced: true, in_word: false, penalty: 0.0 }
    }
}

/// Line-breaking rules for one lettering trial. Classification is
/// explicit so two sessions can use different policies concurrently.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BreakPolicy {
    /// Kinsoku rules shared with ordinary paragraphs.
    pub level: CjkLineBreakLevel,
    /// Apply Japanese phrase and particle penalties.
    pub japanese: bool,
    /// Use the embedded CJK word lexicon. Disable only for the
    /// compatibility path for older hosts without word segmentation.
    pub word_hints: bool,
    /// Treat enclosed alphanumerics as labels in East Asian text.
    pub enclosed_as_cjk: bool,
}

impl Default for BreakPolicy {
    fn default() -> Self {
        Self { level: CjkLineBreakLevel::Gb, japanese: false, word_hints: true, enclosed_as_cjk: true }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hint {
    Boundary,
    Interior,
    Unknown,
}

/// Word segmentation buffers and per-position hints reused across
/// balloons. There is no global locale or mutable shared state.
#[derive(Default)]
pub struct Breaker {
    words: CjkWords,
    hints: Vec<Hint>,
}

fn breaking(c: char) -> bool {
    c.len_utf16() == 1 && is_breaking_space_u16(c as u16)
}

fn protected(p: &LetterText, unit: usize) -> bool {
    let Some(a) = p.marks(unit - 1) else { return false };
    if a.orientation.is_none() && !a.ruby.as_ref().is_some_and(|r| r.group) {
        return false;
    }
    let Some(b) = p.marks(unit) else { return false };
    a.orientation.is_some() && a.orientation == b.orientation
        || matches!((&a.ruby,&b.ruby),(Some(left),Some(right)) if left.group && left.id==right.id)
}

// The paragraph join check sees the last grapheme in up to four
// UTF-16 units. Inspect the tail only for complex endings.
fn previous(left: &str, ch: char) -> char {
    if ch < '\u{300}' || matches!(ch, '\u{4e00}'..='\u{9fff}') {
        return ch;
    }
    if !matches!(ch,'\u{1100}'..='\u{11ff}'|'\u{200c}'|'\u{200d}'|'\u{d7b0}'..='\u{d7ff}'|'\u{1f3fb}'..='\u{1f3ff}'|'\u{ff9e}'|'\u{ff9f}')
        && ch.general_category_group() != GeneralCategoryGroup::Mark
    {
        return ch;
    }
    let mut at = left.len();
    let mut n = 0;
    for (i, c) in left.char_indices().rev() {
        n += c.len_utf16();
        if n > 4 {
            break;
        }
        at = i;
    }
    left[at..].graphemes(true).next_back().and_then(|s| s.chars().next()).unwrap_or(ch)
}

fn cjk_join(left: &str, a: char, b: char, policy: BreakPolicy) -> bool {
    if b < '\u{1100}' && a < '\u{300}' {
        return false;
    }
    let a = previous(left, a) as u32;
    let b = b as u32;
    let enclosed = policy.enclosed_as_cjk;
    if !(is_cjk_code_point(a, false) || is_cjk_code_point(b, false))
        || is_label_end_prohibited(Some(a), policy.level, enclosed)
    {
        return false;
    }
    cjk_break_allowed(
        cjk_class_of(a, enclosed),
        is_cjk_grapheme(a, enclosed),
        cjk_class_of(b, enclosed),
        is_cjk_grapheme(b, enclosed),
        policy.level,
        Some(a),
        Some(b),
    )
}

fn binds(left: &str, right: char) -> bool {
    matches!(right, '!' | '?' | ';' | ':' | '»' | '›' | ')' | ']' | '}' | '%' | '…' | '؟')
        || left.ends_with(['«', '‹', '(', '[', '{', '¿', '¡'])
}

impl Breaker {
    fn hint_words(&mut self, p: &LetterText, policy: BreakPolicy) {
        self.hints.clear();
        let value = p.text();
        if !policy.word_hints || !value.chars().any(east) {
            return;
        }
        self.hints.resize(p.sources().len(), Hint::Boundary);
        let mut last_single = false;
        let mut start = crate::Offset::ZERO;
        for segment in self.words.segment(value) {
            let end = segment.end;
            let run = &value[start.utf8..end.utf8];
            let single = !policy.japanese
                && end.utf16 - start.utf16 == 1
                && run.chars().next().is_some_and(penalty::content_ideograph);
            if single && last_single {
                self.hints[start.utf16] = Hint::Unknown;
            }
            last_single = single;
            // The scan below visits only scalar boundaries, so no
            // interior mark can authorize a cut within a surrogate pair.
            if segment.word && run.chars().any(east) && end.utf16 > start.utf16 + 1 {
                self.hints[start.utf16 + 1..end.utf16].fill(Hint::Interior);
            }
            start = end;
        }
    }

    /// Return all legal breaks, including a forced end for empty text.
    pub fn breaks(&mut self, p: &LetterText, policy: BreakPolicy) -> Vec<BreakPoint> {
        let mut out = Vec::new();
        self.breaks_into(p, policy, &mut out);
        out
    }

    /// Replace the candidates in a caller-owned buffer. A forced
    /// newline is never discarded for being inside an oriented run.
    pub fn breaks_into(&mut self, p: &LetterText, policy: BreakPolicy, out: &mut Vec<BreakPoint>) {
        out.clear();
        self.hint_words(p, policy);
        let value = p.text();
        let chinese =
            !policy.japanese && !self.hints.is_empty() && !value.chars().any(|c| matches!(c, '\u{3040}'..='\u{30ff}'));
        let mut chars = value.char_indices().peekable();
        let mut unit = 0;
        while let Some((pos, ch)) = chars.next() {
            let start = unit;
            unit += ch.len_utf16();
            if ch == '\n' {
                out.push(BreakPoint::forced(start, unit));
                continue;
            }
            if breaking(ch) {
                while chars.next_if(|&(_, c)| c != '\n' && breaking(c)).is_some() {
                    unit += 1;
                }
                if start > 0
                    && let Some(&(_, next)) = chars.peek()
                    && next != '\n'
                    && !binds(&value[..pos], next)
                    && !protected(p, start)
                {
                    out.push(BreakPoint {
                        end: start,
                        next: unit,
                        penalty: penalty::gap(&value[..pos]),
                        forced: false,
                        in_word: false,
                    });
                }
                continue;
            }
            let Some(&(end, next)) = chars.peek() else {
                break;
            };
            if breaking(next) || protected(p, unit) {
                continue;
            }
            let before = || value[..pos].chars().next_back();
            let (penalty, in_word) = if cjk_join(&value[..end], ch, next, policy) {
                let hint = self.hints.get(unit).copied().unwrap_or(Hint::Boundary);
                let extra = match hint {
                    Hint::Interior if policy.japanese => 3.0,
                    Hint::Interior => 6.0,
                    Hint::Unknown => 4.0,
                    Hint::Boundary => 0.0,
                };
                (penalty::cjk(ch, next, policy.japanese, before()) + extra, chinese && hint != Hint::Boundary)
            } else if let Some(cost) = penalty::latin(ch, next, before()) {
                (cost, false)
            } else {
                continue;
            };
            out.push(BreakPoint { end: unit, next: unit, penalty, in_word, forced: false });
        }
        out.push(BreakPoint::forced(unit, unit));
    }
}

impl LetterText {
    /// Candidate line endings in logical order. For repeated layout
    /// use [Breaker] to reuse lexical scratch buffers.
    pub fn break_points(&self, policy: BreakPolicy) -> Vec<BreakPoint> {
        Breaker::default().breaks(self, policy)
    }
}
