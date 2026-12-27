//! Emit designed headings in placement order. The title and each
//! attribute have independent UTF-16 projections. A picture, literal or
//! mirrored copy must never acquire the ordinary paragraph's text map.
use super::{super::map, Authored, PageWriter, Result, Shape, sheet_rect};
use crate::{
    Color, Fragment, PlacedLine, Rect, Snapshot, Transform,
    markup::Text,
    paint::settled,
    paragraph::upper_unit,
    vdt::{BoxPaint, HeadingBand, HeadingContent, HeadingElement, HeadingText, Location, PartBand, PartContent},
};
use std::sync::Arc;

#[derive(Clone, Copy)]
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
    /// A letter printed as its capital keeps its place. Drop a cluster if a
    /// generated glyph changed its spelling. Repeated clusters must agree on every claimed unit.
    pub fn project(&self, view: &Snapshot, page: usize, lines: &[PlacedLine], log: &mut map::Fragment) -> Result<()> {
        if self.element.metadata.is_some() {
            return self.front(view, page, log);
        }
        let Some(range) = &self.element.source else { return Ok(()) };
        if !matches!(
            self.element.content,
            HeadingContent::Text { origin: HeadingText::Title | HeadingText::Attribute { .. }, cut: None, .. }
        ) {
            return Ok(());
        }
        if self.band.elements[..self.index].iter().any(|e| {
            matches!(
                e.content,
                HeadingContent::Text { origin: HeadingText::Title | HeadingText::Attribute { .. }, cut: None, .. }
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
                let same = |(shown, raw): (&u16, &u16)| shown == raw || *shown == upper_unit(*raw, true);
                if !matches!((displayed.get(visible.clone()), original.get(start..start+src.len())),
                    (Some(shown), Some(raw)) if shown.iter().zip(raw).all(same))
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

impl Slot<'_> {
    /// A label with one field of the front matter, printed as written.
    fn front(&self, view: &Snapshot, page: usize, log: &mut map::Fragment) -> Result<()> {
        let printed = |e: &HeadingElement| e.metadata == self.element.metadata;
        if self.band.elements[..self.index].iter().any(printed) {
            return Ok(());
        }
        let at = Location { page, fragment: self.band.fragment };
        let Some(source) = view.heading_element_source(at, self.index) else { return Ok(()) };
        let Some(chapter) = view.document().chapter(source.chapter) else { return Ok(()) };
        let raw = chapter.source.slice(source.bytes())?;
        let mut units = raw.encode_utf16().enumerate().peekable();
        let mut positions = Vec::with_capacity(log.units);
        for unit in log.text.encode_utf16() {
            let same = units.next_if(|&(_, c)| c == unit || (c == 32 && unit == 10) || upper_unit(c, true) == unit);
            if same.is_none() && unit != 10 {
                return Ok(());
            }
            positions.push(same.filter(|_| unit != 10).map(|(i, _)| source.start.utf16 + i));
        }
        if units.next().is_none() && positions.len() == log.units {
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

impl Authored {
    /// Whether some lines print it, after its number when they have one.
    fn printed(&mut self, rows: &[PlacedLine]) -> bool {
        let all: Vec<_> = rows.iter().flat_map(|l| l.text().split_whitespace()).collect();
        let own = self.text.value.split_whitespace().count();
        let Some(before) = all.len().checked_sub(own).filter(|_| own > 0) else { return false };
        if !self.text.value.split_whitespace().eq(all[before..].iter().copied()) {
            return false;
        }
        let first = rows[0].text();
        let Some(word) = first.split_whitespace().nth(before) else { return false };
        // The word is a part of the line.
        let prefix = &first[..word.as_ptr() as usize - first.as_ptr() as usize];
        if before > 0 {
            self.text = self.text.expanded(prefix, &Default::default());
            // The line was set as one run, whose span is the first. As the span
            // of the number it would say that every word is generated.
            if let Some(number) = Arc::make_mut(&mut self.text.spans).first_mut() {
                number.replacement = None;
            }
            self.prefix = prefix.encode_utf16().count();
        }
        true
    }
}

impl PageWriter<'_, '_> {
    /// The surface of a box, with the map from its place to the sheet.
    pub(super) fn panel(&mut self, r: Rect, panel: &BoxPaint, axes: Transform) -> Result<()> {
        if let Some(shapes) = panel.outline() {
            return self.drawing(&shapes.iter().map(|s| s.transformed(axes)).collect::<Vec<_>>());
        }
        let border = panel.line();
        if panel.fill.a > 0 || border.is_some() {
            let (r, turn) = sheet_rect(r, axes);
            self.shape(r, turn, Shape::Box { color: panel.fill, border, radius: panel.radius })?;
        }
        Ok(())
    }
    /// A rectangle in one colour.
    pub(super) fn block(&mut self, r: Rect, color: Color, axes: Transform) -> Result<()> {
        let (r, turn) = sheet_rect(r, axes);
        self.shape(r, turn, Shape::Box { color, border: None, radius: 0. })
    }

    /// Icon, marker and design of a box, in paint order.
    pub(super) fn box_art(&mut self, art: &crate::vdt::CalloutArt, axes: Transform) -> Result<()> {
        for e in art.elements.iter() {
            match &e.content {
                HeadingContent::Rule(color) => self.rule(axes.bounds(e.bounds), *color)?,
                HeadingContent::Box(panel) => self.panel(e.bounds, panel, axes)?,
                HeadingContent::Image(img) => self.placed_image(img, false, axes)?,
                HeadingContent::Drawing(shapes) => {
                    let shapes = settled(shapes, e.effect.as_deref(), e.bounds);
                    self.drawing(&shapes.iter().map(|s| s.transformed(axes)).collect::<Vec<_>>())?
                }
                HeadingContent::Text { lines, panel, .. } => {
                    if let Some(panel) = panel {
                        self.panel(e.bounds, panel, axes)?;
                    }
                    let rows = &art.lines[lines.clone()];
                    if !rows.is_empty() {
                        self.text_box(None, rows, "label", frame(rows, e.bounds), None, axes)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// The words of the opening of a part, each text in a box of its own.
    /// The one that prints the title leads to the fence.
    pub(super) fn part(&mut self, f: &Fragment, band: &PartBand) -> Result<()> {
        let mut title = self.part_title(f)?;
        for e in band.elements.iter() {
            let PartContent::Text { lines, .. } = &e.content else { continue };
            let rows = &f.lines[lines.clone()];
            if rows.is_empty() {
                continue;
            }
            self.authored = title.take_if(|a| a.printed(rows));
            let role = if self.authored.is_some() { "opener" } else { "label" };
            let mut bounds = frame(rows, e.bounds);
            let first = &rows[0].line;
            if !first.rtl && !first.writing.vertical() && (bounds.x - e.bounds.x).abs() < 0.01 {
                bounds.width = bounds.width.max(e.bounds.width);
            }
            let written = self.text_box(None, rows, role, bounds, None, f.transform);
            self.authored = None;
            written?;
        }
        Ok(())
    }

    fn part_title(&self, f: &Fragment) -> Result<Option<Authored>> {
        let Some(at) = self.view.part_title_source(self.page.index) else { return Ok(None) };
        let Some(own) = self.view.document().chapter(at.chapter) else { return Ok(None) };
        let chapter = at.chapter + self.chapter_base;
        Ok(Some(Authored {
            text: Text::part_title(&own.source.slice(at.bytes())?, 0),
            prefix: 0,
            offset: at.start.utf16,
            chapter,
            block: format!("c{chapter}:p{}:opener", self.view.interchange_index(f)),
            role: "opener".into(),
        }))
    }

    pub(super) fn heading(&mut self, f: &Fragment, band: &HeadingBand, next: Option<f64>) -> Result<()> {
        let role = if band.opener { "opener" } else { "heading" };
        for (index, e) in band.elements.iter().enumerate() {
            let r = e.bounds;
            let axes = f.transform;
            match &e.content {
                HeadingContent::Rule(color) => self.rule(axes.bounds(r), *color)?,
                HeadingContent::Box(panel) => self.panel(r, panel, axes)?,
                HeadingContent::Drawing(shapes) => {
                    let shapes = settled(shapes, e.effect.as_deref(), r);
                    self.drawing(&shapes.iter().map(|s| s.transformed(axes)).collect::<Vec<_>>())?
                }
                HeadingContent::Image(img) => self.placed_image(img, false, axes)?,
                HeadingContent::Text { lines, panel, .. } => {
                    if let Some(panel) = panel {
                        self.panel(r, panel, axes)?;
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
                    self.content_box(Some(f), rows, role, (bounds, axes), Some(floor), Some(slot))?;
                }
            }
        }
        Ok(())
    }
}
