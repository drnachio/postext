//! Word ignores the width of a stretched space on some font runs.
//! Keep the following word at its composed position with a paragraph
//! tab. A right stop pins the final word even when Word substitutes a
//! face. Stop positions and paragraph indents share one origin.
use super::{PageWriter, Result, fit, twips};
use crate::{GlyphRun, PlacedLine};
use std::{collections::BTreeMap, fmt::Write, ops::Bound::Excluded};

#[derive(Clone, Copy)]
pub(super) struct Stop {
    line: usize,
    /// Place of the blank in [super::written::runs].
    pub at: usize,
    from: i64,
    to: i64,
    right: bool,
    reset: bool,
}

#[derive(Default)]
pub(super) struct Tabs {
    marks: Vec<Stop>,
    xml: String,
}

impl Tabs {
    pub fn line(&self, n: usize) -> &[Stop] {
        let start = self.marks.partition_point(|s| s.line < n);
        let end = self.marks.partition_point(|s| s.line <= n);
        &self.marks[start..end]
    }

    pub fn xml(&self) -> &str {
        &self.xml
    }

    fn resolve(mut self, indent: i64) -> Result<Self> {
        if !self.marks.is_empty() && !self.settle(indent)? {
            // Resets after missing glyphs are optional. Give wide gaps
            // priority, then keep the original spaces if they still clash.
            self.marks.retain(|s| !s.reset);
            if !self.settle(indent)? {
                return Ok(Self::default());
            }
        }
        Ok(self)
    }

    fn settle(&mut self, indent: i64) -> Result<bool> {
        let mut positions = BTreeMap::new();
        for stop in &self.marks {
            if positions.insert(stop.to, stop.right).is_some_and(|right| right != stop.right) {
                return Ok(false);
            }
        }
        // Word stops at the hanging indent and at every tab in the
        // paragraph, including stops requested only by another line.
        for s in &self.marks {
            if s.to <= s.from
                || (indent > s.from && indent < s.to)
                || positions.range((Excluded(s.from), Excluded(s.to))).next().is_some()
            {
                return Ok(false);
            }
        }
        if !positions.is_empty() {
            self.xml.push_str("<w:tabs>");
            for (to, right) in positions {
                let align = if right { "right" } else { "left" };
                write!(self.xml, r#"<w:tab w:val="{align}" w:pos="{to}"/>"#)?;
            }
            self.xml.push_str("</w:tabs>");
        }
        Ok(true)
    }
}

impl PageWriter<'_, '_> {
    // Use the physical face and rounded point size written into the
    // package. A fallback glyph takes at least an em when estimating
    // how far the renderer might advance past a chip or missing symbol.
    fn natural(&self, run: &GlyphRun, text: &str, fallback: bool) -> Result<Option<f64>> {
        let Some(font) = self.view.fonts().get(run.font) else { return Ok(None) };
        let face = self.writer.fonts.select(&font.descriptor().family, run.weight, run.italic);
        let Some(source) = face.source else { return Ok(None) };
        let metrics = source.prepared()?;
        let (half, scale) = fit::size(run.size, self.dpi);
        let em = half as f64 * 10. * (scale as f64 / 100.);
        let mut missing = 0;
        let mut sum = 0u64;
        for c in text.chars() {
            if let Some(width) = metrics.nominal_advance(c) {
                sum += u64::from(width);
            } else if !fit::ignorable(c) {
                missing += 1;
            }
        }
        let natural = (sum as f64 / f64::from(source.metrics().units_per_em) + f64::from(missing)) * em;
        Ok(if missing == 0 {
            Some(natural)
        } else if fallback {
            Some(natural.max(run.advance * 1440. / self.dpi))
        } else {
            None
        })
    }

    pub(super) fn tabs(&self, lines: &[PlacedLine], left: f64, indent: i64) -> Result<Tabs> {
        let mut tabs = Tabs::default();
        for (line, placed) in lines.iter().enumerate() {
            let l = &placed.line;
            if l.rtl || l.space_ratio.is_some() || l.writing.vertical() || l.runs.iter().any(|r| r.rtl()) {
                continue;
            }
            let at = placed.origin().x - left;
            let written = super::written::runs(l);
            let mut runs = written.iter().map(|r| &**r).enumerate().filter(|(_, r)| !r.text.is_empty()).peekable();
            let mut previous: Option<&GlyphRun> = None;
            let mut word = None;
            let last = l.runs.iter().rev().find(|r| !r.text.is_empty());
            while let Some((index, r)) = runs.next() {
                let prev = previous.replace(r);
                if !r.space {
                    if r.chip.is_none() && r.equation.is_none() {
                        word = Some(r)
                    }
                    continue;
                }
                let Some(&(_, next)) = runs.peek() else { break };
                let width = twips(r.advance, self.dpi);
                let reset = prev.is_some_and(|p| {
                    let missing = || p.equation.is_none() && l.glyphs[p.glyphs.clone()].iter().any(|g| g.id == 0);
                    // A box without words is a blank of its width.
                    p.chip.as_ref().map_or_else(missing, |c| !c.text().is_empty())
                });
                if width < 180 && !reset {
                    continue;
                }
                let text = l.run_text(r).unwrap_or_default();
                if text.chars().count() != 1 || !text.chars().all(fit::blank) {
                    continue;
                }
                let face = word.unwrap_or(r);
                let wide = if width >= 180 {
                    let natural =
                        self.natural(face, text, false)?.unwrap_or_else(|| twips(face.size / 4., self.dpi) as f64);
                    width as f64 >= 3. * natural && width as f64 - natural >= 180.
                } else {
                    false
                };
                if !wide {
                    let Some(p) = prev.filter(|_| reset) else { continue };
                    let label = p.chip.as_ref().map_or_else(|| l.run_text(p).unwrap_or_default(), |c| c.text());
                    let Some(nat) = self.natural(p, label, true)? else { continue };
                    if twips(next.start - p.start, self.dpi) as f64 - nat < 20. {
                        continue;
                    }
                }
                let right = last.is_some_and(|end| end.text.start == next.text.start);
                let x = at + next.start + if right { next.advance } else { 0. };
                tabs.marks.push(Stop {
                    line,
                    at: index,
                    from: twips(at + r.start, self.dpi),
                    to: twips(x, self.dpi),
                    right,
                    reset: !wide,
                });
            }
        }
        tabs.resolve(indent)
    }
}

#[cfg(test)]
mod tests {
    use super::{Stop, Tabs};
    fn stop(line: usize, from: i64, to: i64) -> Stop {
        Stop { line, at: 3, from, to, right: true, reset: false }
    }
    fn plan(marks: &[Stop], indent: i64) -> Tabs {
        Tabs { marks: marks.into(), ..Default::default() }.resolve(indent).unwrap()
    }
    #[test]
    fn compatible_stops_are_written_once_in_physical_order() {
        let late = stop(0, 800, 1120);
        let early = Stop { right: false, ..stop(1, 100, 480) };
        let tabs = plan(&[late, early, stop(2, 740, 1120)], 80);
        assert_eq!(
            tabs.xml(),
            r#"<w:tabs><w:tab w:val="left" w:pos="480"/><w:tab w:val="right" w:pos="1120"/></w:tabs>"#
        );
        assert_eq!(tabs.line(0)[0].to, 1120);
        assert_eq!(tabs.line(1)[0].to, 480);
        assert_eq!(tabs.line(2)[0].to, 1120);
        assert!(tabs.line(3).is_empty());
    }
    #[test]
    fn the_indent_and_other_lines_must_not_steal_a_tab() {
        let a = stop(0, 180, 2100);
        assert!(plan(&[a], 200).xml().is_empty());
        assert!(plan(&[a, stop(1, 210, 850)], 0).xml().is_empty());
        assert!(plan(&[a, Stop { right: false, ..stop(1, 210, 2100) }], 0).xml().is_empty());
        let optional = Stop { reset: true, ..stop(1, 210, 850) };
        let tabs = plan(&[a, optional], 40);
        assert_eq!(tabs.line(0).len(), 1);
        assert!(tabs.line(1).is_empty());
        assert!(plan(&[stop(0, 150, 150)], 0).line(0).is_empty());
    }
}
