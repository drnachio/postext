use super::{ContrastPair, ContrastReport, Policy, luminance, ratio};
use crate::{
    CancellationToken, Color, Fragment, Inline, Page, PlacedLine, Point, Rect, Result, Snapshot, SourceRange,
    Transform,
    color::{D50, OutputTransform, Separation},
    vdt::{ComposedFrame, Decoration, HeadingContent, HeadingElement, Image, Layer, LineRole, Object},
};
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Copy)]
struct Ground {
    paint: Color,
    raw: Color,
}
fn blend(top: Color, base: Color) -> Color {
    if top.a == 255 {
        return top;
    }
    let alpha = u32::from(top.a);
    let mix = |a: u8, b: u8| ((u32::from(a) * alpha + u32::from(b) * (255 - alpha) + 127) / 255) as u8;
    Color::rgb(mix(top.r, base.r), mix(top.g, base.g), mix(top.b, base.b))
}
fn over(ground: Option<Ground>, color: Color) -> Option<Ground> {
    match color.a {
        0 => ground,
        255 => Some(Ground { paint: color, raw: color }),
        _ => Some(Ground { paint: blend(color, ground?.paint), raw: color }),
    }
}
struct Fills {
    paper: Ground,
    areas: Vec<(Rect, Option<Color>)>,
}
impl Fills {
    /// What a filled path leaves under a word is not measured.
    fn drawing(&mut self, shapes: &[crate::paint::Shape], map: Transform) {
        let filled = shapes.iter().filter(|s| s.fill.as_ref().is_some_and(|ink| !ink.is_clear()));
        self.areas.extend(filled.filter_map(crate::paint::Shape::bounds).map(|r| (map.bounds(r), None)));
    }
    fn at(&self, p: Point) -> Option<Ground> {
        let mut ground = Some(self.paper);
        for (area, c) in &self.areas {
            if area.contains(p) {
                ground = c.and_then(|color| over(ground, color));
            }
        }
        ground
    }
}

#[derive(Clone, Copy)]
struct Sample {
    screen: f64,
    paper: Option<f64>,
    inks: usize,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Face {
    color: Color,
    tenths: u32,
    weight: u16,
    italic: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    face: Face,
    ground: Color,
    raw: Color,
    accepted: Option<usize>,
}
struct Scan<'a> {
    view: &'a Snapshot,
    policy: &'a Policy,
    transform: Option<&'a OutputTransform>,
    report: &'a mut ContrastReport,
    colors: HashMap<Color, Sample>,
    pairs: HashMap<Key, usize>,
    seen: Vec<Face>,
    /// The label whose words are read: its place and its style.
    label: Option<(Option<SourceRange>, Option<Arc<str>>)>,
}
impl Scan<'_> {
    fn color(&mut self, c: Color) -> Sample {
        *self.colors.entry(c).or_insert_with(|| {
            let process = match self.view.styles().print().authored(c) {
                Some(Separation::Process(cmyk)) => Some(*cmyk),
                _ => self.transform.map(|t| t.from_rgb(c.channels())),
            };
            let paper = self.transform.zip(process).map(|(t, k)| t.to_lab(k, false).to_xyz(D50)[1].clamp(0., 1.));
            let inks = if let Some(k) = process {
                k.into_iter().filter(|v| *v > 0.005).count()
            } else if c == Color::WHITE {
                0
            } else if c.r == c.g && c.g == c.b {
                1
            } else {
                3
            };
            Sample { screen: luminance(c), paper, inks }
        })
    }

    fn line(&mut self, page: usize, owner: Option<&Fragment>, line: &PlacedLine, rect: Rect, ground: Option<Ground>) {
        if line.text().trim().is_empty() {
            return;
        }
        let Some(ground) = ground else {
            self.report.unknown_backgrounds += 1;
            return;
        };
        self.seen.clear();
        let body = owner.filter(|_| line.role.is_text());
        let style = body.and_then(|f| self.view.paragraph_style(f.block));
        let text = body.and_then(|f| self.view.resolved_text(f.block));
        let attrs = owner.and_then(|f| self.view.block(f.block)).map(|b| &b.attrs);
        for run in line.line.runs.iter() {
            let color = run.color;
            if run.space || color.a == 0 {
                continue;
            }
            let Some(segment) = run
                .equation
                .as_ref()
                .map(|e| e.formula.tex())
                .or_else(|| line.line.run_text(run))
                .filter(|s| !s.trim().is_empty())
            else {
                continue;
            };
            let size = if run.script_size { style.map_or(run.size, |p| p.text.size) } else { run.size };
            let tenths = (size / self.view.styles().page.dpi * 720.).round() as u32;
            let face = Face { color, tenths, weight: run.weight, italic: run.italic };
            if self.seen.contains(&face) {
                continue;
            }
            self.seen.push(face);
            let span = run.span.and_then(|i| text?.spans.get(i as usize));
            let fg = blend(color, ground.paint);
            let accepted = self.policy.allow.iter().position(|a| {
                a.fg.is_none_or(|c| c == color || c == fg)
                    && a.bg.is_none_or(|c| c == ground.raw || c == ground.paint)
                    && a.style.as_ref().is_none_or(|id| {
                        self.label.as_ref().is_some_and(|(_, style)| style.as_deref() == Some(id))
                            || attrs.is_some_and(|p| p.get("style") == Some(id) || p.get("class") == Some(id))
                            || span.is_some_and(|s| {
                                s.attrs.get("style") == Some(id) || matches!(&s.role,Inline::Mark(k) if k.as_ref()==id)
                            })
                    })
            });
            let key = Key { face, ground: ground.paint, raw: ground.raw, accepted };
            if let Some(&i) = self.pairs.get(&key) {
                self.report.pairs[i].count += 1;
                continue;
            }
            let point = f64::from(tenths) / 10.;
            let a = self.color(fg);
            let b = self.color(ground.paint);
            let screen = ratio(a.screen, b.screen);
            let print = a.paper.zip(b.paper).map(|(x, y)| ratio(x, y));
            let lighter = a.paper.unwrap_or(a.screen) > b.paper.unwrap_or(b.screen);
            let reversed = self.policy.reversal(point, run.weight, run.italic, if lighter { b.inks } else { 0 });
            let own = span.is_some_and(|s| {
                s.marks.bold || s.marks.italic || matches!(s.role, Inline::Reference(_) | Inline::Link(_))
            });
            let sample = if own { segment } else { line.text() };
            let (excerpt, _) = super::super::reading::excerpt(sample.trim(), false);
            self.pairs.insert(key, self.report.pairs.len());
            self.report.pairs.push(ContrastPair {
                color: fg,
                background: ground.paint,
                raw_color: color,
                raw_background: ground.raw,
                size_pt: point,
                weight: run.weight,
                italic: run.italic,
                page,
                rect,
                source: match &self.label {
                    Some((source, _)) => *source,
                    None => owner.and_then(|f| self.view.line_source(f, line)),
                },
                text: excerpt.into(),
                count: 1,
                required: self.policy.level.threshold(point, run.weight),
                screen,
                print,
                reversed,
                accepted: accepted.map(|i| self.policy.allow[i].clone()),
            });
        }
    }

    /// The words on a picture, read on their plate or in their outline. What
    /// the picture itself shows under the others is not known.
    fn labels(&mut self, page: usize, image: &Image, map: Transform) {
        let Some(labels) = &image.labels else { return };
        for label in labels.items.iter() {
            let plate = label.plate.as_ref().and_then(|(_, paint)| over(None, paint.fill));
            let ground = plate.or_else(|| over(None, label.halo?.0));
            let rect = label.placement(image.bounds.origin()).then(map).bounds(label.extent());
            self.label = Some((self.view.label_source(labels.owner, label.index), label.style.clone()));
            for l in label.lines.iter() {
                self.line(page, None, l, rect, ground);
            }
        }
        self.label = None;
    }

    /// The box of a frame of a composed page, its tab and its title.
    fn panel(&mut self, page: &Page, frame: &ComposedFrame, fills: &mut Fills) {
        let Some(panel) = &frame.panel else { return };
        for s in panel.surfaces.iter() {
            fills.areas.push((frame.transform.bounds(s.bounds), Some(s.paint.fill)));
        }
        for l in panel.label.iter().chain(panel.title.iter()) {
            let r = frame.content_transform.bounds(l.advance_bounds());
            self.line(page.index, None, l, r, fills.at(r.center()));
        }
    }

    /// A part of the design of a heading or a box, on the parts before it.
    fn element(
        &mut self,
        page: usize,
        (owner, lines): (Option<&Fragment>, &[PlacedLine]),
        e: &HeadingElement,
        map: Transform,
        fills: &mut Fills,
    ) {
        let area = map.bounds(e.bounds);
        match &e.content {
            HeadingContent::Rule(c) => fills.areas.push((area, Some(*c))),
            HeadingContent::Box(p) => fills.areas.push((area, Some(p.fill))),
            HeadingContent::Image(_) => fills.areas.push((area, None)),
            HeadingContent::Drawing(shapes) => fills.drawing(shapes, map),
            HeadingContent::Text { lines: range, panel, .. } => {
                if let Some(p) = panel {
                    fills.areas.push((area, Some(p.fill)));
                }
                for l in &lines[range.clone()] {
                    let r = map.bounds(l.advance_bounds());
                    self.line(page, owner, l, r, fills.at(r.center()));
                }
            }
        }
    }

    fn page(&mut self, page: &Page, cancel: &CancellationToken) -> Result<()> {
        let paper = Ground { paint: blend(page.background, Color::WHITE), raw: page.background };
        let mut fills = Fills { paper, areas: vec![] };
        for decoration in page.decorations.iter() {
            match decoration {
                Decoration::Fill(rect, c) => fills.areas.push((*rect, Some(*c))),
                Decoration::Image(image) => fills.areas.push((image.bounds, None)),
                Decoration::Drawing(shapes) => fills.drawing(shapes, Transform::IDENTITY),
                Decoration::Text(l) => {
                    let r = l.advance_bounds();
                    self.line(page.index, None, l, r, fills.at(r.center()));
                }
            }
        }
        for layer in page.layers() {
            cancel.check()?;
            let f = match layer {
                Layer::Template(_) | Layer::Marks(_) => continue,
                Layer::Facing(frame) => {
                    self.panel(page, frame, &mut fills);
                    continue;
                }
                Layer::Panel(frame, _) => {
                    self.panel(page, frame, &mut fills);
                    continue;
                }
                Layer::Fragment(i) => {
                    let f = &page.fragments[i];
                    if let Some(band) = page.heading_band(i) {
                        for e in band.elements.iter() {
                            self.element(page.index, (Some(f), &f.lines), e, f.transform, &mut fills);
                        }
                        continue;
                    }
                    f
                }
            };
            if let Some(frame) = &f.callout {
                fills.areas.push((f.transform.bounds(frame.backing), Some(frame.paint.fill)));
                if let Some((r, paint)) = &frame.stripe {
                    fills.areas.push((f.transform.bounds(*r), Some(paint.fill)));
                }
                if let Some(tab) = &frame.label {
                    if let Some((r, c)) = tab.rule {
                        fills.areas.push((f.transform.bounds(r), Some(c)));
                    }
                    fills.areas.push((f.transform.bounds(tab.bounds), Some(tab.background)));
                }
                if let Some(art) = &frame.art {
                    for e in art.elements.iter() {
                        self.element(page.index, (None, &art.lines), e, f.transform, &mut fills);
                    }
                }
                for l in f.positioned_lines().skip(f.lines.len()) {
                    let r = f.transform.bounds(l.advance_bounds());
                    self.line(page.index, Some(f), l, r, fills.at(r.center()));
                }
            }
            let table = match f.object.as_deref() {
                Some(Object::Table(t)) => Some(t),
                Some(Object::Image(i)) => {
                    fills.areas.push((f.transform.bounds(i.bounds), None));
                    self.labels(page.index, i, f.transform);
                    None
                }
                Some(Object::Vector { bounds, .. }) => {
                    fills.areas.push((f.transform.bounds(*bounds), None));
                    None
                }
                _ => None,
            };
            let mut cells = table.into_iter().flat_map(|t| t.cells.iter()).peekable();
            for (i, l) in f.lines.iter().enumerate() {
                if i.is_multiple_of(256) {
                    cancel.check()?;
                }
                let r = f.transform.bounds(l.advance_bounds());
                let mut ground = fills.at(r.center());
                if matches!(l.role, LineRole::Cell(..)) {
                    while cells.peek().is_some_and(|c| c.lines.end <= i) {
                        cells.next();
                    }
                    if let Some(c) = cells.peek().filter(|c| c.lines.contains(&i)) {
                        ground = over(ground, c.fill);
                    }
                }
                self.line(page.index, Some(f), l, r, ground);
            }
        }
        Ok(())
    }
}
pub(super) fn collect(
    view: &Snapshot,
    policy: &Policy,
    transform: Option<&OutputTransform>,
    report: &mut ContrastReport,
    cancel: &CancellationToken,
) -> Result<()> {
    let mut scan = Scan {
        view,
        policy,
        transform,
        report,
        colors: HashMap::new(),
        pairs: HashMap::new(),
        seen: vec![],
        label: None,
    };
    for page in view.pages() {
        cancel.check()?;
        scan.page(page, cancel)?;
    }
    Ok(())
}
