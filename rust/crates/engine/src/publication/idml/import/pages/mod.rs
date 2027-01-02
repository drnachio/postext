//! Preserve authored sheets, repeated page templates and threaded frames.
mod anchors;
mod jumps;
mod paths;
mod place;
mod write;
use super::super::{
    geometry::{Bounds, GraphicCrop, rectangle},
    spreads::{AnchorPosition, Item, Page, Side},
    story::{Direction, Orientation},
};
use super::{
    blocks::{BlockEnv, Kind, join},
    design::{self, Element, Words},
    frames::{FOOT_ROOM, Leaf, story, vertical},
    inline::Target,
    looks::own_text,
    pictures::Picture,
    setup::rounded,
    style::pt,
    *,
};
use Severity::*;
use std::collections::{HashMap, HashSet};
use std::ptr::{eq, from_ref};
pub(super) use write::Templates;

#[derive(Clone, Copy)]
struct Source<'a> {
    story: &'a Story,
    p: &'a [Paragraph],
    frames: &'a [FramePlace<'a>],
}
impl<'a> Source<'a> {
    fn of(t: &'a Thread<'a>) -> Self {
        Self { story: t.story, p: &t.paragraphs, frames: &t.frames }
    }
}
#[derive(Clone)]
enum Content<'a> {
    Text(Source<'a>),
    Picture(Option<String>),
    Box,
}
#[derive(Clone)]
struct Slot<'a> {
    leaf: Leaf<'a>,
    content: Content<'a>,
    b: Bounds,
    angle: f64,
    name: String,
    on_path: bool,
    style: Option<String>,
    continues: bool,
    next_piece: Option<usize>,
}
impl<'a> Slot<'a> {
    fn new(leaf: Leaf<'a>, content: Content<'a>, b: Bounds, angle: f64) -> Self {
        Self {
            leaf,
            content,
            b,
            angle,
            name: String::new(),
            on_path: false,
            style: None,
            continues: false,
            next_piece: None,
        }
    }
    fn text(&self) -> Option<Source<'a>> {
        if let Content::Text(t) = self.content { Some(t) } else { None }
    }
    fn dress(&mut self, ctx: &mut Context<'a>, place: &str) -> Result<()> {
        let item = self.leaf.item;
        let look = ctx.box_look(item, place)?;
        if look.fill.is_some() || look.stroke.is_some() {
            self.style = Some(ctx.callout(item, &look, false))
        }
        Ok(())
    }
}
struct Sheet<'a> {
    page: &'a Page,
    slots: Vec<Slot<'a>>,
    order: Vec<usize>,
    decoration: Vec<Value>,
    words: Words,
    jumps: Vec<jumps::Jump<'a>>,
}
impl<'a> Sheet<'a> {
    fn new(page: &'a Page) -> Self {
        Self {
            page,
            slots: Vec::new(),
            order: Vec::new(),
            decoration: Vec::new(),
            words: Words::new(),
            jumps: Vec::new(),
        }
    }
    fn name_slots(&mut self) {
        self.order = (0..self.slots.len()).collect();
        self.order.sort_by(|&i, &j| {
            let (a, b) = (&self.slots[i], &self.slots[j]);
            rounded(a.b.top / 6., 1.)
                .total_cmp(&rounded(b.b.top / 6., 1.))
                .then_with(|| a.b.left.total_cmp(&b.b.left))
                .then_with(|| a.leaf.z.total_cmp(&b.leaf.z))
        });
        let mut counts = [0usize; 3];
        for &i in &self.order {
            let s = &mut self.slots[i];
            let (k, prefix) = match s.content {
                Content::Text(_) => (0, "t"),
                Content::Picture(_) => (1, "p"),
                Content::Box => (2, "b"),
            };
            counts[k] += 1;
            s.name = format!("{prefix}{}", counts[k])
        }
    }
}
// The slot vector stays in placement order. Names and reading order
// can change without invalidating links and split-frame continuations.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Address {
    page: usize,
    slot: usize,
}
#[derive(Default)]
struct Sheets<'a> {
    all: Vec<Sheet<'a>>,
    by_item: HashMap<&'a str, Address>,
    jumped: HashSet<*const Item>,
}
impl<'a> Sheets<'a> {
    fn slot(&self, a: Address) -> &Slot<'a> {
        &self.all[a.page].slots[a.slot]
    }
}
impl Context<'_> {
    pub fn pages(&mut self) -> Result<Vec<Chapter>> {
        let mut sheets = Sheets::default();
        sheets.collect(self)?;
        sheets.anchor(self)?;
        sheets.cut(self)?;
        for sheet in &mut sheets.all {
            sheet.name_slots()
        }
        sheets.write(self)
    }
}
pub(super) fn focus(c: GraphicCrop) -> Value {
    json!({"x":rounded(c.x+c.width/2.,10000.),"y":rounded(c.y+c.height/2.,10000.)})
}
pub(super) fn paint_order(items: &mut [Value]) {
    items.sort_by(|a, b| {
        let z = |v: &Value| {
            v["id"]
                .as_str()
                .and_then(|id| id.strip_prefix('s'))
                .and_then(|s| s.split_once('-').map_or(s, |(n, _)| n).parse::<f64>().ok())
                .unwrap_or(-1.)
        };
        z(a).total_cmp(&z(b))
    })
}
