//! Dialogue line selection. Actual widths are supplied by the face and
//! writing-mode specific measurer. Changing an aspect does not change
//! the advances used by this search.
mod ratio;
mod solve;
mod table;
use super::{BreakPoint, Style};
use crate::{CancellationToken, Error, Result};
use solve::{Group, Scratch, generate, rescore};
use std::{ops::Range, sync::Arc};
use table::Table;

/// Metrics shared by all aspect trials for a single prepared utterance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineSettings {
    /// Size of an em in pixels.
    pub em: f64,
    /// Distance between baselines in pixels.
    pub pitch: f64,
    /// Advance down each column, with columns running right to left.
    pub vertical: bool,
    /// Apply the full Japanese break penalty. Other scripts use half.
    pub japanese: bool,
    /// Nominal number of characters per vertical column.
    pub max_column_chars: usize,
}

impl LineSettings {
    /// Take the em, pitch and column bound from a resolved style.
    pub fn from_style(style: &Style, locale: &str, vertical: bool) -> Self {
        Self {
            em: style.size,
            pitch: style.size * style.line_height,
            vertical,
            japanese: locale.trim().split(['-', '_']).next().is_some_and(|s| s.eq_ignore_ascii_case("ja")),
            max_column_chars: style.max_column_chars,
        }
    }

    /// Typical ratio of the longest line to the cross-axis extent.
    pub fn default_aspect(self) -> f64 {
        if self.vertical { 1.3 } else { 1.8 }
    }

    fn limit(self, maximum: Option<f64>) -> Result<f64> {
        if maximum.is_some_and(|v| !v.is_finite()) {
            return Err(Error::Layout("non-finite balloon length".into()));
        }
        let own = if self.vertical { self.max_column_chars as f64 * self.em + 0.01 } else { f64::INFINITY };
        Ok(maximum.filter(|&m| m > 0.).map_or(own, |m| own.min(m.max(1.01 * self.em))))
    }

    fn weight(self) -> f64 {
        if self.japanese { 1. } else { 0.5 }
    }
}

/// A line or vertical column in the prepared text. See
/// [`super::LetterText::sources`] for the mapping back to authored text.
#[derive(Clone, Debug, PartialEq)]
pub struct RankedLine {
    /// Half-open UTF-16 range, excluding trailing space and hard breaks.
    pub units: Range<usize>,
    /// Advance on the writing axis in document pixels.
    pub width: f64,
    /// Zero-based index of the selected [`BreakPoint`].
    pub boundary: usize,
    /// Penalty for stranding a symbol or a single CJK character.
    pub lone_penalty: f64,
}

/// One distinct line arrangement, with its fitted shape and penalties.
#[derive(Clone, Debug, PartialEq)]
pub struct LineChoice {
    /// Logical order. Cloning a choice shares all its lines.
    pub lines: Arc<[RankedLine]>,
    /// Combined shape, line quality and break cost. Lower is preferred.
    pub score: f64,
    /// Longest line advance divided by the cross-axis extent.
    pub aspect: f64,
    /// Weighted break and lone-line penalties only.
    pub break_cost: f64,
    /// Selected internal boundaries that split a word.
    pub word_cuts: usize,
}

struct Variants {
    limit: f64,
    groups: Vec<Group>,
}

/// One dialogue search with a scoped measurement cache. The supplied
/// callback receives ranges in UTF-16 in the prepared text. Keep the
/// font, tracking, script, direction and writing mode fixed for its
/// entire lifetime. Construct a new search after a text or face change.
///
/// The input is bounded to 4 MiB and 4,096 breaks. Legal intervals,
/// ending at or before the next hard break, are limited to 2^20.
/// Each uncached length allows up to 2^25 candidate transitions.
/// Four sets of line alternatives can be retained across length trials.
pub struct LineSearch<'a, M> {
    table: Table<'a, M>,
    settings: LineSettings,
    sets: Vec<Variants>,
    scratch: Scratch,
    ranked: Vec<LineChoice>,
}

fn check(cancel: Option<&CancellationToken>) -> Result<()> {
    if let Some(token) = cancel {
        token.check()?
    }
    Ok(())
}

/// Source of substring advances for a prepared lettering run. The
/// cache calls this only for ranges it has not previously measured.
pub trait LineMeasure {
    /// Width or vertical advance in document pixels for UTF-16 units.
    fn advance(&mut self, units: Range<usize>) -> Result<f64>;
}
impl<F: FnMut(Range<usize>) -> Result<f64>> LineMeasure for F {
    fn advance(&mut self, units: Range<usize>) -> Result<f64> {
        self(units)
    }
}

impl<'a, M: FnMut(Range<usize>) -> Result<f64>> LineSearch<'a, M> {
    /// Validate the cut sequence. No face measurement occurs until the
    /// first ranking. Supply the final forced boundary even for one line.
    pub fn new(text: &str, points: &'a [BreakPoint], settings: LineSettings, measure: M) -> Result<Self> {
        Self::with_measure(text, points, settings, measure)
    }
}

impl<'a, M: LineMeasure> LineSearch<'a, M> {
    pub(super) fn parts(&mut self) -> (&mut M, &[LineChoice]) {
        (&mut self.table.measure, &self.ranked)
    }

    /// Construct a search with a typed provider. For closures, use
    /// [Self::new] to infer the range type.
    pub fn with_measure(text: &str, points: &'a [BreakPoint], settings: LineSettings, measure: M) -> Result<Self> {
        let s = settings;
        if !s.em.is_finite()
            || !s.pitch.is_finite()
            || s.em <= 0.
            || s.pitch <= 0.
            || (s.vertical && (s.max_column_chars == 0 || !(s.em * s.max_column_chars as f64).is_finite()))
        {
            return Err(Error::Layout("invalid dialogue metrics".into()));
        }
        Ok(Self {
            table: Table::new(text, points, measure)?,
            settings,
            sets: Vec::new(),
            scratch: Scratch::default(),
            ranked: Vec::new(),
        })
    }

    /// Score distinct arrangements for the preferred aspect and optional
    /// maximum length in pixels. Reuses all earlier substring advances.
    /// A zero-width utterance has no fitted alternatives.
    pub fn rank(&mut self, aspect: f64, maximum: Option<f64>) -> Result<&[LineChoice]> {
        self.search(aspect, maximum, None)
    }

    /// Like [`Self::rank`] with cooperative cancellation between trials.
    pub fn rank_with(
        &mut self,
        aspect: f64,
        maximum: Option<f64>,
        cancel: &CancellationToken,
    ) -> Result<&[LineChoice]> {
        self.search(aspect, maximum, Some(cancel))
    }

    /// Take the most recent successful ranking without cloning any lines.
    pub fn into_ranked(self) -> Vec<LineChoice> {
        self.ranked
    }

    fn search(
        &mut self,
        aspect: f64,
        maximum: Option<f64>,
        cancel: Option<&CancellationToken>,
    ) -> Result<&[LineChoice]> {
        check(cancel)?;
        if !aspect.is_finite() || aspect <= 0. {
            return Err(Error::Layout("invalid dialogue aspect".into()));
        }
        let limit = self.settings.limit(maximum)?;
        let index = if let Some(i) = self.sets.iter().position(|v| v.limit == limit) {
            i
        } else {
            let groups = generate(&mut self.table, self.settings, &mut self.scratch, limit, cancel)?;
            check(cancel)?;
            if self.sets.len() == 4 {
                self.sets.remove(0);
            }
            self.sets.push(Variants { limit, groups });
            self.sets.len() - 1
        };
        let groups = &self.sets[index].groups;
        rescore(&mut self.ranked, groups, self.settings, self.table.cjk, aspect, limit)?;
        Ok(&self.ranked)
    }
}
