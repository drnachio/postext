//! Source-level order of a designed heading before a sheet exists.
//! Only declarative boxes are needed for a story. Glyphs, metrics and
//! page-dependent paint operations belong to the physical pass.
pub(crate) use super::fields::HeadingSource;
use super::{
    Fields, Head,
    geometry::{Frames, Order},
};
use crate::{
    BlockId, BlockKind, Color, Error, ParagraphStyle, Rect, Result,
    layout::{contents, design, furniture::artwork},
    math::numbering::heading_style,
    style::dim,
    vdt::{HeadingText, Image},
};
use serde_json::Value;
use std::{collections::BTreeSet, ops::Range};

pub(crate) struct Projected {
    pub name: Option<String>,
    pub listed: bool,
    pub hidden: bool,
    pub elements: Vec<Element>,
}

pub(crate) struct Element {
    pub key: String,
    pub bounds: Rect,
    pub content: Content,
}

pub(crate) struct Label {
    pub style: Box<ParagraphStyle>,
    pub align: &'static str,
    pub uppercase: bool,
    pub text: String,
    pub field: Option<(String, Range<usize>)>,
}

pub(crate) enum Content {
    Title { label: Label, prefix: String, suffix: String },
    Label(Label),
    Image(Box<Image>),
    Rule { color: Color, thickness: f64 },
}

impl Element {
    fn is_title(&self) -> bool {
        matches!(self.content, Content::Title { .. })
    }
}

fn page_items(defs: &[Value]) -> Order<'_> {
    let paired = defs.iter().any(|e| e["parity"] == "odd");
    let opener = defs.iter().any(|e| e["pages"] == "opener");
    Order::new(defs, |e| {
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

fn label_style(styles: &crate::Styles, e: &Value) -> Result<Label> {
    let mut p = design::face(styles, e)?;
    let leading = design::leading(e, &p);
    design::configure(&mut p, leading, styles.page.writing, false);
    let align = match e["align"].as_str() {
        Some("left" | "start") => "left",
        Some("right" | "end") => "right",
        Some("justify") => "both",
        _ => "center",
    };
    Ok(Label {
        style: Box::new(p),
        align,
        uppercase: e["textTransform"] == "uppercase",
        text: String::new(),
        field: None,
    })
}

impl HeadingSource<'_> {
    pub fn story(&self, id: BlockId, style: &ParagraphStyle, plain: bool) -> Result<Option<Projected>> {
        let b = self.chapters[id.chapter].block(id.index).ok_or(Error::InvalidPosition)?;
        let BlockKind::Heading(level) = b.kind else { return Ok(None) };
        let settings = &self.styles.settings;
        let named = heading_style(b, settings).map_or(&Value::Null, |(_, n)| n);
        let mut result = Projected {
            name: named["id"].as_str().map(String::from),
            listed: contents::listed(b, named),
            hidden: style.hidden,
            elements: Vec::new(),
        };
        if style.hidden {
            return Ok(Some(result));
        }
        let Some(head) = Head::resolve(settings, b, style).filter(Head::advanced) else { return Ok(None) };
        let fields = Fields::from_source(*self, id, &head, "", 0, None)?;
        let page = &self.styles.page;
        let dpi = page.dpi;
        let transform = page.page_to_flow(page.trim());
        let area = transform.bounds(page.content_area(0));
        let height = dim(&head.slot["minHeight"], dpi, self.styles.body.text.size, area.height);
        let frames = Frames {
            band: Rect::new(area.x, area.y, area.width, height),
            page: transform.bounds(page.trim()),
            bleed: transform.bounds(page.bleed()),
            dpi,
        };
        let defs = head.elements();
        let graph = page_items(defs);
        let mut boxes = vec![None; defs.len()];
        let near = dpi * 2. / 25.4;
        let mut pictures = BTreeSet::new();
        let mut titled = false;
        for &i in &graph.steps {
            let e = &defs[i];
            let p = frames.placement(e, |to| graph.relative(to, &boxes));
            let key = e["id"].as_str().unwrap_or_default().to_owned();
            let content = match e["kind"].as_str() {
                Some("text") => {
                    let template = e["content"].as_str().unwrap_or_default();
                    let rich = e["inlineMarks"] == true;
                    let (display, source) = fields.label(template, false, rich);
                    let mut label = label_style(self.styles, e)?;
                    label.text = display.text.trim().to_owned();
                    let face = &label.style.text;
                    // Placement estimates only order. Never use a host's
                    // installed face or query its text metrics for a story.
                    let lines = label.text.lines().count().max(1);
                    let width = p.width.unwrap_or_else(|| {
                        let count = label.text.lines().map(|l| l.chars().count()).max().unwrap_or_default();
                        (count as f64 * face.size * 0.55).min(p.room)
                    });
                    boxes[i] = Some(p.rect(width, p.height.unwrap_or(lines as f64 * face.leading)));
                    let title = template
                        .split_once("{titleText}")
                        .or_else(|| if level == 1 { template.split_once("{chapterTitle}") } else { None });
                    if let Some((before, after)) = title {
                        if titled {
                            continue;
                        }
                        titled = true;
                        let mut prefix = String::new();
                        let mut suffix = String::new();
                        if !plain {
                            let head = fields.label(before, false, rich).0.text;
                            let tail = fields.label(&after.replace("{titleText}", ""), false, rich).0.text;
                            if !head.trim().is_empty() {
                                prefix = head.trim_start().into();
                            }
                            if !tail.trim().is_empty() {
                                suffix = tail.trim_end().into();
                            }
                        }
                        Content::Title { label, prefix, suffix }
                    } else {
                        if label.text.is_empty() || (plain && !template.contains("{attr.")) {
                            continue;
                        }
                        if let HeadingText::Attribute { key, .. } = fields.origin(template, rich)
                            && !rich
                            && let Some(src) = source
                        {
                            label.field = Some((key.to_string(), src));
                        }
                        // A shadow drawn a fraction of a line from the same
                        // words contributes a single occurrence to the story.
                        let bounds = boxes[i].unwrap();
                        result.elements.retain(|other| {
                            !matches!(&other.content,Content::Label(l) if l.text==label.text
                                && (other.bounds.x-bounds.x).abs()<near && (other.bounds.y-bounds.y).abs()<near)
                        });
                        Content::Label(label)
                    }
                }
                Some("image") => {
                    let template = e["resourceId"].as_str().unwrap_or_default();
                    let key = fields.label(template, false, false).0.text;
                    let Some(mut pic) =
                        artwork::image(e, &key, self.doc, self.styles, (p.width, p.height), |w, h| p.rect(w, h))
                    else {
                        continue;
                    };
                    boxes[i] = Some(pic.bounds);
                    if (plain && !template.contains("{attr."))
                        || (e["decorative"] == true
                            && (e["placement"]["anchor"]["to"] == "bleed"
                                || pic.bounds.width.max(pic.bounds.height) >= dpi * 150. / 25.4))
                        || !pictures.insert(key)
                    {
                        continue;
                    }
                    pic.decorative |= e["decorative"] == true;
                    Content::Image(Box::new(pic))
                }
                Some("rule") => {
                    let thickness = dim(&e["thickness"], dpi, self.styles.body.text.size, dpi / 144.);
                    boxes[i] = Some(p.rect(p.width.unwrap_or(p.room), p.height.unwrap_or(thickness)));
                    if plain || e["direction"] == "vertical" {
                        continue;
                    }
                    Content::Rule { color: Color::read(&e["color"], Color::BLACK), thickness }
                }
                _ => {
                    boxes[i] = Some(p.rect(p.width.unwrap_or(p.room), p.height.unwrap_or(p.depth)));
                    continue;
                }
            };
            result.elements.push(Element { key, bounds: boxes[i].unwrap(), content });
        }
        order(&mut result.elements, self.styles.body.rtl, near);
        result.hidden = !plain && !result.elements.iter().any(Element::is_title);
        Ok(Some(result))
    }
}
