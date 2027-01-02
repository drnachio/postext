//! The document tree of Postext 1.x, made from a composed book. The canvas,
//! the viewers and the PDF package of 1.x read it. Lengths are in layout
//! pixels, and the text of a vertical or right-to-left page is in the axes of
//! its flow, as they expect.
mod activity;
mod annotation;
mod block;
mod carried;
mod cell;
pub(crate) use block::style as style_of;
pub(crate) use cell::lengthened;
mod chip;
mod comic;
mod composed;
mod decor;
mod drawing;
pub(crate) use drawing::diagram as diagram_score;
mod frame;
mod held;
mod ink;
mod joined;
mod label;
mod line;
mod marks;
mod math;
mod notices;
mod order;
mod page;
mod path_text;
mod print;
mod resource;
mod segment;
mod slot;
pub(crate) mod unplaced;
pub(crate) mod value;

use crate::{Color, Rect, Snapshot, TextStyle, Transform, style::figures, vdt::Page};
use value::{Map, Value, json};

/// A record with only the fields that it has.
#[derive(Clone, Default)]
struct Record(Map);

impl Record {
    fn set(&mut self, key: &'static str, value: impl Into<Value>) -> &mut Self {
        self.0.insert(key, value.into());
        self
    }
    fn some(&mut self, key: &'static str, value: Option<impl Into<Value>>) -> &mut Self {
        if let Some(value) = value {
            self.set(key, value);
        }
        self
    }
    /// A field that 1.x writes only when it holds.
    fn flag(&mut self, key: &'static str, on: bool) -> &mut Self {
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

/// The content rectangle is relative to the frame, on the same axes as its blocks.
fn inner(frame: Rect, body: Rect) -> Value {
    rect(Rect { x: body.x - frame.x, y: body.y - frame.y, ..body })
}

fn hex(c: Color) -> String {
    let mut out = format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    if c.a != 255 {
        out += &format!("{:02x}", c.a);
    }
    out
}

/// A family as CSS writes it. A name that CSS does not take bare is quoted.
fn quoted(family: &str) -> std::borrow::Cow<'_, str> {
    let family = crate::font::instances::first(family);
    let bare = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c.is_whitespace();
    if family.chars().all(bare) && !family.split_whitespace().any(|w| w.starts_with(|c: char| c.is_ascii_digit())) {
        return family.into();
    }
    format!("\"{}\"", family.replace('\\', "\\\\").replace('"', "\\\"")).into()
}

/// A font as CSS writes it, before the family that has the symbols of the book.
fn single_family(family: &str, weight: u16, italic: bool, size: f64) -> String {
    format!("{}{weight} {size}px {}", if italic { "italic " } else { "" }, quoted(family))
}

fn font(book: &Snapshot, family: &str, weight: u16, italic: bool, size: f64) -> String {
    let mut out = single_family(family, weight, italic, size);
    if let Some(symbols) = book.fonts().symbol_family().filter(|s| *s != family) {
        out.push_str(", ");
        out.push_str(&quoted(symbols));
    }
    out
}

/// The font of a text, with the figures of its style.
fn styled(book: &Snapshot, text: &TextStyle, weight: u16, italic: bool, size: f64) -> String {
    let family = figures::tagged(&text.family, figures::mask(&text.features));
    font(book, &family, weight, italic, size)
}

/// A page and the axes of its flow.
#[derive(Clone, Copy)]
struct Sheet<'a> {
    book: &'a Snapshot,
    page: &'a Page,
    axes: Transform,
    /// The frame that holds what is written.
    frame: Option<&'a crate::ComposedFrame>,
    /// The styles of the chapters on the page that have styles of their own.
    looks: &'a [(usize, std::sync::Arc<crate::Styles>)],
}

impl<'a> Sheet<'a> {
    /// The styles around a fragment: those of its chapter, in the colours of
    /// its part and its section.
    fn styles(&self, f: &crate::Fragment) -> &'a crate::Styles {
        let own = self.looks.iter().find(|(chapter, _)| *chapter == f.block.chapter);
        own.map_or_else(|| self.book.styles(), |(_, styles)| styles)
    }
    /// A box on the axes of the flow. The text of a frame is written at its
    /// own size, and the frame scales the whole of it.
    fn place(&self, bounds: crate::Rect) -> crate::Rect {
        self.axes.bounds(self.frame.map_or(bounds, |f| f.exchange_surface(bounds)))
    }
}

pub use block::ExchangeBlock;
pub use held::HeldTree;

impl Snapshot {
    /// The whole book as 1.x describes it, without its configuration.
    pub fn document_tree(&self) -> serde_json::Value {
        let names = block::Names::of(self);
        let pages = self.pages_tree(&names);
        let mut out = serde_json::Value::from(Value::from(self.around(&pages, &names)));
        let all = crate::parallel::map(&pages, crate::parallel::workers(), || (), |_, p| serde_json::Value::from(p));
        out["pages"] = all.into();
        out
    }

    fn pages_tree(&self, names: &block::Names) -> Vec<Value> {
        let pages: Vec<_> = self.pages.iter().collect();
        crate::parallel::map(&pages, crate::parallel::workers(), || (), |_, p| page::write(self, p, names))
    }

    fn tree(&self) -> Value {
        let names = block::Names::of(self);
        let pages = self.pages_tree(&names);
        let mut out = self.around(&pages, &names);
        out.set("pages", pages);
        out.into()
    }

    /// The members of [Self::document_tree] but its pages. `pages` has at
    /// least those whose designs the findings look into.
    fn around(&self, pages: impl IntoIterator<Item = impl std::borrow::Borrow<Value>>, names: &block::Names) -> Record {
        let mut out = Record::default();
        out.some("binding", (self.styles().settings["page"]["binding"] == "right").then_some("right"));
        // That of the settings that the first chapter is set with.
        let book = self.styles();
        // Canvas uses the number in its CSS font size to select opsz.
        // A worker can hand the page to a painter without the font files.
        if book.page.dpi != 96. && self.fonts().optical() {
            let mut families = self.fonts().optical_families().collect::<Vec<_>>();
            families.sort_unstable();
            families.dedup();
            out.set("opticalFonts", families);
        }
        let own = self.chapter(0).filter(|_| book.settings["chapterStyles"].as_array().is_some_and(|l| !l.is_empty()));
        let start = &book.start;
        let own = own.and_then(|_| names.chapter(0));
        out.set("baselineGrid", own.unwrap_or(book).body.text.leading);
        out.set("trimOffset", self.page(0).map_or(0., |p| p.trim.x - p.bounds.x)).set("iterationCount", 1);
        out.flag("editing", self.document().editing());
        let mut transferred = std::collections::BTreeSet::new();
        if self.document().context().is_some_and(|c| !c.later.is_empty()) {
            let pending = self
                .pages()
                .filter_map(|p| p.composed.as_ref()?.outgoing.as_deref())
                .flat_map(|out| {
                    transferred.extend(out.transferred.iter().copied());
                    &out.jumps
                })
                .map(Value::from)
                .collect::<Vec<_>>();
            if !pending.is_empty() {
                out.set("pendingJumps", pending);
            }
        }
        // What the book goes on from.
        out.some("pageIndexOffset", start.pages.filter(|n| *n > 0));
        out.some("chapterOrdinalOffset", start.headings.map(|h| h[0]).filter(|n| *n > 0));
        out.some("partStart", start.part.as_ref().map(|_| Value::from(&start.to_value()["part"])));
        out.some("bookPageCount", start.total);
        out.flag("afterPartPage", start.after_part && book.settings["parts"]["page"] != false);
        let first = self.chapter(0);
        let mut metadata = first.map_or_else(|| json!({}), |c| Value::from(&c.front.metadata));
        if let Some((given, own)) = self.document().metadata()["front"].as_object().zip(metadata.as_object_mut()) {
            let mut all: Map = given.iter().map(|(k, v)| (k.clone(), v.into())).collect();
            own.fields().iter().for_each(|(k, v)| all.insert(k.clone(), v.clone()));
            *own = all;
        }
        let front = crate::article::Front::new(self.document(), first, &self.styles().locale);
        for key in crate::article::PRINTED {
            let Some(value) = metadata.get(key) else { continue };
            let text = front.text(key);
            // A field that has no text is left out.
            if text.is_empty() && value.as_str().is_none() {
                metadata.as_object_mut().into_iter().for_each(|m| _ = m.shift_remove(key));
            } else {
                metadata[key] = text.into_owned().into();
            }
        }
        out.set("metadata", metadata);
        // Where each field is written.
        let places = first.iter().flat_map(|c| c.front.fields.iter());
        let places: Map = places.map(|(k, r)| (k.clone(), json!({"start":r.start.utf16,"end":r.end.utf16}))).collect();
        if !places.is_empty() {
            out.set("metadataSources", places);
        }
        out.set("converged", self.statistics().converged);
        let mut notices = notices::write(self, pages);
        let mut boxes = notices::boxes(self);
        notices.retain(|item| item["kind"] != "calloutOverflow");
        for item in notices.iter_mut().chain(&mut boxes).filter_map(Value::as_object_mut) {
            item.shift_remove(notices::CHAPTER);
        }
        if !notices.is_empty() {
            out.set("contentWarnings", notices);
        }
        if !boxes.is_empty() {
            out.set("warnings", boxes);
        }
        let settings = notices::settings(self);
        if !settings.is_empty() {
            out.set("configWarnings", settings);
        }
        if !self.restarts.is_empty() {
            out.set("pageNumberRestarts", self.restarts.to_vec());
        }
        #[cfg(feature = "csl")]
        if self.citation_footnotes() > 0 {
            out.set("citationFootnotes", self.citation_footnotes());
        }
        if let Some((last, restarted)) = crate::layout::last_line_number(self) {
            out.set("lastLineNumber", last).flag("lineNumberRestarted", restarted);
        }
        out.some("gridBalancing", grid_balancing(book, self.document().config()));
        let colors = print::colors(self);
        if !colors.is_empty() {
            out.set("printColors", colors);
        }
        let exercises = activity::records(self);
        if !exercises.is_empty() {
            out.set("exercises", exercises).set("exerciseDigital", self.exercises().digital.interchange());
        }
        let carried = carried::outline(self);
        let lists = [
            ("anchors", marks::anchors(self, &transferred, &carried)),
            ("indexMarks", marks::index(self, &transferred)),
            ("carriedOutline", carried),
            ("partMarks", marks::parts(self, names)),
        ];
        for (key, list) in lists {
            if !list.is_empty() {
                out.set(key, list);
            }
        }
        out
    }

    /// One page of [Self::document_tree]. The names of its blocks are only
    /// unique within it.
    pub fn page_tree(&self, index: usize) -> Option<serde_json::Value> {
        self.sheet_tree(index).map(Into::into)
    }

    /// Project one page at a time with the same block identities as the book.
    pub(crate) fn sheet_values(&self) -> impl Iterator<Item = (&Page, Value)> {
        let names = block::Names::of(self);
        self.pages().map(move |page| (page, page::write(self, page, &names)))
    }

    pub(crate) fn sheet_tree(&self, index: usize) -> Option<Value> {
        Some(page::write(self, self.page(index)?, &block::Names::of(self)))
    }
}

/// Why the columns of a page on a character grid can end short.
fn grid_balancing(book: &crate::Styles, own: &serde_json::Value) -> Option<Value> {
    if book.settings["cjk"]["grid"]["enabled"] != true {
        return None;
    }
    let balancing = &book.settings["headings"]["balancing"];
    if balancing["enabled"] == false {
        let asked = !own["headings"]["balancing"]["enabled"].is_null();
        let vertical = book.settings["layout"]["writingMode"] == "vertical-rl";
        return (!asked && !vertical).then(|| json!({"off":true}));
    }
    (balancing["gridLines"] == "off").then(|| json!({"gridLines":"off"}))
}
