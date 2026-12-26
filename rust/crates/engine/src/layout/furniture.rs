//! Page masters, running text, rules and folios. Literal content and
//! repeating titles share shaped lines, even in a long publication.
#[cfg(feature = "publication")]
pub(crate) mod around;
pub(super) mod artwork;
mod connect;
mod fields;
#[cfg(feature = "publication")]
pub(crate) mod flowing;
pub(super) mod marks;
mod master;
mod section;
mod typeset;
use self::fields::{Fields, Numbers};
use self::master::{Master, Slot};
pub(crate) use self::master::{slots, wanted};
use super::{Plan, leaves, scopes};
use crate::{
    Color, Composer, DesignRole, Diagnostic, Page, Rect, Result,
    article::Front,
    layout::design::{
        art::Layout,
        geometry::{Order, Target},
    },
    style::dim,
    vdt::{Decoration, DecorationSource, HeadingContent, RunningElement, RunningKind, RunningOwner},
};
use std::{borrow::Cow, collections::BTreeMap, sync::Arc};

/// The full printed prefix excludes the separator between prefix and title.
/// Empty pages may inherit this pair from either adjacent chapter.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RunningChapter {
    pub title: Arc<str>,
    pub number: Arc<str>,
    pub attrs: Arc<crate::markup::Attributes>,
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
    /// Counters of the titles, for the decoration of a template.
    values: Option<&'a BTreeMap<crate::BlockId, u32>>,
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
            values: Some(&plan.outline.heading_values),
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
            values: None,
        }
    }
}

fn field(element: &serde_json::Value) -> &str {
    let key = if element["kind"] == "image" { "resourceId" } else { "content" };
    element[key].as_str().unwrap_or_default()
}

pub(super) fn needs_total(element: &serde_json::Value) -> bool {
    let link = element["link"].as_str().unwrap_or_default();
    let mut names = ["{pageCount}", "{totalPages}", "{bookTotalPages}"].iter();
    names.any(|name| field(element).contains(name) || link.contains(name))
}

/// A later physical side can activate a slot that has never been painted.
/// Check the definitions, including the inactive side of the current page.
pub(super) fn depends_on_total(styles: &crate::Styles) -> bool {
    policies(&styles.settings).any(|slot| {
        let mut elements = slot["elements"].as_array().into_iter().flatten();
        slot["enabled"] != false && elements.any(|e| e["enabled"] != false && needs_total(e))
    })
}

/// The running heads and feet of the document, its sections and its
/// templates, with the decoration of these.
fn policies(settings: &serde_json::Value) -> impl Iterator<Item = &serde_json::Value> {
    let lists = ["headingStyles", "pageTemplates"].map(|k| settings[k].as_array().map_or(&[][..], Vec::as_slice));
    std::iter::once(settings)
        .chain(lists.into_iter().flatten())
        .flat_map(|o| [&o["header"], &o["footer"], &o["decoration"]])
}

/// Text of a template and the names between its braces, in order.
pub(super) enum Piece<'a> {
    Text(&'a str),
    Field(&'a str),
}

/// Doubled braces print one. Braces round anything but a name are text.
pub(super) fn pieces<'a>(template: &'a str, mut visit: impl FnMut(Piece<'a>)) {
    let bytes = template.as_bytes();
    let (mut from, mut at) = (0, 0);
    while at < bytes.len() {
        let c = bytes[at];
        let end = match c {
            b'{' | b'}' if bytes.get(at + 1) == Some(&c) => at + 2,
            b'{' => match template[at..].find('}') {
                Some(n) if placeholder(&template[at + 1..at + n]) => at + n + 1,
                Some(n) => {
                    at += n + 1;
                    continue;
                }
                None => break,
            },
            _ => {
                at += 1;
                continue;
            }
        };
        visit(Piece::Text(&template[from..at]));
        let inner = &template[at + 1..end - 1];
        visit(if inner.is_empty() { Piece::Text(&template[at..at + 1]) } else { Piece::Field(inner) });
        (from, at) = (end, end);
    }
    visit(Piece::Text(&template[from..]));
}

/// The pages of this book, and of all of it when it goes on from another.
#[derive(Clone, Debug, Default)]
pub(crate) struct PageTotals {
    pub pages: String,
    book: Option<String>,
}

impl PageTotals {
    pub fn new(styles: &crate::Styles, count: usize) -> Self {
        let number = |n: usize| styles.numerals.format(n as i64, "decimal");
        let before = styles.page.before;
        Self { pages: number(count), book: (before > 0).then(|| number(before + count)) }
    }
    /// A text that stands for the count.
    #[cfg(feature = "publication")]
    pub fn marked(pages: &str) -> Self {
        Self { pages: pages.into(), book: None }
    }
}

/// The value of a name that every running text can use.
fn running_field<'a>(
    name: &str,
    page: &'a str,
    total: &'a PageTotals,
    front: &'a Front<'_>,
    chapter: &'a RunningChapter,
    mark: Option<&'a crate::Part>,
) -> Option<Cow<'a, str>> {
    Some(match name {
        "pageNumber" => page.into(),
        "bookTotalPages" => total.book.as_deref().unwrap_or(&total.pages).into(),
        "pageCount" | "totalPages" => total.pages.as_str().into(),
        "chapterTitle" | "h1" => chapter.title.as_ref().into(),
        "chapterNumber" => chapter.number.as_ref().into(),
        "partTitle" => crate::markup::part::running(mark.map_or("", |p| p.title.as_ref())),
        "partNumber" => mark.map_or("", |p| p.number.as_ref()).into(),
        _ => return front.field(name),
    })
}

/// Resolve a running heading or folio. A field value is always literal,
/// even when a title contains the spelling of another field. An unknown
/// name prints nothing, as a missing value.
pub(crate) fn running_text(
    template: &str,
    page: &str,
    total: &PageTotals,
    front: &Front<'_>,
    chapter: &RunningChapter,
    mark: Option<&crate::Part>,
) -> String {
    let mut out = String::with_capacity(template.len());
    pieces(template, |piece| match piece {
        Piece::Text(text) => out.push_str(text),
        Piece::Field(name) => {
            out.push_str(&running_field(name, page, total, front, chapter, mark).unwrap_or_default());
        }
    });
    out
}

/// `name` or `name.key`.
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
        if !worker.has_glyph(font, c)? {
            return Ok(false);
        }
        visible = true;
    }
    Ok(visible)
}

pub(super) fn inherit(
    worker: &mut Composer,
    styles: &crate::Styles,
    face: &mut crate::TextStyle,
    text: &str,
) -> Result<()> {
    let tag = crate::language::tag::normalized(&styles.locale);
    if matches!(crate::language::tag::parts(&tag).script, "" | "latn")
        && covers(worker, &face.family, face.weight, face.italic, text)?
    {
        return Ok(());
    }
    let figures = |t: &crate::TextStyle| crate::style::figures::mask(&t.features);
    for candidate in styles.headings.first().into_iter().chain(std::iter::once(&styles.body)) {
        let candidate = &candidate.text;
        let other = !candidate.family.eq_ignore_ascii_case(&face.family) || figures(candidate) != figures(face);
        if other && covers(worker, &candidate.family, candidate.weight, face.italic, text)? {
            face.same_family(candidate);
            face.weight = candidate.weight;
            break;
        }
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct Cache {
    texts: typeset::Texts,
    total: Total,
    facing: Option<Facing>,
    /// What the designs of the pages have to report.
    pub issues: Vec<Diagnostic>,
    /// The holes that the template of the page cuts.
    pub cuts: Vec<Arc<leaves::Die>>,
    /// Ends that the connectors of the page leave out.
    pub loose: Vec<crate::ReflowEvent>,
}

/// The first page of a spread, whose decoration goes on over the second.
struct Facing {
    index: usize,
    label: Arc<str>,
    chapter: RunningChapter,
    top: RunningChapter,
    part: Option<Arc<crate::Part>>,
    words: marks::Words,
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

/// The number of pages, as it is printed.
#[derive(Default)]
struct Total(Option<(usize, PageTotals)>);

impl Total {
    fn get(&mut self, styles: &crate::Styles, count: usize) -> &PageTotals {
        if self.0.as_ref().is_none_or(|(n, _)| *n != count) {
            self.0 = Some((count, PageTotals::new(styles, count)));
        }
        &self.0.as_ref().unwrap().1
    }
}

/// The chapters a page prints: the last to open on it or before it, and
/// the one in force where it begins.
#[derive(Clone, Copy)]
pub(super) struct Heading<'a> {
    pub chapter: &'a RunningChapter,
    pub top: &'a RunningChapter,
    pub words: &'a marks::Words,
}

type Ink = (Decoration, DecorationSource);

/// Add an element to the furniture of its page. A text without a word
/// takes its place among the others and draws nothing.
fn emit(
    styles: &crate::Styles,
    master: &Master<'_>,
    ordinal: usize,
    item: typeset::Text,
    running: &mut Vec<RunningElement>,
    out: &mut Vec<Ink>,
) {
    let e = &master.elements[ordinal];
    let source = master.source(ordinal);
    let typeset::Text { placed, content, .. } = item;
    let bounds = placed.element.bounds;
    let href = placed.element.href.clone();
    let effect = placed.element.effect.clone();
    let mut add = |kind, content, panel, href: Option<Arc<str>>, inks: Vec<Decoration>, clip| {
        let start = out.len();
        out.extend(inks.into_iter().map(|d| (d, source.clone())));
        let mut element = master.element(ordinal, kind, bounds);
        element.decorations = start..out.len();
        element.href = href;
        element.content = content;
        element.panel = panel;
        element.clip = clip;
        element.effect = effect.clone();
        running.push(element);
    };
    match placed.element.content {
        HeadingContent::Text { panel, cut, .. } => {
            if let Some(panel) = panel {
                let fill = Decoration::Fill(bounds, panel.fill);
                // The words over the panel open the address of both.
                let href = href.clone().filter(|_| placed.lines.iter().all(|l| l.line.text.is_empty()));
                add(RunningKind::Box, None, Some(panel), href, vec![fill], false);
            }
            let initial = placed.initial.map(|i| i.lines).unwrap_or_default();
            let lines = initial.into_iter().chain(placed.lines).filter(|l| !l.line.text.is_empty());
            let lines: Vec<_> = lines.map(Decoration::Text).collect();
            if !lines.is_empty() {
                let content = content.map(|t| Arc::new(crate::vdt::SectionContent::Paragraph(t)));
                add(RunningKind::Text, content, None, href, lines, e["overflow"] == "clip");
                if let Some(element) = running.last_mut() {
                    element.cut = cut;
                }
            }
        }
        HeadingContent::Image(image) => {
            add(RunningKind::Image, None, None, href, vec![Decoration::Image(Arc::unwrap_or_clone(image))], false);
        }
        HeadingContent::Drawing(shapes) => {
            if !shapes.is_empty() {
                add(RunningKind::Drawing, None, None, href, vec![Decoration::Drawing(shapes)], false);
            }
        }
        HeadingContent::Box(panel) => {
            let fill = Decoration::Fill(bounds, panel.fill);
            add(RunningKind::Box, None, Some(panel), href, vec![fill], false);
        }
        HeadingContent::Rule(color) => {
            // The ink starts where the box of the rule does. The box can be
            // deeper than the line.
            let dpi = styles.page.dpi;
            let stroke = dim(&e["thickness"], dpi, styles.body.text.size, dpi / 144.);
            let ink = if e["direction"] == "vertical" {
                Rect { width: stroke, ..bounds }
            } else {
                Rect { height: stroke, ..bounds }
            };
            if stroke > 0. {
                add(RunningKind::Rule, None, None, href, vec![Decoration::Fill(ink, color)], false);
            }
        }
    }
}

/// The line between the columns of a page: whether it is painted, its width and
/// its colour. A styled section can have a line of its own.
pub(crate) fn column_rule(styles: &crate::Styles, section: Option<&crate::HeadingSection>) -> (bool, f64, Color) {
    let own = section.map(|s| &styles.settings["headingStyles"][s.index]["layout"]["columnRule"]);
    let book = &styles.settings["layout"]["columnRule"];
    let field = |key: &str| own.map(|o| &o[key]).filter(|v| !v.is_null()).unwrap_or(&book[key]);
    let width = dim(field("lineWidth"), styles.page.dpi, styles.body.text.size, 1.0);
    (field("enabled") == true, width, Color::read(field("color"), Color::BLACK))
}

impl Cache {
    pub fn compose(
        &mut self,
        plan: &Design<'_>,
        worker: &mut Composer,
        page: &mut Page,
        heading: Heading<'_>,
        total: usize,
    ) -> Result<Vec<(Decoration, DecorationSource)>> {
        let mut out = vec![];
        let mut running = vec![];
        let mut extra = Vec::new();
        let styles = plan.styles;
        let (ruled, thickness, color) = column_rule(styles, page.opening_section.as_deref());
        if ruled {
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
        let back = page.composed.as_ref().and_then(|c| c.backdrop.clone());
        let half = page.composed.as_ref().and_then(|c| c.half);
        let facing = self.facing.take().filter(|f| half == Some(1) && f.index + 1 == page.index);
        let palette = back.as_ref().map(|_| scopes::page_palette(styles, page));
        let numbers = back.as_deref().zip(plan.values).map(|(b, values)| Numbers::new(styles, b, values));
        for slot in [Slot::Template, Slot::Header, Slot::Footer] {
            let first = facing.as_ref().filter(|_| slot == Slot::Template);
            let master = match (slot, back.as_deref()) {
                (Slot::Template, None) => continue,
                (Slot::Template, Some(b)) => {
                    Master::decoration(styles, page, b, first.map_or(page.index, |f| f.index), plan.role)
                }
                _ => Master::new(styles, page, slot == Slot::Header, plan.role),
            };
            if master.elements.is_empty() {
                continue;
            }
            let of_page = Fields {
                styles,
                label: first.map_or(&page.label, |f| &f.label),
                total: self.total.get(styles, total),
                front: &plan.front,
                chapter: first.map_or(heading.chapter, |f| &f.chapter),
                top: first.map_or(heading.top, |f| &f.top),
                part: first.map_or(page.part.as_deref(), |f| f.part.as_deref()),
                module: None,
                attrs: page.composed.as_ref().map(|c| c.attrs.as_ref()),
                words: first.map_or(heading.words, |f| &f.words),
                numbers: numbers.as_ref().filter(|_| slot == Slot::Template),
                palette: palette.as_ref().filter(|p| slot == Slot::Template && !p.is_empty()),
            };
            let sheet = page.composed.as_deref();
            let own = |i| connect::own(&master, sheet, of_page, i);
            let layout = Layout {
                defs: master.elements,
                title: None,
                source: &of_page,
                doc: plan.doc,
                styles,
                frames: master.frames,
                projection: Some(crate::Transform::IDENTITY),
                sheet: true,
                inherit: !master.authored(plan.doc),
            };
            let drawn = master.drawn(own);
            let order = Order::new(master.elements, |i, _| drawn[i]);
            let shift = back.as_ref().map_or(0., |b| -b.offsets[half.unwrap_or(0)]);
            let shift = crate::Point::new(shift, 0.);
            let mut boxes = vec![None; drawn.len()];
            let mut placed: Vec<Option<typeset::Text>> = vec![None; drawn.len()];
            for &i in &order.steps {
                let e = &master.elements[i];
                let frame = |to: &str| {
                    let r = back.as_ref()?.place(to.strip_prefix('#')?, e["pin"] == true)?;
                    (slot == Slot::Template).then(|| Target::Frame(r.translate(shift)))
                };
                let place = master.frames.placement(e, |to| order.relative(to, &boxes).or_else(|| frame(to)));
                let fields = own(i);
                let layout = Layout { source: &fields, ..layout };
                placed[i] = if e["kind"] == "text" {
                    self.texts.text(plan, &master, &layout, &fields, i, place, worker)?
                } else {
                    let art = layout.element(e, place, worker)?;
                    art.map(|placed| typeset::Text { placed, issues: Arc::default(), content: None })
                };
                boxes[i] = placed[i].as_ref().map(|t| t.placed.bounds);
            }
            if let Some(back) = back.as_deref().filter(|_| slot == Slot::Template) {
                let from = self.issues.len();
                let mut ends = connect::Ends {
                    doc: plan.doc,
                    back,
                    order: &order,
                    boxes: &boxes,
                    shift,
                    issues: &mut self.issues,
                    loose: &mut self.loose,
                };
                for (i, e) in master.elements.iter().enumerate() {
                    if drawn[i] && e["kind"] == "connector" {
                        placed[i] = ends.draw(&layout, e);
                    }
                }
                // The first page of a spread reports for both.
                if half == Some(1) {
                    self.issues.truncate(from);
                    self.loose.clear();
                }
                self.issues[from..].iter_mut().for_each(|issue| issue.page = Some(page.index));
            }
            let bleed = page.bleed;
            let mut plates = vec![];
            for (i, item) in placed.into_iter().enumerate() {
                let Some(item) = item else { continue };
                let e = &master.elements[i];
                if e["kind"] == "cut" {
                    if slot == Slot::Template {
                        let work = leaves::element(e, i, item.placed.bounds, styles);
                        let path = match &work {
                            leaves::Work::Hole(die) => &die.path,
                            leaves::Work::Relief(plate) => &plate.path,
                        };
                        let b = crate::paint::outline::hull(path).unwrap_or(item.placed.bounds);
                        if half.is_some() && (b.x >= bleed.right() || b.right() <= bleed.x) {
                            continue;
                        }
                        match work {
                            leaves::Work::Hole(die) => self.cuts.push(die),
                            leaves::Work::Relief(plate) => plates.push(plate),
                        }
                    }
                    continue;
                }
                if slot == Slot::Template && half.is_some() {
                    let b = item.placed.element.bounds;
                    if b.x >= bleed.right() || b.right() <= bleed.x {
                        continue;
                    }
                }
                if !item.issues.is_empty() {
                    // A long book can repeat a single header on every leaf.
                    // Share its record unless the same leaf has more issues.
                    if page.running_font_issues.is_empty() {
                        page.running_font_issues = item.issues.clone();
                    } else {
                        if extra.is_empty() {
                            extra.extend_from_slice(&page.running_font_issues);
                        }
                        extra.extend_from_slice(&item.issues);
                    }
                }
                emit(styles, &master, i, item, &mut running, &mut out);
            }
            if slot == Slot::Template {
                page.plates = plates.into();
            }
        }
        if let Some(back) = back.as_deref() {
            section::lines(page, back, &mut running, &mut out);
        }
        if back.is_some() && half == Some(0) {
            self.facing = Some(Facing {
                index: page.index,
                label: page.label.clone(),
                chapter: heading.chapter.clone(),
                top: heading.top.clone(),
                part: page.part.clone(),
                words: heading.words.clone(),
            });
        }
        if !extra.is_empty() {
            page.running_font_issues = extra.into();
        }
        section::identify(plan, &mut running, &out);
        page.running = running.into();
        Ok(out)
    }
}
