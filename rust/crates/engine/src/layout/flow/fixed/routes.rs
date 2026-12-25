//! Carry a measured story across a named fence. The queue lives for one
//! book pass. It never rewrites manuscript offsets or retains a snapshot.
use super::{Content, Control, Item, Job, Plan, Prepared, Trials, fit::Cursor};
use crate::{
    BlockId, Error, Result,
    composed::{Story, Template, jump_priority},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Clone)]
pub(super) struct Origin {
    pub item: usize,
    pub cursor: Cursor,
    pub leaf: usize,
    pub from: Arc<str>,
    pub chapter: usize,
    pub page: usize,
    pub mark: Option<Arc<str>>,
    pub width: f64,
}

pub(super) struct Seat {
    first: BlockId,
    index: usize,
    pub name: String,
    pub leaf: usize,
    pub page: usize,
}
impl Seat {
    pub fn id(&self) -> Arc<str> {
        super::fit::identifier(self.index, &self.name, self.leaf)
    }
    pub fn chapter(&self) -> usize {
        self.first.chapter
    }
}
pub(super) struct Delivery {
    pub seat: Seat,
    pub origin: Origin,
    pub story: usize,
}
struct Incoming {
    name: String,
    indices: Vec<usize>,
    origin: Origin,
    items: Vec<Item>,
}
struct Target {
    first: BlockId,
    page: usize,
    index: usize,
    design: Arc<Template>,
    taken: BTreeSet<usize>,
    leaf: usize,
}
impl Target {
    fn choose(&mut self, goal: Option<&str>, head: &str, sender: &str) -> Option<Seat> {
        let frames = self.design.frames();
        let name = |k: usize| frames[k]["name"].as_str().filter(|s| !s.is_empty());
        let next = |taken: &BTreeSet<usize>, added: bool| {
            (0..frames.len())
                .filter(|k| !taken.contains(k))
                .filter_map(|k| Some((k, name(k)?)))
                .min_by_key(|&(k, n)| {
                    if !added {
                        jump_priority(n, goal, head, sender)
                    } else if n == head {
                        0
                    } else if frames[k]["flow"] == true {
                        1
                    } else if n == sender {
                        2
                    } else {
                        3
                    }
                })
                .map(|(_, n)| n)
        };
        let chosen = match next(&self.taken, self.leaf > 0) {
            Some(n) => n,
            None => {
                self.leaf += 1;
                self.taken.clear();
                next(&self.taken, true)?
            }
        };
        self.taken.extend(self.design.containing_chain(chosen));
        Some(Seat {
            first: self.first,
            index: self.index,
            name: chosen.to_owned(),
            leaf: self.leaf,
            page: self.page + self.leaf,
        })
    }
}

// One declaration per ID and chapter. A local earlier fence takes
// precedence over the same name in a later chapter.
type Index = BTreeMap<String, BTreeMap<usize, Target>>;

#[derive(Default)]
pub(in crate::layout) struct Routes {
    index: Option<Index>,
    pending: BTreeMap<BlockId, Vec<Incoming>>,
    // A fully occupied receiver can have overflow of its own. Its
    // first available generation is only known once it has been fit.
    deferred: bool,
    relinks: Vec<(usize, Arc<str>, Arc<str>)>,
}
impl Routes {
    fn index(plan: &Plan<'_>, job: &Job<'_>) -> Result<Index> {
        let mut destinations = Index::new();
        let catalog = plan.styles.templates();
        for (chapter, parsed) in plan.chapters.iter().enumerate() {
            let input = &plan.doc.chapter(chapter).ok_or(Error::InvalidPosition)?.source;
            for source in parsed.page_sources(input) {
                job.cancel.check()?;
                let source = source?;
                let Some(name) = source.fence.attrs.get("id").filter(|s| !s.is_empty()) else { continue };
                let entries = destinations.entry(name.clone()).or_default();
                if entries.contains_key(&chapter) {
                    continue;
                }
                let Some(mut page) = catalog.plan(parsed, &source)? else { continue };
                let first = BlockId { chapter, index: source.blocks.start };
                let at = Prepared::variant(plan, first, &source, &mut page)?.0;
                let taken = page.stories.iter().flat_map(|s| page.template.chain(&s.head)).collect();
                entries.insert(
                    chapter,
                    Target { first, page: at, index: source.index, design: page.template, taken, leaf: 0 },
                );
            }
        }
        Ok(destinations)
    }
    pub(in crate::layout) fn streaming(&self) -> bool {
        !self.deferred
    }
    pub(super) fn relink(&mut self, origin: &Origin, id: Arc<str>) {
        self.relinks.push((origin.item, origin.from.clone(), id));
    }
    pub(in crate::layout) fn finish(self, items: &mut [Item]) -> Result<()> {
        if !self.pending.is_empty() {
            return Err(Error::Layout("a named page did not receive its pending stories".into()));
        }
        for (index, from, to) in self.relinks {
            let Some(Item { content: Content::Control(Control::Sheets(set)), .. }) = items.get_mut(index) else {
                return Err(Error::InvalidPosition);
            };
            let set = Arc::get_mut(set).ok_or(Error::InvalidPosition)?;
            let mut linked = false;
            for sheet in &mut set.pages {
                let Some(i) = sheet.info.frames.iter().position(|f| f.id == from) else { continue };
                let page = Arc::get_mut(&mut sheet.info).ok_or(Error::InvalidPosition)?;
                let frames = Arc::get_mut(&mut page.frames).ok_or(Error::InvalidPosition)?;
                frames[i].continues_to = Some(to.clone());
                linked |= frames[i].facing.is_none();
                // Only an open spread can contain a second view.
                if !set.spread {
                    break;
                }
            }
            if !linked {
                return Err(Error::InvalidPosition);
            }
        }
        Ok(())
    }
}
impl Trials<'_, '_> {
    /// Whether a page of the chapter has this name, wherever it stands.
    pub(super) fn has_page(&self, target: &str, chapter: usize) -> bool {
        self.routes.index.as_ref().and_then(|i| i.get(target)).is_some_and(|pages| pages.contains_key(&chapter))
    }
    pub(super) fn reserve(
        &mut self,
        input: &Prepared,
        (target, goal): (&str, Option<&str>),
        head: &str,
        sender: &str,
        job: &Job<'_>,
    ) -> Result<Option<Seat>> {
        if self.routes.index.is_none() {
            self.routes.index = Some(Routes::index(self.plan, job)?);
        }
        let Some((_, page)) = self
            .routes
            .index
            .as_mut()
            .and_then(|i| i.get_mut(target))
            .and_then(|entries| entries.range_mut(input.chapter..).next())
        else {
            return Ok(None);
        };
        if page.first.chapter == input.chapter && page.first.index < input.source.blocks.end {
            return Ok(None);
        }
        Ok(page.choose(goal, head, sender))
    }
    pub(super) fn dispatch(&mut self, stories: &mut [Vec<Item>], logical: &mut [Story]) {
        for Delivery { seat, origin, story } in self.outgoing.drain(..) {
            self.routes.deferred |= seat.leaf > 0;
            self.routes.pending.entry(seat.first).or_default().push(Incoming {
                name: seat.name,
                indices: std::mem::take(&mut logical[story].indices),
                origin,
                items: std::mem::take(&mut stories[story]),
            });
        }
    }
    pub(super) fn receive(
        &mut self,
        first: BlockId,
        input: &mut Prepared,
        stories: &mut Vec<Vec<Item>>,
        job: &Job<'_>,
    ) -> Result<()> {
        let Some(batch) = self.routes.pending.remove(&first) else { return Ok(()) };
        for Incoming { name, origin, mut items, indices } in batch {
            let frame = input.plan.template.frame_index(&name).ok_or(Error::InvalidPosition)?;
            let width = input.formats[frame].measure;
            if (width - origin.width).abs() > 1e-8 {
                self.reflow(&mut items, origin.cursor, width, job)?;
            }
            input.received.insert(stories.len(), origin);
            input.plan.stories.push(Story { head: name, indices, fence: None, cap_heading: None });
            stories.push(items);
        }
        Ok(())
    }
}
