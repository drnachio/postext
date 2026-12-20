//! Assign original block indices directly to stories. No synthetic
//! callouts, copies of the input chapter or transient host trees.
use super::{
    Catalog, PageSource, Side, Template, array, nonempty, order::successor, repeat::Repeats, slots::module_takes,
};
use crate::{BlockKind, Limits, ParsedChapter, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Content threaded through one or more linked frames. The frame chain
/// determines content order. Blocks within each frame stay in source order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Story {
    /// Initial frame. An instance includes its one-based item suffix.
    pub head: String,
    /// Original block indices, without synthetic layout containers.
    pub indices: Vec<usize>,
    /// First source frame delivering style, title or tab overrides.
    pub fence: Option<usize>,
    /// Heading taken by another frame that governs the flow drop cap.
    pub cap_heading: Option<usize>,
}

/// Admission of content to a physical design, before measuring any text.
#[derive(Debug, Clone)]
pub struct PagePlan {
    /// Effective page, with module names and each admitted grid cell.
    pub template: Arc<Template>,
    /// Logical order, by first block in Markdown (or empty styled fence).
    pub stories: Vec<Story>,
    /// Blocks for which the template provides no frame or flow.
    pub loose: Vec<usize>,
}

impl Template {
    /// Traverse a linked story, preferring `next` over a local overflow
    /// link. Indices address [Self::frames]. A frame occurs at most once.
    pub fn chain(&self, head: &str) -> Vec<usize> {
        let mut result = vec![];
        let mut seen = BTreeSet::new();
        let mut at = self.frames.get(head);
        while let Some(&i) = at
            && seen.insert(i)
        {
            result.push(i);
            at = successor(&self.frames()[i]).and_then(|n| self.frames.get(n));
        }
        result
    }
    // A named destination can point inside a chain. A later story must
    // not start at its predecessor and overwrite the same continuation.
    pub(crate) fn containing_chain(&self, name: &str) -> Vec<usize> {
        self.chain(self.heads().get(name).copied().unwrap_or(name))
    }
    // Compute the first predecessor once per frame. Cache each prefix
    // encountered on the way back to avoid quadratic walks in long chains.
    pub(super) fn heads(&self) -> BTreeMap<&str, &str> {
        let mut prev = BTreeMap::new();
        for f in self.frames() {
            if let Some((name, next)) = nonempty(&f["name"]).zip(successor(f)) {
                prev.entry(next).or_insert(name);
            }
        }
        let mut out = BTreeMap::new();
        let mut path = vec![];
        for name in self.frames.keys().map(String::as_str) {
            let mut at = name;
            while !out.contains_key(at) {
                path.push(at);
                let Some(&parent) = prev.get(at) else { break };
                if path.len() > prev.len() {
                    break;
                }
                at = parent;
            }
            let head = out.get(at).copied().unwrap_or(at);
            for item in path.drain(..) {
                out.insert(item, head);
            }
        }
        out
    }
}

#[derive(Default)]
struct Content {
    by_name: BTreeMap<String, Vec<usize>>,
    fences: BTreeMap<String, usize>,
    loose: Vec<usize>,
}
impl Content {
    fn add(&mut self, frame: Option<&str>, indices: impl IntoIterator<Item = usize>) {
        if let Some(name) = frame {
            if let Some(list) = self.by_name.get_mut(name) {
                list.extend(indices)
            } else {
                self.by_name.insert(name.to_owned(), indices.into_iter().collect());
            }
        } else {
            self.loose.extend(indices)
        }
    }
}

fn cap(chapter: &ParsedChapter, indices: &[usize], taken: &BTreeMap<usize, &str>, head: &str) -> Option<usize> {
    let real = |&k: &usize| {
        chapter
            .block(k)
            .is_some_and(|b| !matches!(b.kind, BlockKind::Begin(_) | BlockKind::End(_) | BlockKind::Directive(_)))
    };
    let first = indices.iter().copied().find(real)?;
    if chapter.block(first)?.kind != BlockKind::Paragraph {
        return None;
    }
    let prior = (0..first).rev().find(real)?;
    if matches!(chapter.block(prior)?.kind, BlockKind::Heading(_)) && *taken.get(&prior)? != head {
        Some(prior)
    } else {
        None
    }
}

impl Catalog {
    /// Assign content to named stories. Call this on the chapter and
    /// corresponding page from [ParsedChapter::composed_pages]. Unknown
    /// designs and modules used as pages return `None` and keep flowing.
    pub fn plan(&self, chapter: &ParsedChapter, page: &PageSource) -> Result<Option<PagePlan>> {
        self.plan_with_limit(chapter, page, Limits::default().file_bytes)
    }
    /// Like [Self::plan], with a separate allocation budget for each of
    /// the two expansion stages (module settings and repeated grid cells).
    pub fn plan_with_limit(
        &self,
        chapter: &ParsedChapter,
        page: &PageSource,
        limit: usize,
    ) -> Result<Option<PagePlan>> {
        let id = page.fence.template();
        let Some(base) =
            self.expand_with_limit(id, Side::Base, &page.uses().collect::<Vec<_>>(), limit)?.filter(|t| !t.module())
        else {
            return Ok(None);
        };
        let repeats = Repeats::read(page, &base)?;
        let template = repeats.expand(&base, limit)?;
        let mut data = Content::default();
        let mut taken = BTreeMap::new();
        let mut flow = None;
        for f in base.frames() {
            let Some(name) = nonempty(&f["name"]).filter(|n| !repeats.names.contains(n)) else { continue };
            if f["flow"] == true {
                flow.get_or_insert(name);
            }
            if let Some(key) = nonempty(&f["takes"]) {
                for &k in page.taken(key) {
                    taken.entry(k).or_insert(name);
                }
            }
        }
        for f in &page.frames {
            if let Some(name) = f.slot.as_deref().filter(|n| !repeats.names.contains(n)) {
                data.fences.entry(name.to_owned()).or_insert(f.block);
            }
        }
        for (slot, blocks) in &page.slots {
            if repeats.names.contains(slot.as_str()) {
                continue;
            }
            let known = base.frame(slot).is_some()
                || [Side::Recto, Side::Verso]
                    .iter()
                    .any(|&side| self.resolve(id, side).and_then(|t| t.frame(slot)).is_some());
            data.add(if known { Some(slot) } else { flow }, blocks.indices.iter().copied());
        }
        for cell in repeats.items {
            for (name, part) in cell.parts {
                let key = format!("{name}[{}]", cell.item);
                if let Some(k) = part.fence {
                    data.fences.insert(key.clone(), k);
                }
                data.by_name.insert(key, part.indices);
            }
        }
        for extra in repeats.overflow {
            data.add(flow, extra.piece.indices.clone());
        }
        for &k in &page.scope.unassigned {
            data.add(taken.get(&k).copied().or(flow), [k]);
        }
        let modules = array(&base.data["modules"]);
        for m in &page.modules {
            let laid = modules.iter().find(|r| r["name"] == m.instance.name);
            let local = laid.map(|r| module_takes(r, &m.scope)).unwrap_or_default();
            let own = laid.and_then(|m| nonempty(&m["flow"])).or(flow);
            for &k in &m.scope.unassigned {
                data.add(local.get(&k).copied().or(own), [k]);
            }
        }
        data.loose.sort_unstable();
        let heads = template.heads();
        let flow_head = flow.and_then(|s| heads.get(s)).copied();
        let names = data
            .by_name
            .keys()
            .map(|name| heads.get(name.as_str()).copied().unwrap_or(name).to_owned())
            .collect::<BTreeSet<_>>();
        let mut stories = vec![];
        for head in names {
            let mut indices = vec![];
            let mut append = |name: &str| {
                if let Some(mut found) = data.by_name.remove(name) {
                    found.sort_unstable();
                    indices.append(&mut found);
                }
            };
            let chain = template.chain(&head);
            if chain.is_empty() {
                append(&head)
            }
            for i in chain {
                append(template.frames()[i]["name"].as_str().unwrap_or_default());
            }
            let fence = data.fences.get(&head).copied();
            if indices.is_empty()
                && (fence.is_none() || template.frame(&head).and_then(|f| nonempty(&f["style"])).is_none())
            {
                continue;
            }
            let cap_heading = if flow_head == Some(&head) { cap(chapter, &indices, &taken, &head) } else { None };
            stories.push(Story { head, indices, fence, cap_heading });
        }
        stories.sort_by_cached_key(|s| s.indices.iter().min().copied().or(s.fence).unwrap_or(usize::MAX));
        Ok(Some(PagePlan { template, stories, loose: data.loose }))
    }
}

impl Template {
    /// Index of the named frame in [Self::frames].
    pub fn frame_index(&self, name: &str) -> Option<usize> {
        self.frames.get(name).copied()
    }
}
impl Catalog {
    /// Apply a physical side and expand both modules and repeated
    /// frames. Story ownership is established independently by [Self::plan].
    pub fn for_page(&self, page: &PageSource, side: Side) -> Result<Option<Arc<Template>>> {
        let Some(t) =
            self.expand(page.fence.template(), side, &page.uses().collect::<Vec<_>>())?.filter(|t| !t.module())
        else {
            return Ok(None);
        };
        let repeats = Repeats::read(page, &t)?;
        Ok(Some(repeats.expand(&t, Limits::default().file_bytes)?))
    }
}
