//! Physical heading elements become independent stories and page items.
//! They are already on the physical axes of the page. Only a box or a
//! frame that is turned moves them again.
use super::*;
use crate::{
    paint::{Cap, Join, Shape, outline, settled},
    vdt::{BoxPaint, HeadingBand, HeadingContent},
};

/// The surface of a box, with the map from its place to the sheet.
pub(super) fn panel(out: &mut Vec<Item>, bounds: Rect, style: &BoxPaint, link: Option<Target>, axes: Transform) {
    if let Some(shapes) = style.outline() {
        out.extend(shapes.iter().map(|s| drawn(&s.transformed(axes), link.clone())));
        return;
    }
    let (rect, rotate) = sheet_rect(bounds, axes);
    let line = style.line();
    out.push(Item::Rect(Rectangle {
        rect,
        rotate,
        fill: (style.fill.a != 0).then(|| ink(style.fill)),
        stroke: line.map(|(color, _)| ink(color)),
        stroke_width_px: line.map_or(0., |(_, width)| width),
        radius: style.radius,
        link,
        ..Default::default()
    }));
}

fn rule(r: Rect, color: Color, link: Option<Target>) -> Item {
    let c = r.center();
    let (a, b) = if r.width >= r.height { ((r.x, c.y), (r.right(), c.y)) } else { ((c.x, r.y), (c.x, r.bottom())) };
    Item::Rule(Rule {
        x1: a.0,
        y1: a.1,
        x2: b.0,
        y2: b.1,
        width_px: r.width.min(r.height),
        color: ink(color),
        link,
        ..Default::default()
    })
}

/// A path of a drawing. A gradient becomes its first colour.
pub(super) fn drawn(shape: &Shape, link: Option<Target>) -> Item {
    use crate::PathElement;
    let mut subpaths: Vec<Vec<super::super::input::Command>> = vec![];
    for e in shape.path.iter() {
        if matches!(e, PathElement::Move(_)) || subpaths.is_empty() {
            subpaths.push(vec![]);
        }
        subpaths.last_mut().unwrap().push((*e).into());
    }
    Item::Path(super::super::input::Path {
        bbox: outline::hull(&shape.path).unwrap_or_default(),
        fill: shape.fill.as_ref().filter(|i| !i.is_clear()).map(|i| ink(i.color())),
        stroke: shape.line().map(|pen| super::super::input::Stroke {
            width_px: pen.width,
            color: ink(pen.color),
            dash: pen.dash.to_vec(),
            cap: match pen.cap {
                Cap::Butt => "",
                Cap::Round => "round",
                Cap::Square => "square",
            }
            .into(),
            join: match pen.join {
                Join::Miter => "",
                Join::Round => "round",
                Join::Bevel => "bevel",
            }
            .into(),
        }),
        subpaths,
        link,
    })
}

impl Projection<'_> {
    /// Icon, marker and design of a box. They are no part of its story.
    pub(super) fn box_art(&mut self, out: &mut Vec<Item>, art: &crate::vdt::CalloutArt, axes: Transform) -> Result<()> {
        for element in art.elements.iter() {
            match &element.content {
                HeadingContent::Box(style) => panel(out, element.bounds, style, None, axes),
                HeadingContent::Rule(color) => out.push(rule(axes.bounds(element.bounds), *color, None)),
                HeadingContent::Image(image) => {
                    for part in image.parts() {
                        out.push(Item::Image(self.image(&part, axes)?));
                    }
                }
                HeadingContent::Drawing(shapes) => {
                    let shapes = settled(shapes, element.effect.as_deref(), element.bounds);
                    out.extend(shapes.iter().map(|s| drawn(&s.transformed(axes), None)));
                }
                HeadingContent::Text { lines, panel: background, .. } => {
                    if let Some(background) = background {
                        panel(out, element.bounds, background, None, axes);
                    }
                    let placed = &art.lines[lines.clone()];
                    if !placed.is_empty() {
                        out.push(Item::Text(self.text(placed, None, "calloutArt", axes, None)?));
                    }
                }
            }
        }
        Ok(())
    }

    pub(super) fn heading(&mut self, out: &mut Vec<Item>, f: &Fragment, band: &HeadingBand) -> Result<()> {
        let role = if band.opener { "opener" } else { "heading" };
        for element in band.elements.iter() {
            self.cancel.check()?;
            let bounds = element.bounds;
            let axes = f.transform;
            let link = element.href.as_deref().and_then(|href| self.destination(href));
            match &element.content {
                HeadingContent::Box(style) => panel(out, bounds, style, link, axes),
                HeadingContent::Rule(color) => out.push(rule(axes.bounds(bounds), *color, link)),
                HeadingContent::Drawing(shapes) => {
                    let shapes = settled(shapes, element.effect.as_deref(), bounds);
                    out.extend(shapes.iter().map(|s| drawn(&s.transformed(axes), link.clone())));
                }
                HeadingContent::Image(image) => {
                    for part in image.parts() {
                        let mut picture = self.image(&part, axes)?;
                        picture.link = link.clone();
                        out.push(Item::Image(picture))
                    }
                }
                HeadingContent::Text { lines, panel: background, .. } => {
                    if let Some(background) = background {
                        panel(out, bounds, background, None, axes);
                    }
                    let placed = &f.lines[lines.clone()];
                    if placed.is_empty() {
                        continue;
                    }
                    // The title, a property and a generated label can all
                    // start at display offset zero. Use the element's own
                    // link and shaped runs, never spans from another label.
                    let mut t = self.framed_text(placed, None, role, axes, None, text::Area::Design(bounds))?;
                    if !band.opener
                        && let Role::Heading(level) = f.role
                    {
                        t.level = Some(level.into());
                    }
                    t.source = Some(Source { block_key: Some(page::key(f)) });
                    for (line, row) in t.lines.iter_mut().zip(placed) {
                        line.x += row.line.alignment;
                        // The IDML frame fit uses 1.2 em for design ink.
                        // Consecutive baselines retain the placed leading.
                        if let Some(run) = row.line.runs.first() {
                            line.line_height = run.size * 1.2;
                        }
                        for run in &mut line.runs {
                            run.destination(link.clone());
                        }
                    }
                    out.push(Item::Text(t));
                }
            }
        }
        Ok(())
    }
}
