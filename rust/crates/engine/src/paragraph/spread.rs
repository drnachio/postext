//! A heading with `jidori` spreads its letters evenly over a number of
//! characters of its size. The width has equal gaps between the letters.
//! The advance of the last letter stays outside it.
use super::{Composer, Measures, Paragraph};
use crate::{ParagraphStyle, Result, markup::Text};

impl Composer {
    /// `natural` with its letters spread, when it is one line narrower than
    /// `count` characters.
    pub(super) fn spread(
        &mut self,
        natural: Paragraph,
        count: f64,
        (text, length): (&Text, usize),
        style: &ParagraphStyle,
        measures: &Measures<'_>,
    ) -> Result<Paragraph> {
        let extent = |p: &Paragraph| if let [line] = &p.lines[..] { Some(line.advance) } else { None };
        let target = count * style.text.size;
        let Some(width) = extent(&natural).filter(|w| *w < target - 0.5) else { return Ok(natural) };
        let mut wide = style.clone();
        // A trial counts the advances that take tracking. A number set
        // upright in one cell or the base of a reading is a single one.
        wide.text.tracking = style.text.tracking + 1.;
        let trial = self.once(text, length, &wide, measures, true, None)?;
        let advances = extent(&trial).map_or(0., |w| (w - width).round());
        if advances < 2. {
            return Ok(natural);
        }
        wide.text.tracking = (target - (width - advances * style.text.tracking)) / (advances - 1.);
        let spread = self.once(text, length, &wide, measures, true, None)?;
        Ok(if spread.lines.len() == 1 { spread } else { natural })
    }
}
