//! Join logical panels, physical split cells and artwork in one pass.
use super::{
    BorderStyle, Dimension, Direction, FrameLayout, Grid, Letterbox, Panel, PanelBox, Picture, Properties, Script,
    Sheet, panel_padding,
    parse::space,
    picture::Images,
    polygon::{HalfPlane, corners},
    polygon_bounds,
    settings::bleed,
};
use crate::{Point, Rect, Result, style::Insets};
use std::{collections::BTreeSet, sync::Arc};

fn is_inset(p: &Panel) -> bool {
    p.properties.values.get("inset").is_some_and(|s| !s.is_empty())
}

fn relative(value: &str, of: Rect) -> Option<Rect> {
    let mut parts = value.split(|c| space(c) || c == ',').filter(|v| !v.is_empty());
    let mut numbers = [0.0; 4];
    for n in &mut numbers {
        let token = parts.next()?;
        *n = token.strip_suffix('%').unwrap_or(token).parse::<f64>().ok().filter(|n| n.is_finite())?;
    }
    if parts.next().is_some() {
        return None;
    }
    if value.contains('%') || numbers.iter().any(|&v| v > 1.) {
        for n in &mut numbers {
            *n /= 100.;
        }
    }
    let [x, y, w, h] = numbers;
    let r = Rect::new(of.x + x * of.width, of.y + y * of.height, w * of.width, h * of.height);
    (w > 0. && h > 0. && r.is_valid()).then_some(r)
}

struct Slot {
    polygon: Vec<Point>,
    bounds: Rect,
    rectangular: bool,
    inset: bool,
}

impl Slot {
    fn pad(&mut self, m: Insets, scratch: &mut Vec<Point>) {
        if m == Insets::default() {
            return;
        }
        let r = self.bounds;
        let x = r.x + m.left;
        let y = r.y + m.top;
        for (normal, limit) in [
            (Point::new(-1., 0.), -x),
            (Point::new(1., 0.), x.max(r.right() - m.right)),
            (Point::new(0., -1.), -y),
            (Point::new(0., 1.), y.max(r.bottom() - m.bottom)),
        ] {
            HalfPlane { normal, limit }.clip(&mut self.polygon, scratch);
        }
        self.bounds = polygon_bounds(&self.polygon);
    }
}

struct Builder<'a, F> {
    layout: &'a FrameLayout,
    source: &'a Script,
    direction: Direction,
    fence: usize,
    lookup: F,
    taken: BTreeSet<Arc<str>>,
    scratch: Vec<Point>,
    panels: Vec<PanelBox>,
    warnings: Vec<Letterbox>,
}

impl FrameLayout {
    /// Position the panels of one script. `fence` is the logical ordinal
    /// within its chapter. A missing resource leaves the panel without art
    /// and preserves its authored alternative and source association.
    pub fn layout(&self, source: &Script, fence: usize, lookup: impl FnMut(&str) -> Option<Picture>) -> Result<Sheet> {
        let direction = self.direction.for_page(&source.properties);
        let (row_gutter, column_gutter) = self.gutters(&source.properties)?;
        let grid = Grid { frame: self.frame, bleed: self.bleed, direction, row_gutter, column_gutter };
        let flow = source.panels.iter().filter(|p| !is_inset(p));
        let mut allowed = flow.map(|p| &p.properties);
        let geometry = grid.layout(&source.split.tree, |_| {
            let p = allowed.next();
            bleed(&source.properties, p, self.style(&source.properties, p), direction)
        })?;
        let mut builder = Builder {
            layout: self,
            source,
            direction,
            fence,
            lookup,
            taken: BTreeSet::new(),
            scratch: Vec::new(),
            panels: Vec::with_capacity(source.panels.len().max(geometry.cells.len())),
            warnings: vec![],
        };
        let mut next = 0;
        for cell in geometry.cells {
            next = builder.insets(next)?;
            let id = (next < source.panels.len()).then_some(next);
            next += usize::from(id.is_some());
            builder.add(
                Slot { polygon: cell.polygon, bounds: cell.bounds, rectangular: cell.rectangular, inset: false },
                id,
            )?;
        }
        builder.insets(next)?;
        let split = source.properties.sources.get("split").cloned().unwrap_or_else(|| {
            let at = source.properties.range.as_ref().map_or(0, |r| r.end);
            at..at
        });
        Ok(Sheet {
            fence,
            direction,
            frame: self.frame,
            dpi: self.dpi,
            side: None,
            leaf: self.leaf,
            length: source.length.utf16,
            split,
            panels: builder.panels,
            dividers: geometry.lines,
            warnings: builder.warnings,
        })
    }

    fn background(&self, name: &str) -> Option<Arc<str>> {
        if matches!(name, "none" | "transparent") {
            return Some("transparent".into());
        }
        if let Some(hex) = name.strip_prefix('#')
            && matches!(hex.len(), 3 | 5 | 6 | 8)
            && hex.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Some(name.into());
        }
        self.palette.get(name).cloned()
    }
}

impl<F: FnMut(&str) -> Option<Picture>> Builder<'_, F> {
    fn insets(&mut self, mut index: usize) -> Result<usize> {
        while let Some(p) = self.source.panels.get(index).filter(|p| is_inset(p)) {
            if let Some(last) = self.panels.last()
                && let Some(r) = p.properties.get("inset").and_then(|v| relative(v, last.bounds))
            {
                let polygon = corners(r).to_vec();
                let bounds = polygon_bounds(&polygon);
                self.add(Slot { polygon, bounds, rectangular: true, inset: true }, Some(index))?;
            }
            index += 1;
        }
        Ok(index)
    }

    fn add(&mut self, mut slot: Slot, id: Option<usize>) -> Result<()> {
        let index = self.panels.len();
        let p = id.map(|i| &self.source.panels[i]);
        let empty = Properties::default();
        let attrs = p.map_or(&empty, |p| &p.properties);
        let style = self.layout.style(&self.source.properties, Some(attrs));
        let dpi = self.layout.dpi;
        if let Some(m) = attrs.get("pad").and_then(|raw| panel_padding(raw, slot.bounds, self.direction, dpi)) {
            slot.pad(m, &mut self.scratch);
        }
        let name: Arc<str> = attrs
            .get("id")
            .filter(|s| !s.is_empty() && !s.contains(|c| space(c) || c == ':') && !self.taken.contains(*s))
            .map_or_else(|| format!("p{}", index + 1).into(), Arc::from);
        self.taken.insert(name.clone());
        let frame_id = format!("cm{}:{name}", self.fence).into();
        let callout = attrs.get("box").and_then(|n| self.layout.boxes.get_key_value(n));
        let box_style = callout.map(|(key, _)| key.clone());
        let box_ink = callout.map(|(_, v)| v);
        let text_box = box_ink.is_some() && p.is_some_and(|p| p.text.is_some());
        let edge = attrs.get("border").filter(|s| !s.is_empty());
        let border_width = if text_box || edge == Some("none") {
            0.
        } else if let Some(edge) = edge {
            Dimension::parse(edge).map(|d| d.pixels(dpi)).transpose()?.unwrap_or(style.width)
        } else {
            box_ink.unwrap_or(style).width
        };
        let paint = if edge.is_none() { box_ink.unwrap_or(style) } else { style };
        let background = if text_box {
            None
        } else {
            attrs
                .get("bg")
                .and_then(|s| self.layout.background(s))
                .or_else(|| Some(box_ink.unwrap_or(style).background.clone()))
                .filter(|v| &**v != "transparent")
        };
        let bounds = slot.bounds;
        let radius = if slot.rectangular {
            box_ink.unwrap_or(style).radius.min(bounds.width / 2.).min(bounds.height / 2.)
        } else {
            0.
        };
        let policy = Images::new(
            bounds,
            attrs,
            style.fit,
            self.layout.mirror_art && self.direction != self.layout.art_direction,
        );
        let mut read = |field: &str| attrs.get(field).filter(|s| !s.is_empty()).and_then(&mut self.lookup);
        let art = read("art").map(|image| policy.place(image, false, None)).transpose()?;
        if let Some(pic) = &art
            && pic.placement.fallback
        {
            self.warnings.push(Letterbox {
                resource: pic.picture.id.clone(),
                panel: index,
                source: p.map_or(0..0, |p| p.header.clone()),
            });
        }
        let overlay =
            read("pop").map(|image| policy.place(image, true, art.as_ref().map(|p| p.placement))).transpose()?;
        let alt = attrs
            .values
            .get("alt")
            .map(|s| Arc::from(s.as_str()))
            .or_else(|| art.as_ref().and_then(|v| v.picture.alt.clone()))
            .filter(|s| !s.is_empty());
        self.panels.push(PanelBox {
            index,
            panel: id,
            id: attrs.values.get("id").filter(|s| !s.is_empty()).map(|s| Arc::from(s.as_str())),
            name,
            frame_id,
            box_style,
            source: p.map_or(0..0, |p| p.source.clone()),
            inset: slot.inset,
            polygon: slot.polygon,
            bounds,
            radius,
            border_width,
            border_color: paint.ink.clone(),
            border_style: if border_width > 0. { paint.stroke } else { BorderStyle::None },
            background,
            art,
            overlay,
            alt,
        });
        Ok(())
    }
}
