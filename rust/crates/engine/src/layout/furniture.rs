//! Page masters, running text, rules and folios. Literal content and
//! repeating titles share shaped lines, even in a long publication.
use super::Plan;
use crate::{
    Alignment, Color, Composer, Line, Page, Rect, Result, WritingMode,
    style::dim,
    vdt::{Decoration, DecorationSource, LineRole, PlacedLine, RunningElement, RunningKind, RunningOwner},
};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The full printed prefix excludes the separator between prefix and title.
/// Empty pages may inherit this pair from either adjacent chapter.
#[derive(Clone, Default)]
pub(crate) struct RunningChapter {
    pub title: Arc<str>,
    pub number: Arc<str>,
}

/// Resolve a running heading or folio. A field value is always literal,
/// even when a title contains the spelling of another field.
pub(crate) fn running_text(
    template: &str,
    page: &str,
    total: &str,
    title: &str,
    chapter: &RunningChapter,
    author: &str,
    mark: Option<&crate::Part>,
) -> String {
    let mut out = String::with_capacity(template.len());
    for part in template.split_inclusive('}') {
        let running;
        if let Some((before, field)) = part.rsplit_once('{')
            && let Some(value) = match field {
                "pageNumber}" => Some(page),
                "pageCount}" | "totalPages}" | "bookTotalPages}" => Some(total),
                "title}" => Some(title),
                "chapterTitle}" | "h1}" => Some(chapter.title.as_ref()),
                "chapterNumber}" => Some(chapter.number.as_ref()),
                "partTitle}" => {
                    running = crate::markup::part::running(mark.map_or("", |p| p.title.as_ref()));
                    Some(running.as_ref())
                }
                "partNumber}" => Some(mark.map_or("", |p| p.number.as_ref())),
                "author}" => Some(author),
                _ => None,
            }
        {
            out.push_str(before);
            out.push_str(value);
        } else {
            out.push_str(part);
        }
    }
    out
}

fn covers(worker: &mut Composer, family: &str, weight: u16, italic: bool, text: &str) -> Result<bool> {
    let Some(font) = worker.fonts().select(family, weight, italic) else { return Ok(false) };
    let mut visible = false;
    for c in text.chars().filter(|&c| crate::quality::running::printable(c)) {
        if !worker.typesetter().has_glyph(font, c)? {
            return Ok(false);
        }
        visible = true;
    }
    Ok(visible)
}

fn inherit(worker: &mut Composer, styles: &crate::Styles, face: &mut crate::TextStyle, text: &str) -> Result<()> {
    let tag = crate::language::tag::normalized(&styles.locale);
    if matches!(crate::language::tag::parts(&tag).script, "" | "latn")
        && covers(worker, &face.family, face.weight, face.italic, text)?
    {
        return Ok(());
    }
    for candidate in styles.headings.first().into_iter().chain(std::iter::once(&styles.body)) {
        let candidate = &candidate.text;
        if !candidate.family.eq_ignore_ascii_case(&face.family)
            && covers(worker, &candidate.family, candidate.weight, face.italic, text)?
        {
            face.family = candidate.family.clone();
            face.weight = candidate.weight;
            break;
        }
    }
    Ok(())
}

#[derive(Clone)]
struct RunningLine {
    line: Arc<Line>,
    issues: Arc<[crate::quality::RunningFontIssue]>,
}

#[derive(Default)]
pub(super) struct Cache {
    lines: BTreeMap<(bool, usize, String, RunningOwner), RunningLine>,
    total: Option<(usize, String)>,
}
pub(super) fn anchor(container: Rect, edge: &str, width: f64, height: f64, dx: f64, dy: f64) -> Rect {
    let x = if edge.contains("left") {
        container.x
    } else if edge.contains("right") {
        container.right() - width
    } else {
        container.x + (container.width - width) * 0.5
    };
    let y = if edge.contains("top") {
        container.y
    } else if edge.contains("bottom") {
        container.bottom() - height
    } else {
        container.y + (container.height - height) * 0.5
    };
    Rect::new(x + dx, y + dy, width, height)
}

/// Enabled running matter in design order, including empty text fields.
/// Readers paint only occupied elements. A page-faithful editor can also
/// retain a blank title or running head for later editing.
pub(crate) struct Slot<'a> {
    pub definition: &'a serde_json::Value,
    pub source: DecorationSource,
    pub ordinal: usize,
    owner: RunningOwner,
    container: Rect,
    x: f64,
    y: f64,
}
impl Slot<'_> {
    fn element(&self, kind: RunningKind, bounds: Rect, decorations: std::ops::Range<usize>) -> RunningElement {
        RunningElement {
            source: self.source.clone(),
            owner: self.owner.clone(),
            ordinal: self.ordinal,
            kind,
            bounds,
            decorations,
            clip: false,
        }
    }
    pub fn bounds(&self, width: f64, height: f64) -> Rect {
        let edge = self.definition["placement"]["anchor"]["edge"].as_str().unwrap_or("center");
        anchor(self.container, edge, width, height, self.x, self.y)
    }
}
fn slot_settings<'a>(styles: &'a crate::Styles, page: &Page, header: bool) -> (&'a serde_json::Value, RunningOwner) {
    use crate::composed::Side;
    let key = if header { "header" } else { "footer" };
    if let Some(info) = &page.composed {
        let side = if info.half.is_some() {
            Side::Base
        } else if page.index.is_multiple_of(2) {
            Side::Recto
        } else {
            Side::Verso
        };
        if let Some(template) = styles.templates().resolve(&info.template, side) {
            let t = template.settings();
            if t[key] == false {
                return (&t[key], RunningOwner::Document);
            }
            if t[key].is_object() {
                let origin = t[if header { "headerPath" } else { "footerPath" }]
                    .as_str()
                    .map(Arc::from)
                    .unwrap_or_else(|| format!("{}/{key}", template.path()).into());
                return (&t[key], RunningOwner::Template(origin));
            }
        }
    }
    if let Some(s) = &page.section {
        let local = &styles.settings["headingStyles"][s.index][key];
        if local.is_object() {
            return (local, RunningOwner::Heading(s.index));
        }
    }
    (&styles.settings[key], RunningOwner::Document)
}

pub(crate) fn slots<'a>(
    styles: &'a crate::Styles,
    page: &Page,
    header: bool,
) -> impl Iterator<Item = Slot<'a>> + use<'a> {
    let area = page.content;
    let (section, owner) = slot_settings(styles, page, header);
    let odd = page.index.is_multiple_of(2);
    let first = page.index == 0;
    let container = if header {
        Rect::new(area.x, page.trim.y, area.width, area.y - page.trim.y)
    } else {
        Rect::new(area.x, area.bottom(), area.width, page.trim.bottom() - area.bottom())
    };
    section["elements"].as_array().into_iter().flatten().enumerate().filter_map(move |(ordinal, v)| {
        if section["enabled"] == false
            || v["enabled"] == false
            || v["parity"] == "odd" && !odd
            || v["parity"] == "even" && odd
            || v["hideOnFirstPage"] == true && first
        {
            return None;
        }
        let id = v["id"].as_str().map(Arc::from);
        let source = if header { DecorationSource::Header(id) } else { DecorationSource::Footer(id) };
        let offset = &v["placement"]["offset"];
        let px = |v: &serde_json::Value| dim(v, styles.page.dpi, styles.body.text.size, 0.);
        Some(Slot {
            definition: v,
            source,
            owner: owner.clone(),
            ordinal,
            container,
            x: px(&offset["x"]),
            y: px(&offset["y"]),
        })
    })
}

impl Cache {
    fn total(&mut self, digits: crate::DigitSystem, count: usize) -> &str {
        if self.total.as_ref().is_none_or(|(n, _)| *n != count) {
            self.total = Some((count, digits.format(count as i64, "decimal")));
        }
        &self.total.as_ref().unwrap().1
    }
    pub fn compose(
        &mut self,
        plan: &Plan<'_>,
        worker: &mut Composer,
        page: &mut Page,
        heading: &RunningChapter,
        total: usize,
    ) -> Result<Vec<(Decoration, DecorationSource)>> {
        let mut out = vec![];
        let mut running = vec![];
        let mut extra = Vec::new();
        let styles = plan.styles;
        let dpi = styles.page.dpi;
        let area = page.content;
        let settings = &styles.settings;
        let rule = &settings["layout"]["columnRule"];
        if rule["enabled"] == true {
            let thickness = dim(&rule["lineWidth"], dpi, styles.body.text.size, 1.0);
            let color = Color::read(&rule["color"], Color::BLACK);
            for pair in page.columns.windows(2) {
                if pair[0].spanning || pair[1].spanning || pair[0].band != pair[1].band || !pair[0].bounds.is_valid() {
                    continue;
                }
                let a = pair[0].bounds;
                let b = pair[1].bounds;
                let line = if styles.page.writing.vertical() {
                    Rect::new(a.x, (a.bottom() + b.y - thickness) / 2.0, a.width, thickness)
                } else {
                    Rect::new((a.right().min(b.right()) + a.x.max(b.x) - thickness) / 2.0, a.y, thickness, a.height)
                };
                out.push((Decoration::Fill(line, color), DecorationSource::ColumnRule))
            }
        }
        for header in [true, false] {
            for slot in slots(styles, page, header) {
                let v = slot.definition;
                let i = slot.ordinal;
                let p = &v["placement"];
                let px = |v: &serde_json::Value| dim(v, dpi, styles.body.text.size, 0.);
                if v["kind"] == "rule" {
                    let w = if p["size"]["width"] == "fill" { area.width } else { px(&p["size"]["width"]) };
                    let h = px(&v["thickness"]);
                    let b = slot.bounds(w, h);
                    if b.is_valid() {
                        running.push(slot.element(RunningKind::Rule, b, out.len()..out.len() + 1));
                        out.push((Decoration::Fill(b, Color::read(&v["color"], Color::BLACK)), slot.source))
                    }
                    continue;
                }
                if v["kind"] != "text" {
                    continue;
                }
                let title = plan
                    .chapters
                    .first()
                    .and_then(|c| c.front.metadata["title"].as_str())
                    .or_else(|| plan.doc.metadata()["title"].as_str())
                    .unwrap_or_default();
                let content = running_text(
                    v["content"].as_str().unwrap_or_default(),
                    &page.label,
                    self.total(styles.numerals, total),
                    title,
                    heading,
                    plan.doc.metadata()["author"].as_str().unwrap_or_default(),
                    page.part.as_deref(),
                );
                let mut content = content;
                if v["overflow"] == "wrap" {
                    content.truncate(content.trim_end().len());
                }
                if content.is_empty() {
                    continue;
                }
                let key = (header, i, content, slot.owner.clone());
                let entry = if let Some(line) = self.lines.get(&key) {
                    line.clone()
                } else {
                    let mut style = styles.body.overlay(v, &styles.page)?;
                    let authored = slot.owner != RunningOwner::Document
                        || !plan.doc.config()[if header { "header" } else { "footer" }].is_null();
                    if !authored {
                        inherit(worker, styles, &mut style.text, &key.2)?;
                    }
                    style.align = Alignment::Left;
                    style.first_indent = 0.0;
                    style.indent = 0.0;
                    style.inset = 0.0;
                    style.end_inset = None;
                    style.text.leading = style.text.size * v["lineHeight"].as_f64().unwrap_or(1.2).clamp(0.1, 10.0);
                    style.writing = WritingMode::Horizontal;
                    style.hyphenate = false;
                    style.runt.0 = 0.0;
                    let Some(line) = worker.mark(&key.2, &style, slot.container.width)? else { continue };
                    let issues =
                        crate::quality::running::inspect(&line, &style.text, &slot.source, worker.fonts(), authored);
                    if plan.strict
                        && issues.iter().any(|issue| {
                            matches!(
                                issue.problem,
                                crate::quality::RunningFontProblem::Family
                                    | crate::quality::RunningFontProblem::Missing
                            )
                        })
                    {
                        return Err(crate::Error::MissingFont(style.text.family.to_string()));
                    }
                    let line = RunningLine { line, issues };
                    if self.lines.len() < 2048 {
                        self.lines.insert(key, line.clone());
                    }
                    line
                };
                if !entry.issues.is_empty() {
                    // A long book can repeat a single header on every leaf.
                    // Share its record unless the same leaf has more issues.
                    if page.running_font_issues.is_empty() {
                        page.running_font_issues = entry.issues;
                    } else {
                        if extra.is_empty() {
                            extra.extend_from_slice(&page.running_font_issues);
                        }
                        extra.extend_from_slice(&entry.issues);
                    }
                }
                let line = entry.line;
                let bounds = slot.bounds(line.natural, line.height);
                running.push(slot.element(RunningKind::Text, bounds, out.len()..out.len() + 1));
                out.push((Decoration::Text(PlacedLine { bounds, line, role: LineRole::Generated }), slot.source));
            }
        }
        if !extra.is_empty() {
            page.running_font_issues = extra.into();
        }
        page.running = running.into();
        Ok(out)
    }
}
