//! Position a part heading without consuming its body frame.
use super::super::{
    Plan,
    design::{self, Label},
    furniture::{RunningChapter, anchor, running_text},
};
use crate::{
    Alignment, Color, Composer, Diagnostic, Fragment, Page, ParagraphStyle, Part, PlacedLine, Rect, Result, Styles,
    Transform,
    markup::Text,
    style::dim,
    vdt::{ContentsDesign, ContentsEntry, LineRole, PartBand, PartContent, PartElement, Role},
};
use serde_json::Value;
use std::sync::Arc;

pub(in crate::layout) struct Opening<'a> {
    pub page: &'a Page,
    pub total: usize,
    pub chapter: &'a RunningChapter,
    pub plan: &'a Plan<'a>,
    pub row: Option<(&'a ContentsEntry, Rect)>,
}

#[derive(Clone, Copy)]
enum Element<'a> {
    Authored(&'a Value),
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

fn separator<'a>(styles: &'a Styles, part: &Part) -> &'a str {
    if part.number.is_empty() {
        return "";
    }
    h1(styles)["numberSeparator"].as_str().unwrap_or(" ")
}

fn style(styles: &Styles, part: &Part, v: &Value) -> Result<ParagraphStyle> {
    let mut result = if v.is_null() {
        (*styles.headings[0]).clone()
    } else {
        // A design slot has its own face, size and color defaults.
        // Body overrides (including tracking) must stay in the frame.
        let mut base = (*styles.body).clone();
        let text = &mut base.text;
        text.family = "EB Garamond".into();
        text.size = styles.page.dpi * 8. / 72.;
        text.color = Color::BLACK;
        text.weight = 400;
        text.italic = false;
        text.tracking = 0.;
        text.word_spacing = 0.;
        let mut p = base.overlay(v, &styles.page)?;
        p.text.color = color(&v["color"], part, p.text.color);
        p
    };
    let height = if v.is_null() {
        let h = &h1(styles)["lineHeight"];
        if h["unit"] == "em" { h["value"].as_f64() } else { None }
    } else {
        let h = &v["lineHeight"];
        if h.is_object() {
            Some(dim(h, styles.page.dpi, result.text.size, result.text.size * 1.2) / result.text.size)
        } else {
            h.as_f64().or_else(|| h.as_str()?.parse().ok())
        }
    };
    result.text.leading = result.text.size * height.unwrap_or(1.2).clamp(0.1, 10.);
    result.align = Alignment::Left;
    result.first_indent = 0.;
    result.indent = 0.;
    result.inset = 0.;
    result.end_inset = None;
    result.writing = styles.page.writing;
    result.hyphenate = v.is_null() || v["hyphenate"] == true;
    result.runt.0 = 0.;
    result.optimal = false;
    result.text.bold_color = result.text.color;
    result.text.italic_color = result.text.color;
    Ok(result)
}

impl Opening<'_> {
    fn label(&self, part: &Part, v: &Value) -> Label {
        let styles = self.plan.styles;
        let mut result = Label::default();
        let title_field = |result: &mut Label| {
            if let Some((entry, _)) = self.row {
                result.literal(&entry.title);
            } else {
                result.title(&part.title, part.title_range.start);
            }
        };
        if v.is_null() {
            result.literal(&part.number);
            result.literal(separator(styles, part));
            title_field(&mut result);
            return result;
        }
        let number = part.numeric_value();
        let total = styles.numerals.format(self.total as i64, "decimal");
        let meta = self.plan.doc.metadata();
        let title = self
            .plan
            .chapters
            .first()
            .and_then(|c| c.front.metadata["title"].as_str())
            .or_else(|| meta["title"].as_str())
            .unwrap_or_default();
        let author = meta["author"].as_str().unwrap_or_default();
        let template = v["content"].as_str().unwrap_or_default();
        for piece in template.split_inclusive('}') {
            let Some((before, field)) = piece.rsplit_once('{') else {
                result.literal(piece);
                continue;
            };
            result.literal(before);
            let format = match field {
                "leader}" if self.row.is_some() => {
                    // Vertical and turned text use the ordinary label
                    // path and discard the fill marker.
                    if !styles.page.writing.vertical() && v["writingMode"] != "vertical-rl" {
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
                "numberDecimal}" => "decimal",
                "numberRoman}" => "upper-roman",
                "numberRomanLower}" => "lower-roman",
                "numberAlpha}" => "upper-alpha",
                "numberAlphaLower}" => "lower-alpha",
                "numberHan}" => {
                    if styles.locale.starts_with("ja") {
                        "japanese-informal"
                    } else {
                        "simp-chinese-informal"
                    }
                }
                _ => {
                    let token = &piece[before.len()..];
                    result.literal(&running_text(
                        token,
                        self.row.map_or(&self.page.label, |(entry, _)| entry.label.as_deref().unwrap_or_default()),
                        &total,
                        title,
                        self.chapter,
                        author,
                        if self.row.is_some() { self.page.part.as_deref() } else { Some(part) },
                    ));
                    continue;
                }
            };
            if let Some(n) = number {
                result.literal(&styles.numerals.format(n, format));
            }
        }
        result
    }

    fn element(
        &self,
        part: &Part,
        element: Element<'_>,
        worker: &mut Composer,
        lines: &mut Vec<PlacedLine>,
    ) -> Result<Option<PartElement>> {
        let styles = self.plan.styles;
        let v = match element {
            Element::Authored(v) => v,
            _ => &Value::Null,
        };
        let axes = styles.page.page_to_flow(self.page.trim);
        let page = axes.bounds(self.page.trim);
        let body = axes.bounds(self.page.content);
        let dpi = styles.page.dpi;
        let p = &v["placement"];
        let preferred = &p["size"];
        let px = |d: &Value| dim(d, dpi, styles.body.text.size, 0.);
        let area = self.row.map_or(page, |(_, b)| axes.bounds(b));
        let (container, edge, x, y, id) = if matches!(element, Element::Title(_)) {
            (area, "left", 0., 0., Some("tocPartTitle".into()))
        } else if matches!(element, Element::Folio(_)) {
            (area, "right", 0., 0., Some("tocPartPage".into()))
        } else if v.is_null() {
            (body, "top-left", 0., 0., Some("defaultPartOpener".into()))
        } else {
            let container = match p["anchor"]["to"].as_str() {
                Some("content" | "contentArea") => body,
                Some("page" | "trim") => page,
                _ => area,
            };
            (
                container,
                p["anchor"]["edge"].as_str().unwrap_or("top-left"),
                px(&p["offset"]["x"]),
                px(&p["offset"]["y"]),
                v["id"].as_str().map(Arc::from),
            )
        };
        let resolve = |field: &str, full: f64| {
            let d = &preferred[field];
            if d == "fill" {
                Some(full)
            } else if d.is_number() || d.is_object() {
                Some(px(d).max(0.))
            } else {
                None
            }
        };
        let width =
            if matches!(element, Element::Opening) { Some(body.width) } else { resolve("width", container.width) };
        let height = resolve("height", container.height);
        let bounds = |w, h| anchor(container, edge, w, h, x, y);
        let kind = v["kind"].as_str().unwrap_or_default();
        if kind == "box" {
            let bounds = bounds(width.unwrap_or(container.width), height.unwrap_or(container.height));
            let ink = color(&v["style"]["backgroundColor"], part, Color::CLEAR);
            return Ok(Some(PartElement { id, bounds, content: PartContent::Box(ink) }));
        }
        if kind == "rule" {
            let stroke = dim(&v["thickness"], dpi, styles.body.text.size, dpi / 144.);
            let bounds = if v["direction"] == "vertical" {
                bounds(stroke, height.unwrap_or(container.height))
            } else {
                bounds(width.unwrap_or(container.width), stroke)
            };
            let ink = color(&v["color"], part, Color::BLACK);
            return Ok(Some(PartElement { id, bounds, content: PartContent::Rule(ink) }));
        }
        if !v.is_null() && kind != "text" {
            return Ok(None);
        }
        let default = if self.row.is_some() { "ellipsis-end" } else { "wrap" };
        let own;
        let (style, label, overflow) = match element {
            Element::Title(style) => (style, self.label(part, v), "ellipsis-end"),
            Element::Folio(style) => {
                let mut label = Label::default();
                if let Some((entry, _)) = self.row {
                    label.literal(entry.label.as_deref().unwrap_or_default());
                }
                (style, label, "clip")
            }
            _ => {
                own = style(styles, part, v)?;
                (&own, self.label(part, v), v["overflow"].as_str().unwrap_or(default))
            }
        };
        let room = width.unwrap_or(container.width).max(0.01);
        let (rows, truncated, leader) = if let Some(at) = label.leader {
            let division =
                design::Division { style, styles, width: room, overflow, toc: &self.plan.doc.config()["toc"] };
            let (line, truncated, leader) = division.shape(worker, &label, at)?;
            (vec![line], truncated, Some(leader))
        } else {
            let (lines, truncated) = design::lines(label, worker, style, room, overflow)?;
            (lines, truncated, None)
        };
        let h = rows.len() as f64 * style.text.leading;
        let w = rows.iter().map(|r| r.line.natural).fold(0., f64::max);
        let bounds = bounds(width.unwrap_or(w), height.unwrap_or(h));
        let align = match v["align"].as_str() {
            Some("center") => 0.5,
            None if !v.is_null() => 0.5,
            Some("right" | "end") => 1.,
            _ => 0.,
        };
        let top = bounds.y
            + match v["verticalAlign"].as_str() {
                None | Some("middle" | "center") => (bounds.height - h) / 2.,
                Some("bottom") => bounds.height - h,
                _ => 0.,
            };
        let first = lines.len();
        for (i, row) in rows.into_iter().enumerate() {
            let mut line = row.line;
            let l = Arc::make_mut(&mut line);
            l.alignment = (bounds.width - l.natural) * align;
            l.measure = bounds.width;
            l.baseline = style.text.leading * if l.writing.vertical() { 0.5 } else { 0.8 };
            l.height = style.text.leading;
            let rect = Rect::new(bounds.x, top + i as f64 * l.height, l.natural, l.height);
            // Project rectangles, never reflect glyph outlines. A
            // vertical line already shapes in its physical writing mode.
            let rect = styles.page.flow_to_page(self.page.trim).bounds(rect);
            if styles.page.mirrored_flow {
                l.alignment = -l.alignment;
            }
            let role = if row.editable { LineRole::Body } else { LineRole::Generated };
            lines.push(PlacedLine { bounds: rect, line, role });
        }
        Ok(Some(PartElement {
            id,
            bounds,
            content: PartContent::Text { lines: first..lines.len(), leader, truncated },
        }))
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
        let styles = self.plan.styles;
        let mut elements = vec![];
        let mut lines = vec![];
        let odd = self.page.index.is_multiple_of(2);
        if let Some(definitions) = authored.filter(|a| !a.is_empty()) {
            for v in definitions {
                if v["enabled"] == false || (v["parity"] == "odd" && !odd) || (v["parity"] == "even" && odd) {
                    continue;
                }
                if let Some(element) = self.element(part, Element::Authored(v), worker, &mut lines)? {
                    elements.push(element);
                } else {
                    let mut d = Diagnostic::warning("part-element", format!("unsupported part element {}", v["kind"]));
                    d.source = self.plan.chapters[part.block.chapter].range(part.block.index);
                    d.page = Some(self.page.index);
                    diagnostics.push(d);
                }
            }
        } else if self.row.is_some() {
            let [title, folio] = super::super::contents::divider_styles(styles, &self.plan.doc.config()["toc"])?;
            for item in [Element::Title(&title), Element::Folio(&folio)] {
                elements.extend(self.element(part, item, worker, &mut lines)?);
            }
        } else {
            elements.extend(self.element(part, Element::Opening, worker, &mut lines)?);
        }
        let map = styles.page.flow_to_page(self.page.trim);
        for element in &mut elements {
            element.bounds = map.bounds(element.bounds);
        }
        Ok((elements, lines))
    }
}

/// Keep the pagination placeholder and its target. The overlay has no
/// effect on the height of the continuation or the next row.
pub(in crate::layout) fn design_rows(
    plan: &Plan<'_>,
    worker: &mut Composer,
    page: &mut Page,
    chapter: &RunningChapter,
    total: usize,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<()> {
    if plan.outline.parts.is_empty() || !page.fragments.iter().any(|f| f.contents_entry().is_some_and(|e| e.level == 0))
    {
        return Ok(());
    }
    let authored = plan.doc.config()["toc"]["parts"]["design"]["elements"].as_array();
    for index in 0..page.fragments.len() {
        let f = &page.fragments[index];
        let Some(entry) = f.contents_entry().filter(|e| e.level == 0) else { continue };
        let mut part = super::read(plan, entry.target, None)?;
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
