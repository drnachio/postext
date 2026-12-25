//! What the template of a composed page prints round the title of the page,
//! before the page has a size. A story in the flow sets it above the title.
use super::{
    Numbers, PageTotals, RunningChapter,
    fields::{Fields, wanted},
    marks::Words,
};
use crate::{
    Block, BlockId, Color, Resource, Result, Styles,
    article::Front,
    composed::Template,
    layout::{
        Outline,
        design::art::Source,
        heading_story::{Label, label_style},
        objects,
    },
    markup::Attributes,
    style::{array, dim},
    vdt::Image,
};
use serde_json::Value;

pub(crate) enum Matter {
    /// Words, and the attribute of the fence when they are only that.
    Words {
        key: String,
        label: Box<Label>,
        attribute: Option<String>,
    },
    Picture(Box<Image>),
}
/// The number that a template draws on its title.
pub(crate) struct Badge {
    pub label: Box<Label>,
    pub fill: Option<Color>,
}
#[derive(Default)]
pub(crate) struct Around {
    pub above: Vec<Matter>,
    /// The ground that the title stands on.
    pub band: Option<Color>,
    pub badge: Option<Badge>,
    /// The number of the title, when the template prints it.
    pub number: Option<String>,
    /// The colour of the whole page.
    pub tint: Option<Color>,
}

/// Where an element stands against the frame of the title.
#[derive(PartialEq)]
enum Side {
    Above,
    On,
    Away,
}
fn side(element: &Value, title: Option<&str>) -> Side {
    let place = &element["placement"];
    let to = place["anchor"]["to"].as_str().unwrap_or("container");
    let edge = place["anchor"]["edge"].as_str().unwrap_or("top-left");
    let raised = place["offset"]["y"]["value"].as_f64().is_some_and(|y| y < 0.);
    match to.strip_prefix('#') {
        Some(name) if title == Some(name) && (raised || edge == "above") => Side::Above,
        Some(name) if title == Some(name) => Side::On,
        None if matches!(to, "page" | "bleed" | "container") && edge.starts_with("top") => Side::Above,
        _ => Side::Away,
    }
}

/// The attribute of a text that prints nothing else.
fn sole(content: &str) -> Option<&str> {
    let name = content.trim().strip_prefix("{attr.")?.strip_suffix('}')?;
    name.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.')).then_some(name)
}

fn readable(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric)
}

/// A page or a module as the text of a book finds it.
pub(crate) struct Site<'a> {
    pub styles: &'a Styles,
    pub outline: &'a Outline,
    pub doc: &'a crate::Document,
    pub template: &'a Template,
    /// The fence and its attributes.
    pub attrs: &'a Attributes,
    pub at: BlockId,
    /// The metadata of the book.
    pub meta: &'a Value,
}

impl Site<'_> {
    /// The frame that takes a heading of this level.
    pub fn frame(&self, title: &Block) -> Option<&str> {
        let crate::BlockKind::Heading(level) = title.kind else { return None };
        let takes = format!("h{level}");
        self.template.frames().iter().find(|f| f["takes"] == *takes)?["name"].as_str()
    }

    fn elements(&self) -> impl Iterator<Item = &Value> {
        let list = array(&self.template.settings()["decoration"]["elements"]);
        let paired = list.iter().any(|e| e["parity"] == "odd");
        list.iter().filter(move |e| {
            e["enabled"] != false && !(paired && e["parity"] == "even") && wanted(e, |name| self.attrs.get(name))
        })
    }

    /// What is printed round `title`. Without a title only what the fence
    /// says is given, wherever the template puts it: it is text of the page
    /// that the reader would not see elsewhere. `plain` leaves out what the
    /// template draws by itself.
    pub fn around(&self, title: Option<(BlockId, &Block)>, plain: bool) -> Result<Around> {
        let mut out = Around::default();
        let frame = title.and_then(|(_, b)| self.frame(b));
        let last = title.map_or(self.at, |(id, _)| id);
        let empty = RunningChapter::default();
        let chapter = self.outline.chapters.range(..=last).next_back().map_or(&empty, |(_, c)| c);
        let front = Front::merged(self.meta, &self.styles.locale);
        let total = PageTotals::marked("");
        let words = Words::default();
        let number = title
            .and_then(|(id, _)| self.outline.heading_values.get(&id))
            .map(|&n| self.styles.numerals.format(n.into(), "decimal"));
        let numbers = Numbers::only(number.as_deref());
        let fields = Fields {
            styles: self.styles,
            label: "",
            total: &total,
            front: &front,
            chapter,
            top: chapter,
            part: None,
            module: None,
            attrs: Some(self.attrs),
            words: &words,
            numbers: Some(&numbers),
            palette: None,
        };
        let from_fence = |text: &str| text.contains("{attr.");
        for e in self.elements() {
            let place = side(e, frame);
            match e["kind"].as_str() {
                Some("box") => {
                    let fill = Color::read(&e["style"]["backgroundColor"], Color::CLEAR);
                    if fill.a == 0 {
                        continue;
                    }
                    let size = &e["placement"]["size"];
                    let whole = matches!(e["placement"]["anchor"]["to"].as_str(), Some("page" | "bleed"))
                        && size["width"] == "fill"
                        && size["height"] == "fill";
                    if whole {
                        if out.tint.is_none() && fill != Color::WHITE {
                            out.tint = Some(fill);
                        }
                    } else if place == Side::On {
                        out.band = Some(fill);
                    }
                }
                Some("text") => {
                    let content = e["content"].as_str().unwrap_or_default();
                    if content.contains("{headingNumber") {
                        out.number.clone_from(&number);
                        if place == Side::On && out.badge.is_none() && number.is_some() {
                            let label = Box::new(label_style(self.styles, e)?);
                            let fill = Color::read(&e["box"]["backgroundColor"], Color::CLEAR);
                            out.badge = Some(Badge { label, fill: (fill.a > 0).then_some(fill) });
                        }
                        continue;
                    }
                    let print = if frame.is_some() { place == Side::Above } else { from_fence(content) };
                    if !print || plain && !from_fence(content) {
                        continue;
                    }
                    let text = fields.label(content, false, e["inlineMarks"] == true).0.text;
                    if !readable(&text) {
                        continue;
                    }
                    let mut label = label_style(self.styles, e)?;
                    label.text = text.trim().to_owned();
                    out.above.push(Matter::Words {
                        key: e["id"].as_str().unwrap_or("text").to_owned(),
                        label: Box::new(label),
                        attribute: sole(content).filter(|k| self.attrs.contains_key(*k)).map(str::to_owned),
                    });
                }
                Some("image") => {
                    let name = e["resourceId"].as_str().unwrap_or_default();
                    let print = if frame.is_some() { place == Side::Above } else { from_fence(name) };
                    if !print || plain && !from_fence(name) {
                        continue;
                    }
                    let key = fields.label(name, false, false).0.text;
                    let Some(resource) = self.doc.resource(&key) else { continue };
                    if let Some(image) = self.picture(&key, resource) {
                        out.above.push(Matter::Picture(Box::new(image)));
                    }
                }
                _ => {}
            }
        }
        Ok(out)
    }

    /// A picture of the template, no taller than a part of the text.
    fn picture(&self, key: &str, resource: &Resource) -> Option<Image> {
        let spec = resource.editorial(self.doc);
        let area = self.styles.page.content_area(0);
        let slot = objects::ImageSlot::Container;
        let (mut image, _) = objects::image(key, &spec, area.width, f64::MAX, self.styles, None, slot);
        let b = &mut image.bounds;
        if image.file.is_none() && image.svg.is_none() || b.width <= 0. || b.height <= 0. {
            return None;
        }
        let scale = (area.height * 0.45 / b.height).min(1.);
        b.width *= scale;
        b.height *= scale;
        image.crop = None;
        Some(image)
    }

    /// The writing lines of a ruled frame that the author left empty: how
    /// many, their distance and their colour.
    pub fn rules(&self, frame: &Value) -> Option<(usize, f64, Color)> {
        let rules = frame["rules"].as_object()?;
        let dpi = self.styles.page.dpi;
        let body = &self.styles.body.text;
        let named = self.styles.settings["calloutStyles"].as_array()?.iter().find(|s| s["id"] == frame["style"]);
        let line = match named {
            Some(style) => {
                self.styles.callout_body(&self.styles.callout_configuration(Some(style)).0["body"]).ok()?.text.leading
            }
            None => body.leading,
        };
        let every = rules.get("every").filter(|v| v.is_object());
        let pitch = every.map_or(line, |v| dim(v, dpi, body.size, line));
        let height = [&frame["height"], &frame["minHeight"]].into_iter().find(|v| v["value"].is_number())?;
        let count = ((dim(height, dpi, body.size, 0.) + 0.5) / pitch).floor();
        let color = Color::read(rules.get("color").unwrap_or(&Value::Null), Color::from_hex("#9a9a9a")?);
        (pitch > 0. && (1. ..=200.).contains(&count)).then_some((count as usize, pitch, color))
    }
}
