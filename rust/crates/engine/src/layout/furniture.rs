//! Page masters, running text, rules and folios. Literal content and
//! repeating titles share shaped lines, even in a long publication.
pub(super) mod artwork;
mod geometry;
mod section;
mod typeset;
use super::Plan;
use crate::{
    Color, Composer, DesignRole, Page, Rect, Result,
    article::Front,
    style::dim,
    vdt::{Decoration, DecorationSource, RunningElement, RunningKind, RunningOwner},
};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The full printed prefix excludes the separator between prefix and title.
/// Empty pages may inherit this pair from either adjacent chapter.
#[derive(Clone, Debug, Default)]
pub(crate) struct RunningChapter {
    pub title: Arc<str>,
    pub number: Arc<str>,
}

impl<'a> Plan<'a> {
    pub(super) fn design_role(&self, page: &Page) -> DesignRole<'a> {
        DesignRole::classify(page, self.doc, self.styles, |id| self.chapters.get(id.chapter)?.block(id.index))
    }
}

/// Inputs read by page furniture. They never require the measured
/// paragraph list, cross-reference map or the rest of the flow plan.
pub(super) struct Design<'a> {
    doc: &'a crate::Document,
    styles: &'a crate::Styles,
    strict: bool,
    front: Front<'a>,
    role: DesignRole<'a>,
    opener: Option<(usize, u8, &'a str)>,
}

impl<'a> Design<'a> {
    pub(super) fn page(plan: &Plan<'a>, page: &Page) -> Self {
        Self {
            doc: plan.doc,
            styles: plan.styles,
            strict: plan.strict,
            front: Front::new(plan.doc, plan.chapters.first().map(AsRef::as_ref), &plan.styles.locale),
            role: plan.design_role(page),
            opener: section::opener(plan, page),
        }
    }

    /// The entry proof excludes section or heading changes on the new
    /// sheet. An inline body edit cannot change the first chapter preamble.
    pub(super) fn retained(doc: &'a crate::Document, prior: &'a crate::Snapshot, strict: bool) -> Self {
        Self {
            doc,
            styles: prior.styles(),
            strict,
            front: Front::new(doc, prior.chapter(0), &prior.styles().locale),
            role: DesignRole::Body,
            opener: None,
        }
    }
}

fn field(element: &serde_json::Value) -> &str {
    let key = if element["kind"] == "image" { "resourceId" } else { "content" };
    element[key].as_str().unwrap_or_default()
}

pub(super) fn needs_total(element: &serde_json::Value) -> bool {
    let value = field(element);
    ["{pageCount}", "{totalPages}", "{bookTotalPages}"].iter().any(|token| value.contains(token))
}

/// A later physical side can activate a slot that has never been painted.
/// Check the definitions, including the inactive side of the current page.
pub(super) fn depends_on_total(styles: &crate::Styles) -> bool {
    ["header", "footer"].iter().any(|&k| {
        let policy = &styles.settings[k];
        policy["enabled"] != false
            && policy["elements"]
                .as_array()
                .is_some_and(|elements| elements.iter().any(|v| v["enabled"] != false && needs_total(v)))
    })
}

/// Resolve a running heading or folio. A field value is always literal,
/// even when a title contains the spelling of another field.
pub(crate) fn running_text(
    template: &str,
    page: &str,
    total: &str,
    front: &Front<'_>,
    chapter: &RunningChapter,
    mark: Option<&crate::Part>,
) -> String {
    let mut out = String::with_capacity(template.len());
    for part in template.split_inclusive('}') {
        let running;
        let value;
        if let Some((before, field)) = part.rsplit_once('{')
            && let Some(value) = match field {
                "pageNumber}" => Some(page),
                "pageCount}" | "totalPages}" | "bookTotalPages}" => Some(total),
                "chapterTitle}" | "h1}" => Some(chapter.title.as_ref()),
                "chapterNumber}" => Some(chapter.number.as_ref()),
                "partTitle}" => {
                    running = crate::markup::part::running(mark.map_or("", |p| p.title.as_ref()));
                    Some(running.as_ref())
                }
                "partNumber}" => Some(mark.map_or("", |p| p.number.as_ref())),
                _ => {
                    let name = field.strip_suffix('}').filter(|name| placeholder(name));
                    // An unknown name prints nothing, as a missing value.
                    value = name.map(|name| front.field(name).unwrap_or_default());
                    value.as_deref()
                }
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

/// `name` or `name.key`. Braces round anything else are text.
fn placeholder(name: &str) -> bool {
    let (name, key) = name.split_once('.').map_or((name, None), |(name, key)| (name, Some(key)));
    let word = |s: &str, marks: &[char]| s.chars().all(|c| c.is_ascii_alphanumeric() || marks.contains(&c));
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && word(name, &[])
        && key.is_none_or(|key| !key.is_empty() && !key.starts_with('-') && word(key, &['_', '-']))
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

#[derive(Default)]
pub(super) struct Cache {
    lines: BTreeMap<typeset::Key, typeset::Text>,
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
            content: None,
            panel: None,
        }
    }
    pub fn bounds(&self, width: f64, height: f64) -> Rect {
        let edge = self.definition["placement"]["anchor"]["edge"].as_str().unwrap_or("center");
        anchor(self.container, edge, width, height, self.x, self.y)
    }
}
fn slot_settings<'a>(styles: &'a crate::Styles, page: &Page, header: bool) -> (&'a serde_json::Value, RunningOwner) {
    let key = if header { "header" } else { "footer" };
    if let Some(template) = page.template(styles) {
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
    if let Some(s) = &page.section {
        let local = &styles.settings["headingStyles"][s.index][key];
        if local.is_object() {
            return (local, RunningOwner::Heading(s.index));
        }
    }
    (&styles.settings[key], RunningOwner::Document)
}

/// A flow section can know its role and side before the receiving
/// application assigns page numbers. Keep the same test for fixed pages.
pub(crate) fn visible(element: &serde_json::Value, role: DesignRole<'_>, odd: bool, first: bool) -> bool {
    element["enabled"] != false
        && role.accepts(element["pages"].as_str())
        && !(element["parity"] == "odd" && !odd
            || element["parity"] == "even" && odd
            || element["hideOnFirstPage"] == true && first)
}

pub(crate) fn slots<'a>(
    styles: &'a crate::Styles,
    page: &Page,
    header: bool,
    role: DesignRole<'a>,
) -> impl Iterator<Item = Slot<'a>> + use<'a> {
    let area = page.content;
    let (section, owner) = slot_settings(styles, page, header);
    let hide = page.comic().is_some() && styles.settings["comics"]["runningHeads"] != true;
    let odd = page.index.is_multiple_of(2);
    let first = page.index == 0;
    let trim = page.trim;
    let container = if header {
        Rect::new(area.x, page.trim.y, area.width, area.y - page.trim.y)
    } else {
        Rect::new(area.x, area.bottom(), area.width, page.trim.bottom() - area.bottom())
    };
    section["elements"].as_array().into_iter().flatten().enumerate().filter_map(move |(ordinal, v)| {
        if hide || section["enabled"] == false || !visible(v, role, odd, first) {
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
            container: geometry::reference(&v["placement"], trim, area, odd != styles.page.right_binding, container),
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
        plan: &Design<'_>,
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
                    Rect::new(a.x, (a.bottom().min(b.bottom()) + a.y.max(b.y) - thickness) / 2.0, a.width, thickness)
                } else {
                    Rect::new((a.right().min(b.right()) + a.x.max(b.x) - thickness) / 2.0, a.y, thickness, a.height)
                };
                out.push((Decoration::Fill(line, color), DecorationSource::ColumnRule))
            }
        }
        for header in [true, false] {
            for slot in slots(styles, page, header, plan.role) {
                let v = slot.definition;
                let size = slot.size(styles);
                let content = running_text(
                    field(v),
                    &page.label,
                    self.total(styles.numerals, total),
                    &plan.front,
                    heading,
                    page.part.as_deref(),
                );
                if v["kind"] != "text" {
                    if let Some((element, ink)) = slot.artwork(plan, size, out.len(), &content) {
                        running.push(element);
                        out.push((ink, slot.source));
                    }
                    continue;
                }
                let mut content = content;
                if v["overflow"] == "wrap" {
                    content.truncate(content.trim_end().len());
                }
                if content.is_empty() {
                    continue;
                }
                let key = typeset::Key::new(&slot, header, content, size);
                let entry = if let Some(line) = self.lines.get(&key) {
                    line.clone()
                } else {
                    let line = slot.shape(plan, worker, &key, size)?;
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
                if entry.lines.is_empty() {
                    continue;
                }
                let bounds = slot.bounds(entry.width, entry.height);
                let start = out.len();
                out.extend(entry.lines.iter().map(|l| {
                    let l = l.relocated(l.bounds.translate(bounds.origin()));
                    (Decoration::Text(l), slot.source.clone())
                }));
                let mut element = slot.element(RunningKind::Text, bounds, start..out.len());
                if let Some(text) = &entry.content {
                    element.content = Some(Arc::new(crate::vdt::SectionContent::Paragraph(text.clone())));
                }
                element.clip = v["overflow"] == "clip";
                running.push(element);
            }
        }
        if !extra.is_empty() {
            page.running_font_issues = extra.into();
        }
        section::identify(plan, &mut running, &out);
        page.running = running.into();
        Ok(out)
    }
}
