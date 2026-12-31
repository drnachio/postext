//! Source-level order of a designed heading before a sheet exists.
//! Only declarative boxes are needed for a story. Glyphs, metrics and
//! page-dependent paint operations belong to the physical pass.
mod columns;
mod ground;
mod part;
mod text;
pub(crate) use columns::Columns;
pub(crate) use ground::{Fill, Sheet};
pub(crate) use part::numbered;

pub(crate) use super::fields::HeadingSource;
use super::{
    Fields, Head,
    geometry::{Frames, Order},
};
use crate::layout::design::art::Source as _;
use crate::{
    BlockId, BlockKind, Color, Error, ParagraphStyle, Rect, Result,
    layout::{design, objects},
    math::numbering::heading_style,
    style::dim,
    vdt::{HeadingText, Image},
};
use serde_json::Value;
use std::{collections::BTreeSet, ops::Range};

/// A designed title occupies the page band even when the ordinary
/// style alone would keep it in one column.
pub(crate) fn page_band(styles: &crate::Styles, block: &crate::Block, style: &ParagraphStyle) -> bool {
    Head::resolve(&styles.settings, block, style).is_some()
}

pub(crate) struct Projected {
    pub name: Option<String>,
    pub listed: bool,
    pub hidden: bool,
    pub prefix: String,
    pub elements: Vec<Element>,
    pub columns: Vec<Columns>,
    /// What is painted behind the elements, for a file that shows it.
    pub sheet: Option<Sheet>,
}

pub(crate) struct Element {
    pub key: String,
    pub bounds: Rect,
    pub content: Content,
    /// The box that it is printed on.
    pub band: Option<usize>,
    /// The colour that it is printed on.
    pub on: Option<Color>,
    /// A picture that covers the page, under the words.
    pub behind: bool,
    /// It stands beside the others of its band.
    pub side: Option<ground::Side>,
    /// It stands on the line of the element before it.
    pub joined: bool,
    /// The element whose end it follows.
    pub follows: Option<String>,
}

pub(crate) struct Label {
    pub style: Box<ParagraphStyle>,
    pub align: &'static str,
    /// Left is where the lines start, on a page set from right to left.
    pub mirrored: bool,
    pub uppercase: bool,
    pub text: String,
    pub field: Option<(String, Range<usize>)>,
    /// The size that the page prints it at.
    pub drawn: f64,
    /// The colour and the outline of the box that it is set in.
    pub fill: Option<Color>,
    pub line: Option<(Color, f64)>,
}

pub(crate) enum Content {
    Title { label: Label, prefix: String, suffix: String },
    Label(Label),
    Image(Box<Image>),
    Rule { color: Color, thickness: f64 },
}

impl Element {
    fn new(key: String, bounds: Rect, content: Content) -> Self {
        Self { key, bounds, content, band: None, on: None, behind: false, side: None, joined: false, follows: None }
    }
    fn is_title(&self) -> bool {
        matches!(self.content, Content::Title { .. })
    }
}

fn page_items(defs: &[Value]) -> Order<'_> {
    let paired = defs.iter().any(|e| e["parity"] == "odd");
    let opener = defs.iter().any(|e| e["pages"] == "opener");
    Order::new(defs, |_, e| {
        e["enabled"] != false
            && !(paired && e["parity"] == "even")
            && match e["pages"].as_str() {
                Some("body") => !opener,
                None | Some("opener" | "all") => true,
                _ => false,
            }
    })
}

fn order(items: &mut [Element], rtl: bool, near: f64) {
    // Use fixed row origins. A pairwise "within 2 mm" comparison is
    // non-transitive when three successive labels stair-step down a page.
    items.sort_by(|a, b| a.bounds.y.total_cmp(&b.bounds.y));
    let mut rest = items;
    while let Some(first) = rest.first() {
        let n = rest.partition_point(|e| e.bounds.y <= first.bounds.y + near);
        let (row, next) = rest.split_at_mut(n.max(1));
        row.sort_by(|a, b| {
            if rtl { b.bounds.right().total_cmp(&a.bounds.right()) } else { a.bounds.x.total_cmp(&b.bounds.x) }
        });
        rest = next;
    }
}

pub(in crate::layout) fn label_style(styles: &crate::Styles, e: &Value) -> Result<Label> {
    let mut p = design::face(styles, e)?;
    let leading = design::leading(e, &p);
    design::configure(&mut p, leading, styles.page.writing, false);
    // The start of a text in the other direction is the end of the page's.
    let turned = styles.page.mirrored_flow && e["direction"] == "ltr";
    let align = match e["align"].as_str() {
        Some("start") if turned => "right",
        Some("end") if turned => "left",
        Some("left" | "start") => "left",
        Some("right" | "end") => "right",
        Some("justify") => "both",
        _ => "center",
    };
    let (shape, dpi) = (&e["box"], styles.page.dpi);
    let color = |v: &Value| Some(Color::read(v, Color::CLEAR)).filter(|c| c.a > 0);
    let width = dim(&shape["borderWidth"], dpi, p.text.size, 0.);
    Ok(Label {
        drawn: p.text.size,
        fill: color(&shape["backgroundColor"]),
        line: color(&shape["borderColor"]).filter(|_| width > 0.).map(|c| (c, width)),
        style: Box::new(p),
        align,
        mirrored: false,
        uppercase: e["textTransform"] == "uppercase",
        text: String::new(),
        field: None,
    })
}

/// The words that the fields of a design stand for.
trait Words {
    fn words(&self, template: &str, rich: bool) -> String;
    /// The attribute whose value is the whole text, and its place in the
    /// source of the block.
    fn attribute(&self, template: &str, rich: bool) -> Option<(String, Range<usize>)>;
}

impl Words for Fields<'_> {
    fn words(&self, template: &str, rich: bool) -> String {
        self.label(template, false, rich).0.text
    }
    fn attribute(&self, template: &str, rich: bool) -> Option<(String, Range<usize>)> {
        let HeadingText::Attribute { key, .. } = self.origin(template, rich) else { return None };
        self.label(template, false, rich).1.filter(|_| !rich).map(|src| (key.to_string(), src))
    }
}

/// A design to be read as a story.
struct Design<'a> {
    source: HeadingSource<'a>,
    defs: &'a [Value],
    frames: Frames,
    /// The room of the text on the page.
    area: Rect,
    /// The box that a design places its elements in as the content.
    content: Rect,
    /// How far down it says that it reaches.
    depth: f64,
    level: u8,
    /// The number before the title, for a file without the design.
    marker: Option<String>,
    words: &'a dyn Words,
}

#[derive(Default)]
struct Drawn {
    elements: Vec<Element>,
    columns: Vec<Columns>,
    sheet: Option<Sheet>,
}

impl HeadingSource<'_> {
    pub fn story(&self, id: BlockId, style: &ParagraphStyle, plain: bool) -> Result<Option<Projected>> {
        let b = self.chapters[id.chapter].block(id.index).ok_or(Error::InvalidPosition)?;
        let BlockKind::Heading(level) = b.kind else { return Ok(None) };
        let settings = &self.styles.settings;
        let named = heading_style(b, settings).map_or(&Value::Null, |(_, n)| n);
        let mut result = Projected {
            name: named["id"].as_str().map(String::from),
            listed: self.outline.listed_heading(id),
            hidden: style.hidden,
            prefix: String::new(),
            elements: Vec::new(),
            columns: Vec::new(),
            sheet: None,
        };
        let prefix = self.outline.prefixes.get(&id).map(String::as_str);
        if style.hidden {
            result.prefix = prefix.unwrap_or_default().into();
            return Ok(Some(result));
        }
        let Some(head) = Head::resolve(settings, b, style).filter(Head::advanced) else { return Ok(None) };
        let part = self.part_of(id);
        let fields = Fields::from_source(*self, id, &head, "", Default::default(), part.as_ref())?.logical();
        let page = &self.styles.page;
        let transform = page.page_to_flow(page.trim());
        let area = transform.bounds(page.content_area(0));
        let depth = dim(&head.slot["minHeight"], page.dpi, self.styles.body.text.size, 0.);
        let height = if depth > 0. { depth } else { area.height };
        let defs = head.elements();
        if plain {
            result.prefix = text::marker(page_items(defs).steps.iter().map(|&i| &defs[i]), prefix, &fields);
        }
        let design = Design {
            source: *self,
            defs,
            frames: self.frames(Rect::new(area.x, area.y, area.width, height)),
            area,
            content: area,
            depth,
            level,
            marker: plain.then(|| result.prefix.clone()),
            words: &fields,
        };
        let drawn = design.project()?;
        result.hidden = !plain && !drawn.elements.iter().any(Element::is_title);
        (result.elements, result.columns, result.sheet) = (drawn.elements, drawn.columns, drawn.sheet);
        Ok(Some(result))
    }

    /// The sheet, with a design that starts in `band`.
    fn frames(&self, band: Rect) -> Frames {
        let page = &self.styles.page;
        let transform = page.page_to_flow(page.trim());
        let (sheet, bleed) = (transform.bounds(page.trim()), transform.bounds(page.bleed()));
        Frames { band, page: sheet, bleed, outer: None, start_right: false, dpi: page.dpi }
    }
}

impl Design<'_> {
    fn project(&self) -> Result<Drawn> {
        let Self { defs, frames, words, .. } = self;
        let styles = self.source.styles;
        let (page, dpi, size) = (&styles.page, styles.page.dpi, styles.body.text.size);
        let plain = self.marker.is_some();
        let graph = page_items(defs);
        let mut out = Drawn::default();
        let mut boxes = vec![None; defs.len()];
        let mm = dpi / 25.4;
        let near = 2. * mm;
        let mut sheet = Sheet {
            page: frames.page,
            area: self.area,
            depth: self.depth,
            fills: vec![],
            ground: None,
            loose: vec![],
            foot: None,
            mm,
        };
        let mut pictures = BTreeSet::new();
        let mut placements = std::collections::HashSet::new();
        let alone = !graph.steps.iter().any(|&i| {
            let item = &defs[i];
            item["kind"] == "text" || item["kind"] == "image" && item["decorative"] != true
        });
        let mut titled = false;
        for &i in &graph.steps {
            let e = &defs[i];
            let p = frames.placement(e, |to| match to {
                "content" | "contentArea" => Some(design::geometry::Target::Frame(self.content)),
                _ => graph.relative(to, &boxes),
            });
            let content = match e["kind"].as_str() {
                Some("text") => {
                    let template = e["content"].as_str().unwrap_or_default();
                    let rich = e["inlineMarks"] == true;
                    let mut label = label_style(styles, e)?;
                    label.text = words.words(template, rich).trim().to_owned();
                    let face = &label.style.text;
                    // Placement estimates only order. Never use a host's
                    // installed face or query its text metrics for a story.
                    let letters = || label.text.lines().map(|l| l.chars().count() as f64 * face.size);
                    let width = p.width.unwrap_or_else(|| (letters().fold(1., f64::max) * 0.55).min(p.room));
                    // A little under half an em, so that a line that just
                    // fits on the page is not taken for two.
                    let wrapped = letters().map(|w| (w * 0.45 / width.max(face.size)).ceil().max(1.)).sum::<f64>();
                    boxes[i] = Some(p.rect(width, p.height.unwrap_or(wrapped.max(1.) * face.leading)));
                    label.mirrored = page.mirrored_flow;
                    if !plain {
                        ground::fit(&mut label, self.area.width, dpi);
                    }
                    let title = text::title_parts(template, self.level);
                    if let Some((before, after)) = title {
                        if titled {
                            continue;
                        }
                        titled = true;
                        let mut prefix = String::new();
                        let mut suffix = String::new();
                        if let Some(marker) = &self.marker {
                            prefix.clone_from(marker);
                        } else {
                            let head = words.words(before, rich);
                            let tail = words.words(&after, rich);
                            if !head.trim().is_empty() {
                                prefix = head.trim_start().into();
                            }
                            if !tail.trim().is_empty() {
                                suffix = tail.trim_end().into();
                            }
                        }
                        Content::Title { label, prefix, suffix }
                    } else {
                        if !text::readable(&label.text) || (plain && !template.contains("{attr.")) {
                            continue;
                        }
                        label.field = words.attribute(template, rich);
                        // A shadow drawn a fraction of a line from the same
                        // words contributes a single occurrence to the story.
                        let bounds = boxes[i].unwrap();
                        out.elements.retain(|other: &Element| {
                            !matches!(&other.content,Content::Label(l) if l.text==label.text
                                && (other.bounds.x-bounds.x).abs()<near && (other.bounds.y-bounds.y).abs()<near)
                        });
                        Content::Label(label)
                    }
                }
                Some("image") => {
                    let template = e["resourceId"].as_str().unwrap_or_default();
                    let key = words.words(template, false);
                    let Some(resource) = self.source.doc.resource(&key) else { continue };
                    let spec = resource.editorial(self.source.doc);
                    // The declared box governs the order and attachment of
                    // nearby elements. The inline picture keeps the whole
                    // resource's aspect and accessible description.
                    let (mut pic, _) = objects::image(
                        &key,
                        &spec,
                        p.width.unwrap_or(p.room),
                        f64::MAX,
                        styles,
                        None,
                        objects::ImageSlot::Container,
                    );
                    if pic.file.is_none() && pic.svg.is_none() || pic.bounds.width <= 0. || pic.bounds.height <= 0. {
                        continue;
                    }
                    // The design is measured in flow coordinates. Its
                    // bitmap stays upright when a vertical page is turned.
                    let inline = page.writing.measure(pic.bounds);
                    let aspect = page.writing.depth(pic.bounds) / inline;
                    let width = p.width.or_else(|| p.height.map(|h| h / aspect)).unwrap_or(inline);
                    let height = p.height.unwrap_or(width * aspect);
                    if width <= 0. || height <= 0. || !width.is_finite() || !height.is_finite() {
                        continue;
                    }
                    let frame = p.rect(width, height);
                    boxes[i] = Some(frame);
                    if (plain && !template.contains("{attr."))
                        || (!alone
                            && e["decorative"] == true
                            && (e["placement"]["anchor"]["to"] == "bleed" || width.max(height) >= dpi * 150. / 25.4))
                        // Pictures in the same design slot are layers of
                        // one illustration, not successive paragraphs.
                        || (e["placement"].is_object() && !placements.insert(&e["placement"]))
                        || !pictures.insert(key)
                    {
                        continue;
                    }
                    pic.bounds = if page.writing.vertical() {
                        p.rect(width * aspect, width)
                    } else {
                        p.rect(width, width * aspect)
                    };
                    pic.crop = None;
                    Content::Image(Box::new(pic))
                }
                Some("rule") => {
                    let thickness = dim(&e["thickness"], dpi, size, dpi / 144.);
                    let vertical = design::upright(e);
                    let across = |side: &str, given| design::thickness(e, side, given, thickness);
                    let (w, h) = if vertical {
                        (across("width", p.width), p.height.unwrap_or(p.depth))
                    } else {
                        (p.width.unwrap_or(p.room), across("height", p.height))
                    };
                    boxes[i] = Some(p.rect(w, h));
                    if plain || vertical || thickness <= 0. {
                        continue;
                    }
                    Content::Rule { color: Color::read(&e["color"], Color::BLACK), thickness }
                }
                kind => {
                    let bounds = p.rect(p.width.unwrap_or(p.room), p.height.unwrap_or(p.depth));
                    boxes[i] = Some(bounds);
                    let color = Color::read(&e["style"]["backgroundColor"], Color::CLEAR);
                    if kind == Some("box") && color.a > 0 {
                        sheet.fills.push(Fill { bounds, color, edge: None });
                    }
                    continue;
                }
            };
            let key = e["id"].as_str().unwrap_or_default().to_owned();
            let mut element = Element::new(key, boxes[i].unwrap(), content);
            let anchor = &e["placement"]["anchor"];
            if anchor["edge"] == "right-of" {
                element.follows = anchor["to"].as_str().and_then(|to| to.strip_prefix('#')).map(str::to_owned);
            }
            out.elements.push(element);
        }
        let rtl = styles.body.rtl;
        order(&mut out.elements, rtl, near);
        text::title_first(&mut out.elements, near);
        if plain {
            return Ok(out);
        }
        let vertical = page.writing.vertical();
        sheet.settle(&mut out.elements, vertical, rtl);
        if !rtl && !vertical {
            out.columns = columns::arrange(&mut out.elements, self.area, mm);
        }
        let taken = |i: usize| {
            out.columns.iter().any(|c| (c.start..c.start + c.cells.iter().map(|c| c.1).sum::<usize>()).contains(&i))
        };
        sheet.join(&mut out.elements, taken);
        out.sheet = Some(sheet);
        Ok(out)
    }
}
