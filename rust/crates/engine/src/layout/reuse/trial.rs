//! A paragraph set with a line more or a line fewer, to fill a column.
use crate::{
    CancellationToken, Composer, Line, Measures, Paragraph, ParagraphStyle, Result, Statistics, Styles,
    layout::opening,
    markup::Text,
    paragraph::{Prepared, mostly_joining},
};
use std::sync::Arc;

/// The paragraph to set again, as it stands.
pub(in crate::layout) struct Tried<'a> {
    pub text: &'a Text,
    pub units: usize,
    pub style: &'a ParagraphStyle,
    pub paragraph: &'a Paragraph,
    pub opening: Option<&'a opening::Rule>,
}

/// What a paragraph may take to have the lines asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::layout) struct Limits {
    /// Largest tracking, in thousandths of an em.
    pub tracking: f64,
    /// The loosest line, by its word spaces.
    widest: f64,
    /// How many lines may be too loose to be justified, when they do not
    /// count as loose ones.
    ragged: Option<usize>,
}

impl Limits {
    pub fn new(styles: &Styles, text: &Text, style: &ParagraphStyle, paragraph: &Paragraph) -> Self {
        let settings = &styles.settings["headings"]["balancing"];
        let tracking = if settings["trackParagraphs"] == false || mostly_joining(&text.value) {
            0.
        } else {
            settings["maxTracking"].as_f64().unwrap_or(10.).clamp(0., 100.)
        };
        // With short columns to fill, no line may be looser than the
        // loosest that the paragraph already has, and no more lines than
        // now may give up their justification.
        let (widest, ragged) = if settings["fillShortColumns"] == true {
            let (loosest, ragged) = profile(&paragraph.lines);
            (loosest.max(style.max_space), Some(ragged))
        } else {
            (style.max_space, None)
        };
        Self { tracking, widest: widest + 1e-9, ragged }
    }

    fn allow(&self, lines: &[Arc<Line>]) -> bool {
        // A line past the CJK spacing limit can have no word spaces
        // at all. The word-spacing test alone admits it.
        if lines.iter().any(|l| l.overfull || l.cjk_loose) {
            return false;
        }
        match self.ragged {
            Some(most) => {
                let (loosest, ragged) = profile(lines);
                loosest <= self.widest && ragged <= most
            }
            None => lines.iter().all(|l| l.last || l.required_space_ratio().is_none_or(|r| r <= self.widest)),
        }
    }
}

/// The loosest justified line, and how many lines are too loose for that.
fn profile(lines: &[Arc<Line>]) -> (f64, usize) {
    let lines = lines.iter().filter(|l| !l.last);
    lines.fold((0., 0), |(loosest, ragged), l| match l.ragged_space_ratio {
        Some(_) => (loosest, ragged + 1),
        None => (l.space_ratio.map_or(loosest, |r| r.max(loosest)), ragged),
    })
}

impl Tried<'_> {
    /// The first setting on the tracking ladder with the lines asked for,
    /// no runt and no line looser than the style allows.
    pub fn set(
        &self,
        worker: &mut Composer,
        stats: &mut Statistics,
        cancel: &CancellationToken,
        (limits, width): (Limits, f64),
        extra: i8,
    ) -> Result<Option<Paragraph>> {
        if self.text.value.contains('\t') {
            return Ok(None);
        }
        let mut style = self.style.clone();
        // The runt fix may have left the paragraph a line short of the
        // breaker's optimum, which is where the looseness counts from.
        style.tighten = None;
        let target = self.paragraph.lines.len() as i32 + i32::from(extra);
        let sign = f64::from(extra.signum());
        let base = style.text.tracking;
        let mut measures = Measures::uniform(&width);
        let optimum = if self.paragraph.tightened.is_some() {
            stats.measured += 1;
            opening::set(worker, self.text, self.units, &style, &measures, self.opening)?.lines.len()
        } else {
            self.paragraph.lines.len()
        };
        measures.looseness = target - optimum as i32;
        let Ok(count) = usize::try_from(target) else { return Ok(None) };
        let mut inputs = Prepared::of(self.text);
        let mut rung = 0.;
        loop {
            cancel.check()?;
            style.text.tracking = base + sign * rung / 1000. * style.text.size;
            // Most trials give other lines than those asked for. Without an
            // initial that is known before any letter is shaped.
            let candidate = if self.opening.is_some() {
                let set = opening::set(worker, self.text, self.units, &style, &measures, self.opening)?;
                Some(set).filter(|p| p.lines.len() == count && !p.runt)
            } else {
                worker.exactly(count, (self.text, self.units), &style, &measures, &mut inputs)?
            };
            stats.measured += 1;
            if let Some(candidate) = candidate
                && limits.allow(&candidate.lines)
            {
                return Ok(Some(candidate));
            }
            if rung >= limits.tracking {
                return Ok(None);
            }
            rung = (rung + 5.).min(limits.tracking);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_fill_respects_the_cell_spacing_limit_even_without_word_spaces() {
        let styles = Styles::resolve(&serde_json::json!({}), "ja").unwrap();
        let mut lines = [Arc::new(Line::spacer(&styles.body, 200., 20., 16.))];
        Arc::make_mut(&mut lines[0]).last = false;
        for ragged in [None, Some(1)] {
            let limits = Limits { tracking: 10., widest: 2., ragged };
            assert!(limits.allow(&lines));
            Arc::make_mut(&mut lines[0]).cjk_loose = true;
            assert!(!limits.allow(&lines));
            Arc::make_mut(&mut lines[0]).cjk_loose = false;
            Arc::make_mut(&mut lines[0]).overfull = true;
            assert!(!limits.allow(&lines));
            Arc::make_mut(&mut lines[0]).overfull = false;
        }
    }
}
