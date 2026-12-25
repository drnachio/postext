//! A paragraph set with a line more or a line fewer, to fill a column.
use super::Trial;
use crate::{
    CancellationToken, Composer, Measures, Paragraph, ParagraphStyle, Result, Statistics, Styles, layout::opening,
    markup::Text, paragraph::mostly_joining,
};

/// The paragraph to set again, as it stands.
pub(in crate::layout) struct Tried<'a> {
    pub text: &'a Text,
    pub units: usize,
    pub style: &'a ParagraphStyle,
    pub paragraph: &'a Paragraph,
    pub opening: Option<&'a opening::Rule>,
}

fn ratio(line: &crate::Line) -> Option<f64> {
    line.required_space_ratio()
}

impl Trial {
    /// Largest tracking and loosest line.
    pub fn limits(styles: &Styles, text: &Text, style: &ParagraphStyle, paragraph: &Paragraph) -> [f64; 2] {
        let settings = &styles.settings["headings"]["balancing"];
        let max = if settings["trackParagraphs"] == false || mostly_joining(&text.value) {
            0.
        } else {
            settings["maxTracking"].as_f64().unwrap_or(10.).clamp(0., 100.)
        };
        // With short columns to fill, no line may be looser than the
        // loosest that the paragraph already has.
        let tight = settings["fillShortColumns"] == true;
        let widest = if tight {
            paragraph.lines.iter().filter(|l| !l.last).filter_map(|l| ratio(l)).fold(style.max_space, f64::max)
        } else {
            style.max_space
        };
        [max, widest + 1e-9]
    }
}

impl Tried<'_> {
    /// The first setting on the tracking ladder with the lines asked for,
    /// no runt and no line looser than the style allows.
    pub fn set(
        &self,
        worker: &mut Composer,
        stats: &mut Statistics,
        cancel: &CancellationToken,
        ([max, widest], width): ([f64; 2], f64),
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
        let mut rung = 0.;
        loop {
            cancel.check()?;
            style.text.tracking = base + sign * rung / 1000. * style.text.size;
            let candidate = opening::set(worker, self.text, self.units, &style, &measures, self.opening)?;
            stats.measured += 1;
            if candidate.lines.len() as i32 == target
                && !candidate.runt
                && candidate.lines.iter().all(|l| !l.overfull && (l.last || ratio(l).is_none_or(|r| r <= widest)))
            {
                return Ok(Some(candidate));
            }
            if rung >= max {
                return Ok(None);
            }
            rung = (rung + 5.).min(max);
        }
    }
}
