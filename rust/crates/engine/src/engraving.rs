//! Music written as notation. The engine reserves the room of a score and
//! breaks it between systems. Drawing the notes is left to the host, which
//! asks what to engrave and hands the systems back as pictures.
use crate::{Snapshot, Styles, style::dim, vdt::Object};
use serde_json::Value;
use std::{fmt::Write, sync::Arc};

mod flatten;
mod path;
mod render;
mod text;
mod times;
pub use render::{DrawnSystem, ScoreRenderer};

/// One system of an engraved score, never cut by the layout.
#[derive(Clone, Debug, PartialEq)]
pub struct EngravedSystem {
    /// Width in the pixels of the page.
    pub width: f64,
    /// Height in the pixels of the page.
    pub height: f64,
    /// A complete SVG document. `currentColor` is the ink of the style.
    pub svg: Arc<str>,
}

/// A score drawn by the host for a given width, found by its source.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Engraving {
    /// Notation: `abc`, `musicxml`, `mei` or `humdrum`.
    pub format: Arc<str>,
    /// Source as written in the document.
    pub source: Arc<str>,
    /// Width it was drawn for.
    pub width: f64,
    /// Height of a staff it was drawn with.
    pub staff_size: f64,
    /// Systems in reading order.
    pub systems: Vec<EngravedSystem>,
    /// Title read from the notation, for a score without a description.
    pub title: Option<Arc<str>>,
    /// Composer read from the notation.
    pub composer: Option<Arc<str>>,
}

/// What a host needs to know to draw a score that is still a blank room.
#[derive(Clone, Debug, PartialEq)]
pub struct ScoreRequest {
    /// Notation: `abc`, `musicxml`, `mei` or `humdrum`.
    pub format: Arc<str>,
    /// Source as written in the document.
    pub source: Arc<str>,
    /// Room for a system, in the pixels of the page.
    pub width: f64,
    /// Height of a staff of five lines.
    pub staff_size: f64,
    /// Family of the musical signs.
    pub music_font: Arc<str>,
    /// Family of lyrics, titles and directions.
    pub text_font: Arc<str>,
    /// Horizontal spacing, 1 being the usual one.
    pub spacing: f64,
    /// `none`, `system` or `every`.
    pub bar_numbers: Arc<str>,
}

/// The settings of `scoreStyle`, or of the named style laid over it.
#[derive(Clone, Copy)]
pub(crate) struct ScoreStyle<'a> {
    styles: &'a Styles,
    named: &'a Value,
    base: &'a Value,
}

impl<'a> ScoreStyle<'a> {
    pub fn of(styles: &'a Styles, name: Option<&str>) -> Self {
        let named = &styles.settings["scoreStyles"];
        let named = named.as_array().zip(name).and_then(|(all, id)| all.iter().find(|v| v["id"] == id));
        Self { styles, named: named.unwrap_or(&Value::Null), base: &styles.settings["scoreStyle"] }
    }
    fn get(&self, key: &str) -> &'a Value {
        if self.named[key].is_null() { &self.base[key] } else { &self.named[key] }
    }
    fn length(&self, key: &str, points: f64) -> f64 {
        let body = &self.styles.body;
        dim(self.get(key), body.dpi, body.text.size, points * body.dpi / 72.)
    }
    pub fn staff(&self) -> f64 {
        self.length("staffSize", 6. * 72. / 25.4).max(4.)
    }
    pub fn gap(&self) -> f64 {
        self.length("systemGap", 3. * 72. / 25.4)
    }
    pub fn before(&self) -> f64 {
        self.length("marginTop", 6.)
    }
    pub fn after(&self) -> f64 {
        self.length("marginBottom", 6.)
    }
    /// Systems kept together on each side of a break.
    pub fn least(&self) -> usize {
        self.get("minSystemsAtBreak").as_f64().map_or(1, |n| n.round().max(1.) as usize)
    }
    pub fn ink(&self) -> crate::Color {
        crate::Color::read(self.get("color"), self.styles.body.text.color)
    }
    /// Family of lyrics, titles and directions.
    pub fn family(&self) -> &'a str {
        self.get("textFont").as_str().filter(|s| !s.is_empty()).unwrap_or(&self.styles.body.text.family)
    }

    /// The drawing made for this width. One made for a wider room is
    /// reduced to fit; failing that, the widest there is stands as it is.
    pub fn engraving<'d>(&self, doc: &'d crate::Document, score: &Value, width: f64) -> Option<&'d Engraving> {
        let (format, source) = (score["format"].as_str()?, score["source"].as_str()?.trim());
        let staff = self.staff();
        doc.engravings()
            .iter()
            .filter(|e| &*e.format == format && e.source.trim() == source && !e.systems.is_empty())
            .min_by(|a, b| {
                let far = |e: &Engraving| {
                    let short = (width - e.width).max(0.);
                    ((e.staff_size - staff).abs() > 0.05, short > 0.5, (e.width - width).abs())
                };
                far(a).partial_cmp(&far(b)).unwrap_or(std::cmp::Ordering::Equal)
            })
    }

    pub(crate) fn request(&self, score: &Value, width: f64) -> Option<ScoreRequest> {
        let text = |key: &str, default: &str| Arc::from(self.get(key).as_str().unwrap_or(default));
        Some(ScoreRequest {
            format: score["format"].as_str()?.into(),
            source: score["source"].as_str()?.into(),
            width: width.max(40.),
            staff_size: self.staff(),
            music_font: text("musicFont", "Bravura"),
            text_font: text("textFont", &self.styles.body.text.family),
            spacing: self.get("spacing").as_f64().filter(|n| *n > 0.).unwrap_or(1.),
            bar_numbers: text("barNumbers", "system"),
        })
    }

    /// Several systems one under another, each at its own height, as one
    /// picture in the ink of the style. Without any it is a pale room.
    pub fn picture(&self, systems: &[(f64, &EngravedSystem)], width: f64, height: f64) -> Arc<str> {
        let c = self.ink();
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\" color=\"#{:02x}{:02x}{:02x}\">",
            c.r, c.g, c.b
        );
        if systems.iter().all(|(_, s)| s.svg.is_empty()) {
            out.push_str("<rect width=\"100%\" height=\"100%\" fill=\"#a0a0a0\" fill-opacity=\"0.15\"/>");
        }
        for (y, system) in systems {
            // A nested drawing keeps the scale of its own view box.
            let Some(at) = system.svg.find("<svg") else { continue };
            let Some(end) = system.svg[at..].find('>') else { continue };
            let head = &system.svg[at + 4..at + end];
            write!(out, "<svg y=\"{y}\" width=\"{}\" height=\"{}\"", system.width, system.height)
                .expect("write to a string");
            if !head.contains("viewBox") {
                write!(out, " viewBox=\"0 0 {} {}\"", system.width, system.height).expect("write to a string");
            }
            out.push_str(&without_place(head));
            out.push_str(&system.svg[at + end..]);
        }
        out.push_str("</svg>");
        out.into()
    }
}

/// The attributes of a root element but those the nested one sets itself.
fn without_place(head: &str) -> String {
    let mut out = String::new();
    let mut rest = head;
    while let Some(eq) = rest.find('=') {
        let name = rest[..eq].trim();
        let value = rest[eq + 1..].trim_start();
        let Some(quote) = value.chars().next().filter(|c| matches!(c, '"' | '\'')) else { break };
        let Some(end) = value[1..].find(quote) else { break };
        if !matches!(name, "x" | "y" | "width" | "height") {
            write!(out, " {name}={}", &value[..end + 2]).expect("write to a string");
        }
        rest = &value[end + 2..];
    }
    if rest.trim_end().ends_with('/') {
        out.push('/');
    }
    out
}

impl Engraving {
    /// Spoken name: the title and the composer the notation carries.
    pub(crate) fn name(&self) -> String {
        [&self.title, &self.composer]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl Snapshot {
    /// The scores that wait for their notes, in reading order. Draw them
    /// and compose the document again with [crate::Document::with_engravings].
    pub fn score_requests(&self) -> Vec<ScoreRequest> {
        let mut out: Vec<ScoreRequest> = Vec::new();
        let page = &self.styles().page;
        let column = page.frames(0, false).first().map_or(0., |r| page.page_to_flow(page.trim()).bounds(*r).width);
        for f in self.pages().flat_map(|p| p.fragments.iter()) {
            let block = self.block(f.block);
            let request = match f.object.as_deref() {
                Some(Object::Vector { .. }) => block.and_then(|b| {
                    let score = b.model.as_ref().filter(|_| matches!(b.kind, crate::BlockKind::Score(_)))?;
                    let style = ScoreStyle::of(self.styles(), b.attrs.get("style").map(String::as_str));
                    if style.engraving(self.document(), score, column).is_some() {
                        return None;
                    }
                    style.request(score, column)
                }),
                Some(Object::Image(img)) if img.file.is_none() => self.document().resource(&img.id).and_then(|r| {
                    let score = &r.metadata()["score"];
                    let style = ScoreStyle::of(self.styles(), score["styleId"].as_str());
                    if style.engraving(self.document(), score, img.bounds.width).is_some() {
                        return None;
                    }
                    style.request(score, img.bounds.width)
                }),
                _ => None,
            };
            if let Some(request) = request.filter(|r| !out.contains(r)) {
                out.push(request);
            }
        }
        out
    }
}
