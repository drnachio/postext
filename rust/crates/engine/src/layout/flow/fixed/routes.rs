//! Carry a measured story across a named fence. The queue lives for one
//! book pass. It never rewrites manuscript offsets or retains a snapshot.
use super::{Content, Control, Item, Job, Plan, Prepared, Trials, fit::Cursor};
mod chapters;
use crate::{
    BlockId, Diagnostic, Error, Result,
    composed::{Story, Template, jump_priority},
    markup::Attributes,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Clone)]
pub(super) struct Origin {
    /// Incoming from another host layout. The chapter stored in `chapter`
    /// is the sending chapter of that book, even when it is numbered zero.
    pub remote: bool,
    pub item: usize,
    pub cursor: Cursor,
    pub leaf: usize,
    pub from: Arc<str>,
    pub chapter: usize,
    pub page: usize,
    pub mark: Option<Arc<str>>,
    /// The frame that names its pieces: the one that sent it when it waits
    /// for an added page.
    pub slot: Arc<str>,
    pub width: f64,
    /// Its columns and the gap between them.
    pub columns: (usize, f64),
    /// What the fence of the story says.
    pub attrs: Option<(BlockId, Arc<Attributes>)>,
}

pub(super) struct Seat {
    /// The host has named the chapter but has not laid out its frames.
    external: Option<chapters::Destination>,
    first: BlockId,
    index: usize,
    pub name: String,
    pub slot: Arc<str>,
    pub leaf: usize,
    pub page: usize,
}
impl Seat {
    pub fn id(&self) -> Option<Arc<str>> {
        self.external.is_none().then(|| super::fit::identifier(self.index, &self.slot, self.leaf))
    }
    pub fn destination(&self, here: usize) -> Option<usize> {
        self.external.as_ref().map(|d| d.chapter).or_else(|| (self.first.chapter != here).then_some(self.first.chapter))
    }
}
pub(super) struct Delivery {
    pub seat: Seat,
    pub origin: Origin,
    pub story: usize,
}
/// Complete a provisional link once the receiving sheet has an address.
/// A painted copy on the opposite side of the fold cannot send a story.
pub(super) fn link_sender(pages: &mut [super::Sheet], from: &str, to: Arc<str>) -> Result<()> {
    for sheet in pages.iter_mut().rev() {
        let Some(i) = sheet.info.frames.iter().position(|f| f.id.as_ref() == from && f.facing.is_none()) else {
            continue;
        };
        let page = Arc::get_mut(&mut sheet.info).ok_or(Error::InvalidPosition)?;
        let frames = Arc::get_mut(&mut page.frames).ok_or(Error::InvalidPosition)?;
        frames[i].continues_to = Some(to);
        return Ok(());
    }
    Err(Error::InvalidPosition)
}

struct Incoming {
    name: String,
    indices: Vec<usize>,
    origin: Origin,
    items: Vec<Item>,
    /// The page that the story was read in, when it holds more than text.
    page: Option<Arc<Prepared>>,
}
#[derive(Clone)]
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
        // An added page holds the modules that had no room, not a story.
        let module = |k: &usize| self.design.instances().iter().any(|m| m.frames().any(|i| i == *k));
        let next = |taken: &BTreeSet<usize>, added: bool| {
            (0..frames.len())
                .filter(|k| !taken.contains(k) && !(added && module(k)))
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
            external: None,
            first: self.first,
            index: self.index,
            name: chosen.to_owned(),
            slot: if self.leaf > 0 { sender } else { chosen }.into(),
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
    notes: chapters::Notes,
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
        let documents =
            if plan.doc.context().is_some_and(|c| !c.arrivals.is_empty()) { 1 } else { plan.chapters.len() };
        for (chapter, parsed) in plan.chapters.iter().take(documents).enumerate() {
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
        if !origin.remote {
            self.relinks.push((origin.item, origin.from.clone(), id));
        }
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
            link_sender(&mut set.pages, &from, to)?;
        }
        Ok(())
    }
}
impl Trials<'_, '_> {
    /// Whether a page of the chapter has this name, wherever it stands.
    fn has_page(&self, target: &str, chapter: usize) -> bool {
        self.routes.index.as_ref().and_then(|i| i.get(target)).is_some_and(|pages| pages.contains_key(&chapter))
    }
    fn reserve(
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
    /// The page of the book that a frame sends its story to, when it names
    /// one that comes later.
    pub(super) fn aim(&mut self, input: &Prepared, k: usize, job: &Job<'_>) -> Result<Option<usize>> {
        let rule = input.plan.template.frames()[k]["overflow"]["continueIn"].as_str();
        let Some((target, _)) = rule.and_then(|rule| input.source.jump(rule)) else { return Ok(None) };
        Ok(self.later(input, &target, job)?.map(|page| page.page + page.leaf))
    }
    /// The page with a name that comes after this one.
    fn later(&mut self, input: &Prepared, target: &str, job: &Job<'_>) -> Result<Option<&Target>> {
        if self.routes.index.is_none() {
            self.routes.index = Some(Routes::index(self.plan, job)?);
        }
        let index = self.routes.index.as_ref();
        let page = index.and_then(|i| i.get(target)?.range(input.chapter..).next()).map(|(_, page)| page);
        Ok(page.filter(|page| page.first.chapter != input.chapter || page.first.index >= input.source.blocks.end))
    }
    /// The design of a named page and the frame that would take a story now.
    pub(super) fn landing(
        &mut self,
        input: &Prepared,
        (target, goal): (&str, Option<&str>),
        (head, sender): (&str, &str),
        job: &Job<'_>,
    ) -> Result<Option<(Arc<Template>, usize)>> {
        let Some(mut page) = self.later(input, target, job)?.cloned() else { return Ok(None) };
        let seat = page.choose(goal, head, sender);
        Ok(seat.and_then(|seat| Some((page.design.clone(), page.design.frame_index(&seat.name)?))))
    }

    /// The place on a named page that takes the rest of a story. Without
    /// one it goes on in added pages, and says so.
    pub(super) fn jump(
        &mut self,
        input: &Prepared,
        k: usize,
        head: &str,
        diagnostics: &mut Vec<Diagnostic>,
        job: &Job<'_>,
    ) -> Result<Option<Seat>> {
        let f = &input.plan.template.frames()[k];
        let Some((target, goal)) = f["overflow"]["continueIn"].as_str().and_then(|rule| input.source.jump(rule)) else {
            return Ok(None);
        };
        let name = f["name"].as_str().unwrap_or_default();
        let seat = self.reserve(input, (&target, goal.as_deref()), head, name, job)?;
        if seat.is_none() {
            // The page is there, and comes too early.
            let before = self.has_page(&target, input.chapter);
            if !before && let Some(chapter) = self.plan.doc.context().and_then(|b| b.later.get(&target)) {
                return Ok(Some(Seat {
                    external: Some(chapters::Destination { chapter: *chapter, target, goal, frame: name.to_owned() }),
                    first: BlockId { chapter: input.chapter, index: input.source.blocks.start },
                    index: input.source.index,
                    name: name.into(),
                    slot: name.into(),
                    leaf: 0,
                    page: input.at + 1,
                }));
            }
            let message = format!("Frame {name} has no later page named {target}");
            let mut warning = Diagnostic::warning("continueTargetMissing", message)
                .at(input.source.fence.range)
                .with("template", input.plan.template.id())
                .with("frame", name)
                .with("fenceIndex", input.source.index)
                .with("target", target.as_str())
                .with("configPath", f["configPath"].as_str().unwrap_or_default());
            if before {
                warning = warning.with("before", true);
            }
            diagnostics.push(warning);
        }
        Ok(seat)
    }

    pub(super) fn dispatch(
        &mut self,
        stories: &mut [Vec<Item>],
        input: &mut Prepared,
        sheets: &mut super::Set,
        job: &Job<'_>,
    ) -> Result<()> {
        let mut offsets = None;
        for Delivery { seat, origin, story } in std::mem::take(&mut self.outgoing) {
            if let Some(to) = seat.external {
                let indents = match offsets {
                    Some(widths) => widths,
                    None => {
                        let widths = crate::layout::measure::lists::Lists::ordered_offsets(
                            self.plan,
                            input.chapter,
                            self.worker,
                            job,
                        )?;
                        offsets = Some(widths);
                        widths
                    }
                };
                let sent = to.send(self.plan, input, (story, &stories[story]), &origin, sheets, indents)?;
                self.routes.notes.sent.extend(sent);
                continue;
            }
            self.routes.deferred |= seat.leaf > 0;
            let page = self.origin_page(&stories[story]);
            self.routes.pending.entry(seat.first).or_default().push(Incoming {
                name: seat.name,
                indices: std::mem::take(&mut input.plan.stories[story].indices),
                origin,
                items: std::mem::take(&mut stories[story]),
                page,
            });
        }
        Ok(())
    }
    /// Gives the paragraphs of a story the letters of the frame that it goes
    /// on in. Says whether any changed.
    fn dress(&self, items: &mut [Item], from: Cursor, format: &super::Format) -> Result<bool> {
        let mut changed = false;
        for item in items.iter_mut().skip(from.item).filter(|i| matches!(i.content, Content::Text { .. })) {
            let b = self.plan.chapters[item.id.chapter].block(item.id.index).ok_or(Error::InvalidPosition)?;
            if !matches!(b.kind, crate::BlockKind::Paragraph) {
                continue;
            }
            let style = self.plan.styles.of_in(b, &format.body);
            let letters =
                |s: &crate::ParagraphStyle| (s.text.family.clone(), s.text.size, s.text.leading, s.text.color);
            if letters(&item.style) == letters(&style) {
                continue;
            }
            let mut style = style;
            let next = Arc::make_mut(&mut style);
            next.span = false;
            next.writing = format.body.writing;
            next.rtl = item.style.rtl;
            if item.style.first_indent == 0. {
                next.first_indent = 0.;
            }
            item.style = style;
            changed = true;
        }
        Ok(changed)
    }
    pub(super) fn receive(
        &mut self,
        first: BlockId,
        input: &mut Prepared,
        stories: &mut Vec<Vec<Item>>,
        job: &Job<'_>,
    ) -> Result<()> {
        let Some(batch) = self.routes.pending.remove(&first) else { return Ok(()) };
        for Incoming { name, origin, mut items, indices, page } in batch {
            self.sheets.extend(page);
            let frame = input.plan.template.frame_index(&name).ok_or(Error::InvalidPosition)?;
            // A story keeps its columns on every page that it goes on to.
            let (count, gap) = origin.columns;
            if origin.leaf == 0 && input.formats[frame].count != count {
                let (page, em) = (&input.page, self.plan.styles.body.text.size);
                let boxes = super::design::boxes(page, &input.plan.template, input.at, em, &Default::default());
                let format = &mut input.formats[frame];
                (format.count, format.gap) = (count, gap);
                format.measure = format.body.writing.measure(format.column(boxes.rects[frame], 0)).max(1.);
            }
            // It goes on with the rule that brought it, from the last frame of
            // the chain that receives it.
            let tail = input.plan.template.chain(&name).last().copied().unwrap_or(frame);
            input.formats[tail].onward = true;
            let format = &input.formats[frame];
            self.facing = Some(format.facing(1.));
            let dressed = self.dress(&mut items, origin.cursor, format)?;
            if dressed || (format.measure - origin.width).abs() > 1e-8 || self.turns(&items, origin.cursor) {
                let receiver = dressed.then_some(format);
                self.remeasure(&mut items, origin.cursor, format.measure, receiver, false, job)?;
            }
            self.facing = None;
            input.received.insert(stories.len(), origin);
            input.plan.stories.push(Story { head: name, indices, fence: None, cap_heading: None });
            stories.push(items);
        }
        Ok(())
    }
}
