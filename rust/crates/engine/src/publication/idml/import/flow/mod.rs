//! Reconstruct reflowable chapters and retain standalone designs.
mod attached;
mod chapters;
mod generated;
mod positions;
mod units;
use super::super::{
    design::{DestinationKind, Section},
    geometry::Bounds,
    spreads::{Item, ItemKind, Page},
    story::Orientation,
};
use super::{
    blocks::{BlockEnv, Chunk, Kind, join},
    design::{Element, Words},
    frames::{Leaf, reading_order, story},
    inline::{Env, Place, Target},
    looks::{Role, own_text},
    pages::Templates,
    pictures::{Picture, caption_label},
    setup::rounded,
    style::pt,
    *,
};
use Severity::*;
use generated::Generated;
use indexmap::IndexSet;
use positions::{Position, Shares};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::ptr::from_ref;
use units::Units;

struct Part {
    page: isize,
    chunks: Vec<Chunk>,
    lead: bool,
}
fn first_page(t: &Thread<'_>) -> isize {
    t.frames.iter().find(|f| f.page_index >= 0).map(|f| f.page_index).unwrap_or(isize::MAX)
}
struct Flow<'a> {
    main: Option<&'a Thread<'a>>,
    attrs: Vec<String>,
    shares: Shares,
    used: HashSet<String>,
    front: Vec<Part>,
    back: Vec<Part>,
    insert: BTreeMap<isize, Vec<Chunk>>,
    leads: HashMap<&'a str, Vec<Chunk>>,
    sections: VecDeque<(isize, &'a Section)>,
}
impl<'a> Flow<'a> {
    fn new(main: Option<&'a Thread<'a>>, words: Words) -> Self {
        let attrs = words.into_iter().map(|(k, v)| format!("{k}=\"{v}\"")).collect();
        Self {
            main,
            attrs,
            shares: Shares::new(main),
            used: HashSet::new(),
            front: Vec::new(),
            back: Vec::new(),
            insert: BTreeMap::new(),
            leads: HashMap::new(),
            sections: VecDeque::new(),
        }
    }
    fn main_is(&self, t: &Thread<'_>) -> bool {
        self.main.is_some_and(|s| std::ptr::eq(s, t))
    }
    fn put(&mut self, where_: Position, page: isize, chunks: Vec<Chunk>) {
        if chunks.is_empty() {
            return;
        }
        match where_ {
            Position::Before => self.front.push(Part { page, chunks, lead: false }),
            Position::After => self.back.push(Part { page, chunks, lead: false }),
            Position::At(i) => self.insert.entry(i).or_default().extend(chunks),
        }
    }
    fn emit(&mut self, ctx: &mut Context<'a>, t: &'a Thread<'a>, target: Target) -> Result<Vec<Chunk>> {
        ctx.counts.stories += 1;
        if let Some(kind) = Generated::kind(ctx.doc, t) {
            return Ok(kind.blocks(ctx, t));
        }
        let page = t.frames.iter().find_map(|f| f.page);
        let mut env = BlockEnv {
            target,
            heading_attrs: self.attrs.clone(),
            page_name: page.map(|p| p.name.as_str()),
            ..Default::default()
        };
        if let Some(p) = page
            && let Some(id) = ctx.page_anchor.get(p.id.as_str())
            && self.used.insert(id.clone())
        {
            env.pending.carry.push(format!(":anchor{{#{id}}}"));
        }
        if self.main_is(t) {
            env.insert = std::mem::take(&mut self.insert)
        }
        ctx.blocks(&t.paragraphs, &mut env)
    }
    fn units(&mut self, units: &mut Units<'a>) {
        for (page, chunks) in units.pages.drain(..) {
            self.put(self.shares.beside(page, 0.), page, chunks);
        }
        for (page, body, chunks) in units.openers.drain(..) {
            if !self.main_is(body) {
                self.leads.insert(&body.story.id, chunks);
            } else if let Some(n) = self.shares.opening(body, page) {
                self.put(Position::At(n), page, chunks)
            }
        }
    }
}
impl<'a> Context<'a> {
    pub fn flow(&mut self) -> Result<Vec<Chapter>> {
        let main = self.plan.main_story();
        let mut flow = Flow::new(main, self.heads()?);
        let mut leaves = Vec::new();
        for spread in &self.doc.layout.spreads {
            leaves.extend(self.leaves(spread)?)
        }
        let mut units = flow.standalone(self, &leaves)?;
        let captions = flow.pictures(self, &leaves, &units)?;
        flow.numbering(self);
        flow.units(&mut units);
        flow.bookmarks(self);
        flow.sides(self, &units, &captions)?;
        let chapters = flow.chapters(self)?;
        self.templates(units.templates.all);
        if !units.headings.is_empty()
            && let Some(styles) = self.config.entry("headingStyles").or_insert_with(|| json!([])).as_array_mut()
        {
            styles.extend(units.headings)
        }
        if main.is_some_and(|s| s.story.orientation == Orientation::Vertical) {
            self.config.entry("layout").or_insert_with(|| json!({}))["writingMode"] = json!("vertical-rl")
        }
        Ok(chapters)
    }
}
