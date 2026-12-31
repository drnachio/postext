mod printed;
use super::{Check, Level, Limits, PreflightIssue, Scan};
use crate::{
    CancellationToken, Color, Page, PlacedLine, Rect, Result, SourceRange, Transform,
    vdt::{Decoration, DecorationSource, Image, LineRole, Object, Role},
};
use std::{borrow::Cow, collections::HashSet};
pub(super) fn excerpt(s: &str) -> String {
    let s = s.trim();
    let mut remaining = 40;
    s.chars()
        .take_while(|c| {
            remaining -= c.len_utf16() as i32;
            remaining >= 0
        })
        .collect()
}
fn gaps(trim: Rect, r: Rect) -> [(f64, &'static str); 4] {
    [
        (r.y - trim.y, "top"),
        (trim.right() - r.right(), "right"),
        (trim.bottom() - r.bottom(), "bottom"),
        (r.x - trim.x, "left"),
    ]
}
fn closest(trim: Rect, r: Rect) -> (f64, &'static str) {
    gaps(trim, r).into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
}
struct Margin<'a, S> {
    element: &'static str,
    part: &'static str,
    rect: Rect,
    source: S,
    text: Option<Cow<'a, str>>,
    id: Option<&'a str>,
}
struct State<'a> {
    page: &'a Page,
    number: usize,
    limits: Limits,
    small: HashSet<(Color, u64)>,
    trim: Rect,
}
/// Keep one nearest hit for each element and part in encounter order.
/// The interchange and the typed document address their sources differently.
struct Margins<'a, S> {
    trim: Rect,
    limits: Limits,
    hits: Vec<(f64, Margin<'a, S>, &'static str)>,
}
impl<'a, S> Margins<'a, S> {
    fn new(trim: Rect, limits: Limits) -> Self {
        Self { trim, limits, hits: Vec::new() }
    }

    fn note(&mut self, hit: Margin<'a, S>) {
        let t = self.trim;
        if self.limits.office <= 0. || !t.intersects(hit.rect) {
            return;
        }
        let (d, edge) = closest(t, hit.rect);
        if d >= self.limits.office - 1e-6 {
            return;
        }
        if let Some(old) = self.hits.iter_mut().find(|(_, m, _)| hit.element == m.element && hit.part == m.part) {
            if d < old.0 {
                *old = (d, hit, edge)
            }
        } else {
            self.hits.push((d, hit, edge))
        }
    }
    fn finish(self, number: usize, mut emit: impl FnMut(PreflightIssue, S)) {
        for (d, hit, edge) in self.hits {
            let decorative =
                matches!(hit.element, "header" | "footer" | "openerBand" | "lineNumbers" | "decoration" | "overlay")
                    && matches!(hit.part, "image" | "box" | "path");
            let check = Check::OfficeMargin {
                element: hit.element,
                part: hit.part,
                edge,
                distance: self.limits.mm(d.max(0.)),
                minimum: self.limits.mm(self.limits.office),
                text: hit.text.as_deref().map(excerpt),
                id: hit.id.map(str::to_owned),
            };
            emit(
                PreflightIssue::new(check, if decorative { Level::Info } else { Level::Warning }, number)
                    .at(Some(hit.rect), None),
                hit.source,
            )
        }
    }
}
impl Scan<'_> {
    fn text(&mut self, s: &mut State<'_>, l: &PlacedLine, source: Option<SourceRange>, absolute: bool, design: bool) {
        let r = absolute.then_some(l.bounds);
        for run in l.line.runs.iter() {
            let part = if let Some(eq) = &run.equation {
                eq.formula.tex()
            } else if design {
                l.text()
            } else {
                &l.line.text[run.text.clone()]
            };
            if run.space || part.trim().is_empty() {
                continue;
            }
            // The 1.x preflight sees the segment's base color. Display
            // list emphasis may override it later during painting.
            let c = if self.options.painted_colors { run.color } else { l.line.base_color }.opaque();
            let count = if self.cmyk || run.size < self.limits.small - 1e-6 { self.color(c, s.page, r) } else { 0 };
            if run.size < self.limits.small - 1e-6 && count > 1 && (design || s.small.insert((c, run.size.to_bits()))) {
                let check = Check::SmallProcessText {
                    size: self.limits.pt(run.size, 10.),
                    inks: count,
                    color: c,
                    text: excerpt(part),
                };
                self.report.issues.push(PreflightIssue::new(check, Level::Warning, s.number).at(r, source))
            }
            if design {
                break;
            }
        }
    }
    fn near(&mut self, s: &State<'_>, r: Rect) {
        let l = self.limits;
        if l.snap <= 0. {
            return;
        }
        let edges = gaps(s.trim, r);
        for i in [3, 0, 1, 2] {
            let (d, edge) = edges[i];
            if d > l.dpi * 0.1 / 25.4 && d < l.snap {
                self.report.issues.push(
                    PreflightIssue::new(Check::NearTrim { gap: l.mm(d), edge }, Level::Warning, s.number)
                        .at(Some(r), None),
                );
                return;
            }
        }
    }
    fn rule(&mut self, s: &State<'_>, width: f64, color: Color, r: Rect) {
        if width <= 0. || color.a == 0 {
            return;
        }
        if width < self.limits.rule - 1e-6 {
            let check = Check::ThinRule {
                width: self.limits.pt(width, 100.),
                minimum: self.limits.pt(self.limits.rule, 100.),
                color,
            };
            self.report.issues.push(PreflightIssue::new(check, Level::Warning, s.number).at(Some(r), None))
        }
        if self.cmyk {
            self.color(color, s.page, Some(r));
        }
    }
    /// The words on a picture: their type, their inks, the lines that join
    /// them to their points and their distance to the edge of the sheet.
    fn labels(&mut self, s: &mut State<'_>, img: &Image, map: Transform) {
        let Some(labels) = &img.labels else { return };
        let origin = img.bounds.origin();
        for label in labels.items.iter() {
            let source = self.view.label_source(labels.owner, label.index);
            for l in label.lines.iter() {
                self.text(s, l, source, false, false);
            }
            if self.cmyk {
                let plate = label.plate.iter().flat_map(|(_, paint)| {
                    [Some(paint.fill), (paint.border > 0.).then_some(paint.stroke)].into_iter().flatten()
                });
                for c in label.halo.map(|h| h.0).into_iter().chain(plate).filter(|c| c.a > 0) {
                    self.color(c, s.page, None);
                }
            }
            let place = Transform::translation(origin).then(map);
            for shape in label.leader.iter() {
                if let (Some(pen), Some(r)) = (shape.line(), shape.bounds()) {
                    self.rule(s, pen.width, pen.color, place.bounds(r));
                }
            }
            let rect = label.placement(origin).then(map).bounds(label.extent());
            let limits = self.limits;
            let (d, _) = closest(s.trim, rect);
            if d < limits.safe - 1e-6 && d > -limits.safe {
                let words: Vec<_> = label.lines.iter().map(PlacedLine::text).collect();
                let check = Check::SafeZone {
                    distance: limits.mm(d.max(0.)),
                    minimum: limits.mm(limits.safe),
                    text: excerpt(&words.join(" ")),
                };
                self.report.issues.push(PreflightIssue::new(check, Level::Warning, s.number).at(Some(rect), source));
            }
        }
    }
    pub(super) fn page(&mut self, p: &Page, cancel: &CancellationToken) -> Result<()> {
        let limits = self.limits;
        let mut s =
            State { page: p, number: p.index + self.options.page_offset, limits, small: HashSet::new(), trim: p.trim };
        let mut office = Margins::new(p.trim, limits);
        for f in p.fragments.iter().filter(|f| !f.floating).chain(p.floats()) {
            cancel.check()?;
            if matches!(f.role, Role::Note(_)) && !self.options.all_rules {
                continue;
            }
            let source = self.view.source(f.block);
            let mut worst: Option<(f64, &PlacedLine)> = None;
            for l in f.painted_lines() {
                if matches!(l.role, LineRole::Cell(..) | LineRole::Marker | LineRole::Annotation)
                    || l.text().trim().is_empty()
                {
                    continue;
                }
                let absolute = !matches!(l.role, LineRole::Caption | LineRole::ResourceNote);
                self.text(&mut s, l, source, absolute, false);
                if absolute && f.object.is_none() {
                    let (d, _) = closest(s.trim, l.bounds);
                    if d < limits.safe - 1e-6 && d > -limits.safe && worst.is_none_or(|(old, _)| d < old) {
                        worst = Some((d, l))
                    }
                    office.note(Margin {
                        element: "text",
                        part: "text",
                        rect: l.bounds,
                        source,
                        text: Some(l.text().into()),
                        id: None,
                    });
                }
            }
            if let Some((d, l)) = worst {
                let check = Check::SafeZone {
                    distance: limits.mm(d.max(0.)),
                    minimum: limits.mm(limits.safe),
                    text: excerpt(l.text()),
                };
                self.report
                    .issues
                    .push(PreflightIssue::new(check, Level::Warning, s.number).at(Some(l.bounds), source));
            }
            if let Some(o) = f.object.as_deref() {
                let (part, id) = match o {
                    Object::Comic(_) => ("comic", None),
                    Object::Image(img) => {
                        self.image(p, img, f.transform, source)?;
                        self.labels(&mut s, img, f.transform);
                        if img.svg.is_none() && !img.file.as_deref().is_some_and(|f| f.ends_with(".svg")) {
                            self.near(&s, f.transform.bounds(img.bounds))
                        }
                        ("image", Some(img.id.as_ref()))
                    }
                    Object::Table(t) => {
                        if let crate::vdt::TableRules::Booktabs(rules) = &t.rules {
                            for &rule in rules.iter() {
                                self.rule(&s, rule.height, t.stroke, f.transform.bounds(rule));
                            }
                        } else {
                            self.rule(&s, t.stroke_width, t.stroke, f.transform.bounds(t.bounds));
                        }
                        for image in t.cells.iter().filter_map(|cell| cell.image.as_deref()) {
                            self.image(p, image, f.transform, source)?;
                        }
                        ("table", f.anchor.as_deref())
                    }
                    Object::Vector { .. } => ("image", f.anchor.as_deref()),
                };
                office.note(Margin { element: "figure", part, rect: f.page_bounds(), source, text: None, id });
            }
        }
        let mut columns = false;
        for (item, origin) in p.decorations.iter().zip(p.decoration_sources.iter()) {
            let (element, id) = match origin {
                DecorationSource::Header(id) => ("header", id.as_deref()),
                DecorationSource::Footer(id) => ("footer", id.as_deref()),
                DecorationSource::Template { id, .. } => ("decoration", id.as_deref()),
                DecorationSource::LineNumber => ("lineNumber", None),
                DecorationSource::Onward => ("callout", None),
                DecorationSource::Part(id) => ("part", id.as_deref()),
                DecorationSource::ColumnRule | DecorationSource::NoteRule => {
                    let column = *origin == DecorationSource::ColumnRule;
                    if self.options.all_rules
                        && (!columns || !column)
                        && let Decoration::Fill(r, c) = item
                    {
                        self.rule(&s, r.width.min(r.height), *c, if column { p.content } else { *r });
                        columns |= column;
                    }
                    continue;
                }
            };
            let (part, rect, text) = match item {
                Decoration::Text(l) => {
                    if l.text().trim().is_empty() {
                        continue;
                    }
                    self.text(&mut s, l, None, true, true);
                    ("text", l.bounds, Some(l.text()))
                }
                Decoration::Fill(r, c) => {
                    if c.a == 0 {
                        continue;
                    }
                    self.rule(&s, r.width.min(r.height), *c, *r);
                    ("rule", *r, None)
                }
                Decoration::Drawing(shapes) => {
                    let mut lined = false;
                    for shape in shapes.iter() {
                        let rect = shape.bounds().unwrap_or_default();
                        if let Some(pen) = shape.line() {
                            self.rule(&s, pen.width, pen.color, rect);
                            lined = true;
                        }
                        if let Some(ink) = shape.fill.as_ref().filter(|ink| !ink.is_clear()) {
                            if self.cmyk {
                                self.color(ink.color(), p, Some(rect));
                            }
                            self.near(&s, rect);
                        }
                    }
                    (if lined { "rule" } else { "path" }, crate::paint::area(shapes), None)
                }
                Decoration::Image(img) => {
                    self.image(p, img, crate::Transform::IDENTITY, None)?;
                    self.near(&s, img.bounds);
                    ("image", img.bounds, None)
                }
            };
            office.note(Margin { element, part, rect, text: text.map(Cow::Borrowed), id, source: None });
        }
        office.finish(s.number, |mut issue, source| {
            issue.source = source;
            self.office.push(issue);
        });
        Ok(())
    }
}
