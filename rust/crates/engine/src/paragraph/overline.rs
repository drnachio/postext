//! Rules span adjacent words in visual order. A gap extends the rule
//! only if another emphasized word follows. Use the final glyph ink so
//! combining marks, fallback faces and baseline shifts are included.
use super::{GlyphRun, Line};
use crate::{Color, Rect};

/// The rule above a sequence of emphasized words on one physical line.
/// Coordinates are relative to the line's aligned drawing origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmphasisRule {
    /// Inline start measured from the drawing origin.
    pub start: f64,
    /// Length along the inline axis, including interior spaces.
    pub length: f64,
    /// Signed offset of the rule's center from the baseline.
    pub offset: f64,
    /// Stroke thickness in document pixels.
    pub thickness: f64,
    /// Resolved emphasis ink.
    pub color: Color,
}

impl EmphasisRule {
    /// Stroke bounds in the same space as the line's glyphs.
    pub fn bounds(self, line: &Line) -> Rect {
        let start = line.baseline + self.offset - self.thickness / 2.;
        if line.writing.vertical() {
            Rect::new(start, self.start, self.thickness, self.length)
        } else {
            Rect::new(self.start, start, self.length, self.thickness)
        }
    }
}

impl Line {
    /// Positioned rules for the overline mode of Markdown emphasis, after
    /// those that join characters in kanbun.
    /// The iterator borrows the final runs and does not allocate.
    /// Translate the bounds by [crate::PlacedLine::origin] for the
    /// fragment's drawing space, then apply its transform.
    pub fn overlines(&self) -> impl Iterator<Item = EmphasisRule> + '_ {
        let color = self.overline_color;
        let mut runs = if color.is_some() { self.runs.iter() } else { [].iter() };
        let vertical = self.writing.vertical();
        let top = move |r: &GlyphRun| {
            r.ink.map_or(0., |rect| if vertical { rect.right() - self.baseline } else { self.baseline - rect.y })
        };
        let rules = self.kunten().iter().filter_map(|k| k.rule);
        rules.chain(std::iter::from_fn(move || {
            loop {
                let first = runs.find(|r| r.overline)?;
                let mut start = first.start;
                let mut end = start + first.advance;
                let mut em = first.size;
                let mut ascent = top(first);
                for r in runs.by_ref() {
                    if r.space {
                        continue;
                    }
                    if !r.overline {
                        break;
                    }
                    start = start.min(r.start);
                    end = end.max(r.start + r.advance);
                    em = em.max(r.size);
                    ascent = ascent.max(top(r));
                }
                if end > start {
                    let distance = ascent + 0.12 * em;
                    return Some(EmphasisRule {
                        start,
                        length: end - start,
                        offset: if vertical { distance } else { -distance },
                        thickness: (0.05 * em).max(0.5),
                        color: color?,
                    });
                }
            }
        }))
    }
}
