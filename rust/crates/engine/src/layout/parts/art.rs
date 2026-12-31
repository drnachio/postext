//! Position a part heading without consuming its body frame.
use super::super::{
    Plan,
    design::{
        self, Label,
        art::{Layout, Placed, Source},
        geometry::{Frames, Order, Placement},
    },
    furniture::{Extent, PageTotals, RunningChapter, anchor, running_text},
};
#[cfg(feature = "publication")]
use crate::layout::headings::HeadingSource;
use crate::{
    Color, Composer, Diagnostic, Fragment, Page, ParagraphStyle, Part, PlacedLine, Rect, Result, Styles, Transform,
    article::Front,
    markup::Text,
    vdt::{
        ContentsDesign, ContentsEntry, HeadingContent, HeadingElement, HeadingText, PartBand, PartContent, PartElement,
        PartLeader, Role,
    },
};
use serde_json::Value;
use std::{ops::Range, sync::Arc};

pub(in crate::layout) struct Opening<'a> {
    pub page: &'a Page,
    pub total: Extent,
    pub chapter: &'a RunningChapter,
    pub plan: &'a Plan<'a>,
    pub row: Option<(&'a ContentsEntry, Rect)>,
}

/// The words of a part, for a design that is written for it.
struct Words<'a> {
    opening: &'a Opening<'a>,
    part: &'a Part,
}

impl Source for Words<'_> {
    fn label(&self, template: &str, _: bool, rich: bool) -> (Label, Option<Range<usize>>) {
        let mut label = self.opening.label(self.part, Some(template), false);
        if rich {
            label.rich();
        }
        (label, None)
    }
    fn palette(&self, color: &Value) -> Option<Arc<str>> {
        self.part.palette.get(color["paletteId"].as_str()?).cloned()
    }
}

/// The elements that are drawn without a design.
#[derive(Clone, Copy)]
enum Element<'a> {
    Opening,
    Title(&'a ParagraphStyle),
    Folio(&'a ParagraphStyle),
}

fn color(v: &Value, part: &Part, fallback: Color) -> Color {
    v["paletteId"]
        .as_str()
        .and_then(|id| part.palette.get(id))
        .and_then(|s| Color::from_hex(s))
        .unwrap_or_else(|| Color::read(v, fallback))
}

fn h1(styles: &Styles) -> &Value {
    let levels = styles.settings["headings"]["levels"].as_array();
    levels.and_then(|rows| rows.iter().find(|r| r["level"] == 1).or_else(|| rows.first())).unwrap_or(&Value::Null)
}

pub(super) fn separator<'a>(styles: &'a Styles, part: &Part) -> &'a str {
    if part.number.is_empty() {
        return "";
    }
    h1(styles)["numberSeparator"].as_str().unwrap_or(" ")
}

fn style(styles: &Styles, part: &Part, v: &Value) -> Result<ParagraphStyle> {
    let mut result = if v.is_null() {
        (*styles.headings[0]).clone()
    } else {
        let mut p = design::face(styles, v)?;
        p.text.color = color(&v["color"], part, p.text.color);
        p
    };
    let height = if v.is_null() {
        let h = &h1(styles)["lineHeight"];
        if h["unit"] == "em" { h["value"].as_f64() } else { None }
    } else {
        design::leading(v, &result)
    };
    design::configure(&mut result, height, styles.page.writing, v.is_null() || v["hyphenate"] == true);
    Ok(result)
}

/// The words of the row of a part in the contents as its design prints
/// them, their type and the box that stands beside them.
#[cfg(feature = "publication")]
pub(in crate::layout) fn row_look(
    source: HeadingSource<'_>,
    b: &crate::Block,
    entry: &ContentsEntry,
) -> Result<(String, ParagraphStyle, Option<Color>)> {
    let attr = |name: &str| b.attrs.get(name).map_or("", String::as_str);
    let part = Part {
        block: entry.target,
        opening: None,
        title: entry.title.clone(),
        title_range: 0..0,
        number: entry.number.clone(),
        palette: super::palette(attr("palette")),
        style: None,
    };
    let styles = source.styles;
    let settings = &source.doc.config()["toc"];
    let elements = settings["parts"]["design"]["elements"].as_array().map_or(&[][..], Vec::as_slice);
    let drawn = || elements.iter().filter(|e| e["enabled"] != false);
    let named = |e: &&Value| e["content"].as_str().is_some_and(|s| s.contains("{titleText}") || s.contains("{number"));
    let Some(element) = drawn().find(|e| e["kind"] == "text" && named(e)) else {
        let words = format!("{}{}{}", part.number, separator(styles, &part), part.title);
        let [title, _] = super::super::contents::divider_styles(styles, settings)?;
        return Ok((words, title, None));
    };
    let mut words = String::new();
    for piece in element["content"].as_str().unwrap_or_default().split_inclusive('}') {
        let (before, field) = piece.rsplit_once('{').unwrap_or((piece, ""));
        words.push_str(before);
        match field.trim_end_matches('}') {
            "number" => words.push_str(&part.number),
            "titleText" => words.push_str(&part.title),
            field => words.push_str(&design::number_field(field, part.numeric_value(), styles).unwrap_or_default()),
        }
    }
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let mark =
        drawn().filter(|e| e["kind"] == "box").map(|e| color(&e["style"]["backgroundColor"], &part, Color::CLEAR));
    Ok((words, style(styles, &part, element)?, mark.into_iter().find(|c| c.a > 0)))
}

impl Opening<'_> {
    fn label(&self, part: &Part, template: Option<&str>, divided: bool) -> Label {
        let styles = self.plan.styles;
        let mut result = Label::default();
        let title_field = |result: &mut Label| {
            if let Some((entry, _)) = self.row {
                result.literal(&entry.title);
            } else {
                result.title(&part.title, part.title_range.start);
            }
        };
        let Some(template) = template else {
            result.literal(&part.number);
            result.literal(separator(styles, part));
            title_field(&mut result);
            return result;
        };
        let number = part.numeric_value();
        let total = PageTotals::new(styles, self.total);
        let front = Front::new(self.plan.doc, self.plan.chapters.first().map(AsRef::as_ref), &styles.locale);
        for piece in template.split_inclusive('}') {
            let Some((before, field)) = piece.rsplit_once('{') else {
                result.escaped(piece, None);
                continue;
            };
            result.escaped(before, None);
            match field {
                "leader}" if self.row.is_some() => {
                    // Only the divided row knows the length available
                    // between the ends. Keep the token out of the label.
                    if divided {
                        result.leader.get_or_insert(result.text.len());
                    }
                    continue;
                }
                "number}" => {
                    result.literal(&part.number);
                    continue;
                }
                "titleText}" => {
                    title_field(&mut result);
                    continue;
                }
                _ => {
                    if let Some(value) = design::number_field(field.trim_end_matches('}'), number, styles) {
                        result.literal(&value);
                        continue;
                    }
                    let token = &piece[before.len()..];
                    result.literal(&running_text(
                        token,
                        self.row.map_or(&self.page.label, |(entry, _)| entry.label.as_deref().unwrap_or_default()),
                        &total,
                        &front,
                        self.chapter,
                        if self.row.is_some() { self.page.part.as_deref() } else { Some(part) },
                    ));
                    continue;
                }
            }
        }
        result
    }

    /// An element that stands for a design that is not written.
    fn element(
        &self,
        part: &Part,
        element: Element<'_>,
        worker: &mut Composer,
        lines: &mut Vec<PlacedLine>,
    ) -> Result<PartElement> {
        let styles = self.plan.styles;
        let axes = styles.page.page_to_flow(self.page.trim);
        let map = styles.page.flow_to_page(self.page.trim);
        let area = axes.bounds(self.row.map_or(self.page.content, |(_, b)| b));
        let own;
        let (id, edge, style, label, overflow) = match element {
            Element::Opening => {
                own = style(styles, part, &Value::Null)?;
                ("defaultPartOpener", "top-left", &own, self.label(part, None, false), "wrap")
            }
            Element::Title(style) => ("tocPartTitle", "left", style, self.label(part, None, false), "ellipsis-end"),
            Element::Folio(style) => {
                let mut label = Label::default();
                if let Some((entry, _)) = self.row {
                    label.literal(entry.label.as_deref().unwrap_or_default());
                }
                ("tocPartPage", "right", style, label, "clip")
            }
        };
        let (rows, cut) = design::lines(label, worker, style, area.width.max(0.01), overflow)?;
        let w = match element {
            Element::Opening => area.width,
            _ => rows.iter().map(|r| r.line.natural).fold(0., f64::max),
        };
        let bounds = anchor(area, edge, w, rows.len() as f64 * style.text.leading, 0., 0.);
        let first = lines.len();
        let mirror = styles.page.mirrored_flow;
        let room = design::TextBox { tracking: style.text.tracking, ..Default::default() };
        let blank = rows.iter().all(|r| r.line.text.is_empty());
        lines.extend(design::position(rows, &Value::Null, style.text.leading, bounds, map, mirror, room));
        Ok(PartElement {
            id: Some(id.into()),
            bounds: map.bounds(bounds),
            panel: None,
            href: None,
            effect: None,
            metadata: None,
            base: blank.then(|| Arc::new(style.text.clone())),
            content: PartContent::Text { lines: first..lines.len(), leader: None, cut, clip: overflow == "clip" },
        })
    }

    /// A row that a leader fills between its two ends.
    fn divided(
        &self,
        part: &Part,
        v: &Value,
        place: Placement,
        worker: &mut Composer,
    ) -> Result<Option<(Placed, PartLeader)>> {
        let styles = self.plan.styles;
        let down = !styles.page.writing.vertical() && v["writingMode"] == "vertical-rl";
        if self.row.is_none() || v["kind"] != "text" || down {
            return Ok(None);
        }
        let label = self.label(part, v["content"].as_str(), true);
        let Some(at) = label.leader else { return Ok(None) };
        let style = style(styles, part, v)?;
        let width = place.width.unwrap_or(place.room).max(0.01);
        let overflow = v["overflow"].as_str().unwrap_or("ellipsis-end");
        let division = design::Division { style: &style, styles, width, overflow, toc: &self.plan.doc.config()["toc"] };
        let (row, cut, leader) = division.shape(worker, &label, at)?;
        let bounds = place.rect(width, place.height.unwrap_or(style.text.leading));
        let map = styles.page.flow_to_page(self.page.trim);
        let mirror = styles.page.mirrored_flow;
        let room = design::TextBox { tracking: style.text.tracking, align: place.align, ..Default::default() };
        let lines: Vec<_> = design::position(vec![row], v, style.text.leading, bounds, map, mirror, room).collect();
        let content = HeadingContent::Text {
            origin: HeadingText::Generated,
            lines: 0..lines.len(),
            cut,
            clip: overflow == "clip",
            panel: None,
        };
        let element = HeadingElement {
            id: v["id"].as_str().unwrap_or_default().into(),
            bounds: map.bounds(bounds),
            source: None,
            metadata: None,
            href: None,
            ink: None,
            content,
            effect: None,
            base: None,
        };
        Ok(Some((Placed { bounds, family: None, element, lines, initial: None }, leader)))
    }

    /// The elements of a design that is written for the part.
    fn authored(
        &self,
        part: &Part,
        definitions: &[Value],
        worker: &mut Composer,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<(Vec<PartElement>, Vec<PlacedLine>)> {
        let page = &self.plan.styles.page;
        // The texts of a row are cut where those of a page are wrapped.
        let mut own;
        let defs = if self.row.is_some() {
            own = definitions.to_vec();
            for v in own.iter_mut().filter(|v| v["overflow"].is_null() && v["kind"] == "text") {
                v["overflow"] = "ellipsis-end".into();
            }
            &own[..]
        } else {
            definitions
        };
        let axes = page.page_to_flow(self.page.trim);
        let trim = axes.bounds(self.page.trim);
        let band = self.row.map_or(trim, |(_, b)| axes.bounds(b));
        let bleed = axes.bounds(self.page.bleed);
        let words = Words { opening: self, part };
        let layout = Layout {
            defs,
            title: None,
            source: &words,
            doc: self.plan.doc,
            styles: self.plan.styles,
            frames: Frames { band, page: trim, bleed, outer: None, start_right: false, dpi: page.dpi },
            projection: Some(page.flow_to_page(self.page.trim)),
            sheet: false,
            inherit: false,
        };
        let (first, odd) = (self.page.index + page.before == 0, page.recto(self.page.index));
        let order = Order::new(defs, |_, e| {
            e["enabled"] != false
                && !(first && e["hideOnFirstPage"] == true)
                && match e["parity"].as_str() {
                    Some("even") => !odd,
                    Some("odd") => odd,
                    _ => true,
                }
        });
        let mut boxes = vec![None; defs.len()];
        let mut placed: Vec<_> = defs.iter().map(|_| None).collect();
        for &i in &order.steps {
            let v = &defs[i];
            let place = || layout.frames.placement(v, |to| order.relative(to, &boxes));
            let item = match self.divided(part, v, place(), worker)? {
                Some((item, leader)) => Some((item, Some(leader))),
                None => layout.element(v, place(), worker)?.map(|item| (item, None)),
            };
            boxes[i] = item.as_ref().map(|(item, _)| item.bounds);
            if item.is_none() && v["kind"] != "image" {
                let mut d = Diagnostic::warning("part-element", format!("unsupported part element {}", v["kind"]));
                d.source = self.plan.chapters.get(part.block.chapter).and_then(|c| c.range(part.block.index));
                d.page = Some(self.page.index);
                diagnostics.push(d);
            }
            placed[i] = item;
        }
        let (mut lines, mut elements) = (vec![], vec![]);
        for (item, mut leader) in placed.into_iter().flatten() {
            let mut own = vec![];
            item.attach(&mut lines, &mut own);
            elements.extend(own.into_iter().map(|e| finished(e, leader.take())));
        }
        Ok((elements, lines))
    }

    pub(in crate::layout) fn compose(
        &self,
        worker: &mut Composer,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<(Fragment, Arc<PartBand>)> {
        let part = self.page.part_opener().expect("assigned opening");
        let styles = self.plan.styles;
        let authored = styles.settings["parts"]["design"]["elements"].as_array();
        let (elements, lines) = self.art(part, authored, worker, diagnostics)?;
        let bounds = elements.iter().map(|e| e.bounds).reduce(Rect::union).unwrap_or(self.page.content);
        let transform = Transform::IDENTITY;
        let b = self.plan.chapters[part.block.chapter].block(part.block.index).unwrap();
        let fragment = Fragment {
            hidden: false,
            block: part.block,
            role: Role::Heading(1),
            column: 0,
            bounds,
            transform,
            lines: lines.into(),
            first_line: 0,
            last: true,
            floating: false,
            language: styles.locale.clone(),
            anchor: b.attrs.get("id").map(|v| Arc::from(v.as_str())),
            opening: None,
            parent: None,
            callout: None,
            caption: None,
            caption_background: None,
            resource_note: None,
            generated: None,
            title: None,
            title_lines: [].into(),
            written: None,
            object: None,
        };
        let prefix = format!("{}{}", part.number, if part.title.is_empty() { "" } else { separator(styles, part) });
        let text = Text::part_title(&part.title, part.title_range.start).expanded(&prefix, &Default::default());
        let band = PartBand { fragment: 0, text, elements: elements.into() };
        Ok((fragment, Arc::new(band)))
    }

    fn art(
        &self,
        part: &Part,
        authored: Option<&Vec<Value>>,
        worker: &mut Composer,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<(Vec<PartElement>, Vec<PlacedLine>)> {
        if let Some(definitions) = authored.filter(|a| !a.is_empty()) {
            return self.authored(part, definitions, worker, diagnostics);
        }
        let mut elements = vec![];
        let mut lines = vec![];
        if self.row.is_some() {
            let styles = self.plan.styles;
            let [title, folio] = super::super::contents::divider_styles(styles, &self.plan.doc.config()["toc"])?;
            for item in [Element::Title(&title), Element::Folio(&folio)] {
                elements.push(self.element(part, item, worker, &mut lines)?);
            }
        } else {
            elements.push(self.element(part, Element::Opening, worker, &mut lines)?);
        }
        Ok((elements, lines))
    }
}

/// An element of a design among those of a part. A box of one colour keeps
/// it, and any other one its paint.
fn finished(e: HeadingElement, leader: Option<PartLeader>) -> PartElement {
    let mut under = None;
    let content = match e.content {
        HeadingContent::Text { lines, cut, clip, panel, .. } => {
            under = panel;
            PartContent::Text { lines, leader, cut, clip }
        }
        HeadingContent::Box(p) if p.radius == 0. && p.line().is_none() && p.shapes.is_empty() => {
            PartContent::Box(p.fill)
        }
        HeadingContent::Box(p) => PartContent::Panel(p),
        HeadingContent::Rule(color) => PartContent::Rule(color),
        HeadingContent::Image(image) => PartContent::Image(image),
        HeadingContent::Drawing(shapes) => PartContent::Drawing(shapes),
    };
    PartElement {
        id: Some(e.id).filter(|id| !id.is_empty()),
        bounds: e.bounds,
        panel: under,
        href: e.href,
        effect: e.effect,
        metadata: e.metadata,
        base: e.base,
        content,
    }
}

/// The design on the back of a part page, when that page has nothing else.
/// It is furniture: the part is read from its own page.
pub(in crate::layout) fn verso(
    plan: &Plan<'_>,
    worker: &mut Composer,
    page: &mut Page,
    chapter: &RunningChapter,
    total: Extent,
) -> Result<()> {
    use crate::vdt::{Decoration, DecorationSource};
    let authored = plan.styles.settings["parts"]["versoDesign"]["elements"].as_array().filter(|a| !a.is_empty());
    let before = page.index == 0 && plan.styles.start.after_part && plan.styles.settings["parts"]["page"] != false;
    let after = |p: &&Arc<Part>| before || p.opening.is_some_and(|opening| opening + 1 == page.index);
    let (Some(authored), Some(part)) = (authored, page.part.as_ref().filter(after).cloned()) else { return Ok(()) };
    if !page.fragments.is_empty() || page.composed.is_some() {
        return Ok(());
    }
    // Its pictures that cannot be drawn are reported with the settings.
    let mut unsupported = vec![];
    let opening = Opening { page, total, chapter, plan, row: None };
    let (elements, lines) = opening.art(&part, Some(authored), worker, &mut unsupported)?;
    let mut pieces = page.decorations.to_vec();
    let mut sources = page.decoration_sources.to_vec();
    for e in &elements {
        let from = pieces.len();
        pieces.extend(e.ink());
        if let PartContent::Text { lines: own, .. } = &e.content {
            pieces.extend(lines[own.clone()].iter().cloned().map(Decoration::Text));
        }
        sources.extend((from..pieces.len()).map(|_| DecorationSource::Part(e.id.clone())));
    }
    page.decorations = pieces.into();
    page.decoration_sources = sources.into();
    page.part_back = Some(Arc::new((elements, lines)));
    Ok(())
}

/// Keep the pagination placeholder and its target. The overlay has no
/// effect on the height of the continuation or the next row.
pub(in crate::layout) fn design_rows(
    plan: &Plan<'_>,
    worker: &mut Composer,
    page: &mut Page,
    chapter: &RunningChapter,
    total: Extent,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<()> {
    if !plan.outline.parted() || !page.fragments.iter().any(|f| f.contents_entry().is_some_and(|e| e.level == 0)) {
        return Ok(());
    }
    let authored = plan.doc.config()["toc"]["parts"]["design"]["elements"].as_array();
    for index in 0..page.fragments.len() {
        let f = &page.fragments[index];
        let Some(entry) = f.contents_entry().filter(|e| e.level == 0) else { continue };
        let mut part = match &entry.book {
            Some(row) => Arc::new(Part {
                block: entry.target,
                opening: None,
                title: entry.title.clone(),
                title_range: 0..0,
                number: entry.number.clone(),
                palette: row.palette.clone(),
                style: None,
            }),
            None => super::read(plan, entry.target, None)?,
        };
        if let Some(active) = page.part.as_ref() {
            for (key, color) in &active.palette {
                Arc::make_mut(&mut part).palette.entry(key.clone()).or_insert_with(|| color.clone());
            }
        }
        let slot = Opening { page, total, chapter, plan, row: Some((entry, f.bounds)) };
        let (elements, lines) = slot.art(&part, authored, worker, diagnostics)?;
        let design = ContentsDesign { elements: elements.into(), lines: lines.into() };
        let f = &mut Arc::make_mut(&mut page.fragments)[index];
        let generated = f.generated.as_mut().expect("contents row");
        Arc::make_mut(generated).design = Some(Arc::new(design));
    }
    Ok(())
}
