//! The document tree of Postext 1.x, made from a composed book. The canvas,
//! the viewers and the PDF package of 1.x read it. Lengths are in layout
//! pixels, and the text of a vertical or right-to-left page is in the axes of
//! its flow, as they expect.
mod activity;
mod annotation;
mod block;
pub(crate) use block::style as style_of;
mod chip;
mod comic;
mod composed;
mod decor;
mod drawing;
mod ink;
mod label;
mod line;
mod marks;
mod math;
mod notices;
mod page;
mod resource;
mod segment;
mod slot;

use crate::{Color, Rect, Snapshot, Transform, vdt::Page};
use serde_json::{Map, Value, json};

/// A record with only the fields that it has.
#[derive(Default)]
struct Record(Map<String, Value>);

impl Record {
    fn set(&mut self, key: &str, value: impl Into<Value>) -> &mut Self {
        self.0.insert(key.into(), value.into());
        self
    }
    fn some(&mut self, key: &str, value: Option<impl Into<Value>>) -> &mut Self {
        if let Some(value) = value {
            self.set(key, value);
        }
        self
    }
    /// A field that 1.x writes only when it holds.
    fn flag(&mut self, key: &str, on: bool) -> &mut Self {
        if on {
            self.set(key, true);
        }
        self
    }
}

impl From<Record> for Value {
    fn from(record: Record) -> Self {
        Self::Object(record.0)
    }
}

fn rect(r: Rect) -> Value {
    json!({"x":r.x,"y":r.y,"width":r.width,"height":r.height})
}

fn hex(c: Color) -> String {
    let mut out = format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    if c.a != 255 {
        out += &format!("{:02x}", c.a);
    }
    out
}

/// A font as CSS writes it.
fn font(family: &str, weight: u16, italic: bool, size: f64) -> String {
    format!("{}{weight} {size}px {family}", if italic { "italic " } else { "" })
}

/// A page and the axes of its flow.
#[derive(Clone, Copy)]
struct Sheet<'a> {
    book: &'a Snapshot,
    page: &'a Page,
    axes: Transform,
    /// The frame that holds what is written.
    frame: Option<&'a crate::ComposedFrame>,
}

impl Sheet<'_> {
    /// A box on the axes of the flow. The text of a frame is written at its
    /// own size, and the frame scales the whole of it.
    fn place(&self, bounds: crate::Rect) -> crate::Rect {
        self.axes.bounds(self.frame.map_or(bounds, |f| f.exchange_surface(bounds)))
    }
}

impl Snapshot {
    /// The whole book as 1.x describes it, without its configuration.
    pub fn document_tree(&self) -> Value {
        let mut out = Record::default();
        let mut pages = Vec::with_capacity(self.page_count());
        let mut names = block::Names::of(self);
        for page in self.pages() {
            pages.push(page::write(self, page, &mut names));
        }
        let style = &self.styles().page;
        out.some(
            "binding",
            (self.styles().settings["page"]["binding"] == "right"
                || style.mirrored_flow
                || style.writing == crate::WritingMode::VerticalRl)
                .then_some("right"),
        );
        // That of the settings that the first chapter is set with.
        let book = self.styles();
        let own = self.chapter(0).filter(|_| book.settings["chapterStyles"].as_array().is_some_and(|l| !l.is_empty()));
        let own = own.map(|c| crate::layout::chapter_settings(self.document().config(), c));
        let own = own.and_then(|c| crate::Styles::resolve(&c, &book.locale).ok());
        out.set("baselineGrid", own.as_ref().unwrap_or(book).body.text.leading);
        out.set("trimOffset", self.page(0).map_or(0., |p| p.trim.x - p.bounds.x)).set("iterationCount", 1);
        let first = self.chapter(0);
        let mut metadata = first.map_or_else(|| json!({}), |c| c.front.metadata.clone());
        let front = crate::article::Front::new(self.document(), first, &self.styles().locale);
        for key in ["title", "subtitle", "author", "publishDate"] {
            if metadata.get(key).is_some() {
                metadata[key] = front.text(key).into_owned().into();
            }
        }
        out.set("metadata", metadata);
        // Where each field is written.
        let places = first.iter().flat_map(|c| c.front.fields.iter());
        let places: Map<String, Value> =
            places.map(|(k, r)| (k.clone(), json!({"start":r.start.utf16,"end":r.end.utf16}))).collect();
        if !places.is_empty() {
            out.set("metadataSources", places);
        }
        out.set("converged", self.statistics().converged);
        let mut notices = notices::write(self, &pages);
        for item in notices.iter_mut().filter_map(serde_json::Value::as_object_mut) {
            item.shift_remove(notices::CHAPTER);
        }
        out.set("pages", pages);
        if !notices.is_empty() {
            out.set("contentWarnings", notices);
        }
        let settings = notices::settings(self);
        if !settings.is_empty() {
            out.set("configWarnings", settings);
        }
        if !self.restarts.is_empty() {
            out.set("pageNumberRestarts", self.restarts.to_vec());
        }
        let exercises = activity::records(self);
        if !exercises.is_empty() {
            out.set("exercises", exercises).set("exerciseDigital", self.exercises().digital.interchange());
        }
        let lists = [
            ("anchors", marks::anchors(self)),
            ("indexMarks", marks::index(self)),
            ("partMarks", marks::parts(self, &names)),
        ];
        for (key, list) in lists {
            if !list.is_empty() {
                out.set(key, list);
            }
        }
        out.into()
    }

    /// One page of [Self::document_tree]. The names of its blocks are only
    /// unique within it.
    pub fn page_tree(&self, index: usize) -> Option<Value> {
        Some(page::write(self, self.page(index)?, &mut block::Names::of(self)))
    }
}
