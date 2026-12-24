//! Physical heading elements become independent stories and page items.
//! They already include their page transform. A second projection here
//! would mirror the label or the illustration on a facing page.
use super::*;
use crate::vdt::{HeadingBand, HeadingContent, RunningBox};

fn panel(bounds: Rect, style: &RunningBox, link: Option<Target>) -> Item {
    Item::Rect(Rectangle {
        rect: bounds,
        fill: (style.fill.a != 0).then(|| ink(style.fill)),
        stroke: (style.stroke.a != 0 && style.border > 0.).then(|| ink(style.stroke)),
        stroke_width_px: style.border,
        radius: style.radius,
        link,
        ..Default::default()
    })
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

impl Projection<'_> {
    /// Icon, marker and design of a box. They are no part of its story.
    pub(super) fn box_art(&mut self, out: &mut Vec<Item>, art: &crate::vdt::CalloutArt, axes: Transform) -> Result<()> {
        for element in art.elements.iter() {
            let (bounds, turn) = sheet_rect(element.bounds, axes);
            let turned = |item: Item| match item {
                Item::Rect(r) => Item::Rect(Rectangle { rotate: turn, ..r }),
                other => other,
            };
            match &element.content {
                HeadingContent::Box(style) => out.push(turned(panel(bounds, style, None))),
                HeadingContent::Rule(color) => out.push(rule(axes.bounds(element.bounds), *color, None)),
                HeadingContent::Image(image) => out.push(Item::Image(self.image(image, axes)?)),
                HeadingContent::Text { lines, panel: background, .. } => {
                    if let Some(background) = background {
                        out.push(turned(panel(bounds, background, None)));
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
            let link = element.href.as_deref().and_then(|href| self.destination(href));
            match &element.content {
                HeadingContent::Box(style) => out.push(panel(bounds, style, link)),
                HeadingContent::Rule(color) => out.push(rule(bounds, *color, link)),
                HeadingContent::Image(image) => {
                    let mut picture = self.image(image, Transform::IDENTITY)?;
                    picture.link = link;
                    out.push(Item::Image(picture))
                }
                HeadingContent::Text { lines, panel: background, .. } => {
                    if let Some(background) = background {
                        out.push(panel(bounds, background, None));
                    }
                    let placed = &f.lines[lines.clone()];
                    if placed.is_empty() {
                        continue;
                    }
                    // The title, a property and a generated label can all
                    // start at display offset zero. Use the element's own
                    // link and shaped runs, never spans from another label.
                    let mut t =
                        self.framed_text(placed, None, role, Transform::IDENTITY, None, text::Area::Design(bounds))?;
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
