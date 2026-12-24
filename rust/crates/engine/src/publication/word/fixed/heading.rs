//! Emit designed headings in placement order. The title and each
//! attribute have independent UTF-16 projections. A picture, literal or
//! mirrored copy must never acquire the ordinary paragraph's text map.
use super::{super::map, PageWriter, Result, Shape};
use crate::{
    Fragment, PlacedLine, Rect, Snapshot, Transform,
    paint::settled,
    vdt::{HeadingBand, HeadingContent, HeadingElement, HeadingText, Location, RunningBox},
};

pub(super) struct Slot<'a> {
    pub element: &'a HeadingElement,
    pub index: usize,
    pub band: &'a HeadingBand,
}

impl Slot<'_> {
    /// Keep a left-pinned label's free measure for a recipient's wider
    /// font. Overhang margins are a lower bound. Never grow across a
    /// neighboring item, including one beside the extra leading below.
    pub fn extend_right(&self, lines: &[PlacedLine], rect: &mut Rect) {
        let area = self.element.bounds;
        if lines.iter().any(|row| {
            row.line.rtl
                || row.line.writing.vertical()
                || row.line.space_ratio.is_some()
                || (row.origin().x - area.x).abs() > 0.01
        }) {
            return;
        }
        let mut right = area.right();
        if right <= rect.right() {
            return;
        }
        for other in self.band.elements.iter() {
            let r = other.bounds;
            if r.x > area.x + 0.01 && r.x < right && r.bottom().min(rect.bottom()) - r.y.max(rect.y) > 0.01 {
                right = r.x;
            }
        }
        rect.width = rect.width.max(right - rect.x);
    }

    /// Resolve whole glyph clusters in logical order. This also handles
    /// visual RTL runs and UTF-16 pairs without a per-character search.
    /// Drop a cluster if a case conversion or generated glyph changed its
    /// spelling. Repeated clusters must agree on every claimed unit.
    pub fn project(&self, view: &Snapshot, page: usize, lines: &[PlacedLine], log: &mut map::Fragment) -> Result<()> {
        let Some(range) = &self.element.source else { return Ok(()) };
        if !matches!(
            self.element.content,
            HeadingContent::Text { origin: HeadingText::Title | HeadingText::Attribute { .. }, truncated: false, .. }
        ) {
            return Ok(());
        }
        if self.band.elements[..self.index].iter().any(|e| {
            matches!(
                e.content,
                HeadingContent::Text {
                    origin: HeadingText::Title | HeadingText::Attribute { .. },
                    truncated: false,
                    ..
                }
            ) && e.source.as_ref().is_some_and(|s| s.start < range.end && range.start < s.end)
        }) {
            return Ok(());
        }
        let at = Location { page, fragment: self.band.fragment };
        let Some(source) = view.heading_element_source(at, self.index) else { return Ok(()) };
        let Some(chapter) = view.document().chapter(source.chapter) else { return Ok(()) };
        let raw = chapter.source.slice(source.bytes())?;
        let original: Vec<_> = raw.encode_utf16().collect();
        let mut positions = vec![None; log.units];
        let mut rest = log.text.as_str();
        let mut cursor = 0;
        for (i, p) in lines.iter().enumerate() {
            if i > 0 {
                let Some(tail) = rest.strip_prefix('\n') else { return Ok(()) };
                rest = tail;
                cursor += 1;
            }
            let line = &p.line;
            let Some(tail) = rest.strip_prefix(line.text.as_ref()) else { return Ok(()) };
            rest = tail;
            let displayed: Vec<_> = line.text.encode_utf16().collect();
            for g in line.glyphs.iter() {
                let src = g.source();
                if src.is_empty() || src.start < range.start || src.end > range.end {
                    continue;
                }
                let visible = g.cluster as usize..g.cluster_end as usize;
                if visible.len() != src.len() {
                    continue;
                }
                let start = src.start - range.start;
                if !matches!(displayed.get(visible.clone()), Some(value) if Some(value)==original.get(start..start+src.len()))
                {
                    continue;
                }
                for (j, unit) in visible.enumerate() {
                    let mapped = source.start.utf16 + start + j;
                    if positions[cursor + unit].replace(mapped).is_some_and(|old| old != mapped) {
                        return Ok(());
                    }
                }
            }
            cursor += displayed.len();
        }
        // A repeated placeholder within one template is also a mirror.
        if rest.is_empty() && cursor == log.units && positions.iter().flatten().is_sorted_by(|a, b| a < b) {
            log.project(positions);
        }
        Ok(())
    }
}

fn frame(lines: &[PlacedLine], bounds: Rect) -> Rect {
    let area = |l: &PlacedLine| {
        let p = l.origin();
        if l.line.writing.vertical() {
            Rect::new(p.x, p.y, l.bounds.width, l.line.advance)
        } else {
            Rect::new(p.x, p.y, l.line.advance, l.bounds.height)
        }
    };
    lines.iter().map(area).reduce(Rect::union).unwrap_or(bounds)
}

impl PageWriter<'_, '_> {
    fn panel(&mut self, r: Rect, panel: &RunningBox) -> Result<()> {
        let border = (panel.border > 0. && panel.stroke.a > 0).then_some((panel.stroke, panel.border));
        if panel.fill.a > 0 || border.is_some() {
            self.shape(r, 0., Shape::Box { color: panel.fill, border, radius: panel.radius })?;
        }
        Ok(())
    }

    /// Icon, marker and design of a box, in paint order.
    pub(super) fn box_art(&mut self, art: &crate::vdt::CalloutArt) -> Result<()> {
        for e in art.elements.iter() {
            match &e.content {
                HeadingContent::Rule(color) => self.rule(e.bounds, *color)?,
                HeadingContent::Box(panel) => self.panel(e.bounds, panel)?,
                HeadingContent::Image(img) => self.placed_image(img, false, Transform::IDENTITY)?,
                HeadingContent::Drawing(shapes) => self.drawing(&settled(shapes, e.effect.as_deref(), e.bounds))?,
                HeadingContent::Text { lines, panel, .. } => {
                    if let Some(panel) = panel {
                        self.panel(e.bounds, panel)?;
                    }
                    let rows = &art.lines[lines.clone()];
                    if !rows.is_empty() {
                        self.text_box(None, rows, "label", frame(rows, e.bounds), None)?;
                    }
                }
            }
        }
        Ok(())
    }

    pub(super) fn heading(&mut self, f: &Fragment, band: &HeadingBand, next: Option<f64>) -> Result<()> {
        let role = if band.opener { "opener" } else { "heading" };
        for (index, e) in band.elements.iter().enumerate() {
            let r = e.bounds;
            match &e.content {
                HeadingContent::Rule(color) => self.rule(r, *color)?,
                HeadingContent::Box(panel) => self.panel(r, panel)?,
                HeadingContent::Drawing(shapes) => self.drawing(&settled(shapes, e.effect.as_deref(), r))?,
                HeadingContent::Image(img) => self.placed_image(img, false, Transform::IDENTITY)?,
                HeadingContent::Text { lines, panel, .. } => {
                    if let Some(panel) = panel {
                        self.panel(r, panel)?;
                    }
                    let rows = &f.lines[lines.clone()];
                    if rows.is_empty() {
                        continue;
                    }
                    let bounds = frame(rows, r);
                    let mut floor = next.unwrap_or(self.page.bounds.bottom()).max(bounds.bottom());
                    // Limit the extra leading to free space below this
                    // particular label. Side-by-side elements can overlap
                    // vertically without taking one another's click area.
                    for (j, other) in band.elements.iter().enumerate() {
                        if j == index {
                            continue;
                        }
                        let o = match &other.content {
                            HeadingContent::Text { lines, .. } => frame(&f.lines[lines.clone()], other.bounds),
                            _ => other.bounds,
                        };
                        if o.y > bounds.y + 0.01
                            && o.bottom() > bounds.bottom() + 0.01
                            && bounds.right().min(o.right()) - bounds.x.max(o.x) > 0.01
                        {
                            floor = floor.min(o.y.max(bounds.bottom()));
                        }
                    }
                    let slot = Slot { element: e, index, band };
                    self.content_box(Some(f), rows, role, bounds, Some(floor), Some(slot))?;
                }
            }
        }
        Ok(())
    }
}
