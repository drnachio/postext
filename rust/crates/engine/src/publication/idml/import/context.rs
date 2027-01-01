//! Conversion-local state. All source references point into a read-only
//! document or its borrowed import plan. No globally shared mutable caches.
use super::super::{
    design::{DestinationKind, Hyperlink},
    spreads::Page,
    story::Change,
};
use super::{
    editions::{Editions, Ids, slug},
    looks::Looks,
    palette::Palette,
    style::Pass,
    *,
};
use indexmap::IndexMap;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

pub(super) struct Context<'p> {
    pub plan: &'p Plan<'p>,
    pub doc: &'p Document,
    pub opt: &'p Options,
    pub cancel: &'p CancellationToken,
    pub assets: Assets<'p>,
    pub rep: Reporter,
    pub editions: Editions,
    pub palette: Palette<'p>,
    pub looks: Looks<'p>,
    pub config: Map<String, Value>,
    pub styles: Vec<StyleMapping>,
    pub counts: Counts,
    pub resource_ids: Ids,
    pub anchor_ids: Ids,
    pub style_ids: Ids,
    pub table_styles: IndexMap<super::tables::Key, Value>,
    pub grid_budget: usize,
    pub callouts: IndexMap<super::objects::Key, Value>,
    pub body_pages: Vec<&'p Page>,
    pub main_master: Option<&'p super::super::spreads::Spread>,
    pub placed: HashSet<*const super::super::spreads::Item>,
    pub die_items: HashSet<*const super::super::spreads::Item>,
    pub resources: Vec<Value>,
    pub files: IndexMap<String, Arc<[u8]>>,
    pub missing: IndexMap<String, MissingLink>,
    pub mark_styles: IndexMap<String, Value>,
    pub char_styles: IndexMap<String, Value>,
    pub span_ids: HashMap<super::inline::FaceKey, String>,
    pub by_link: HashMap<&'p str, &'p Hyperlink>,
    pub anchor: HashMap<&'p str, String>,
    pub page_anchor: IndexMap<&'p str, String>,
    pub faces: IndexMap<(String, String), usize>,
    pub languages: IndexMap<String, usize>,
    pub note_seq: usize,
    pub labels: HashMap<&'static str, String>,
    pub caption_look: Option<usize>,
    pub note_paragraph: Option<&'p Paragraph>,
    pub seen_topics: HashSet<&'p str>,
    pub seen_references: HashSet<&'p str>,
    pub nested: HashMap<&'p str, Option<&'p super::super::resources::NestedStyle>>,
    pub destinations: IndexMap<&'p str, &'p Paragraph>,
}
impl<'p> Context<'p> {
    pub fn new(plan: &'p Plan<'p>, assets: Assets<'p>, cancel: &'p CancellationToken) -> Result<Self> {
        checkpoint(cancel)?;
        let doc = plan.doc;
        let setup = plan.setup();
        let mut rep = setup.reporter;
        let mut by_link = HashMap::new();
        let mut named = HashSet::new();
        for link in &doc.design.hyperlinks {
            if !link.source.is_empty() {
                by_link.entry(link.source.as_str()).or_insert(link);
            }
            if let Some(id) = link.destination.as_deref().filter(|s| !s.is_empty()) {
                named.insert(id);
            }
        }
        let mut anchor_ids = Ids::default();
        let mut anchor = HashMap::new();
        let mut unused = 0;
        for d in doc
            .design
            .destinations
            .values()
            .filter(|d| matches!(d.kind, DestinationKind::Text | DestinationKind::Paragraph))
        {
            if named.contains(d.id.as_str()) {
                anchor.insert(d.id.as_str(), anchor_ids.take(&slug(&d.name, "anchor", false)));
            } else {
                unused += 1
            }
        }
        if unused > 0 {
            rep.count(
                "unusedAnchors",
                Severity::Info,
                "Text anchors no link points at are left out (they print nothing)",
                None,
                unused,
            );
        }
        let mut looks = Looks::read(plan, cancel)?;
        let mut palette = Palette::new(&doc.resources);
        let mut config = setup.config;
        let mut style_ids = Ids::default();
        let styles = Pass { palette: &mut palette, rep: &mut rep, ids: &mut style_ids }.write(
            &mut looks,
            &mut config,
            cancel,
        )?;
        let mut ctx = Self {
            plan,
            doc,
            opt: &plan.options,
            cancel,
            assets,
            rep,
            editions: setup.editions,
            palette,
            looks,
            config,
            styles,
            counts: Counts { pages: doc.layout.pages().count(), ..Default::default() },
            anchor_ids,
            anchor,
            by_link,
            style_ids,
            resource_ids: Ids::default(),
            table_styles: IndexMap::new(),
            grid_budget: super::super::Limits::default().max_nodes,
            callouts: IndexMap::new(),
            body_pages: setup.body_pages,
            main_master: setup.main_master,
            placed: HashSet::new(),
            die_items: HashSet::new(),
            resources: Vec::new(),
            files: IndexMap::new(),
            missing: IndexMap::new(),
            mark_styles: IndexMap::new(),
            char_styles: IndexMap::new(),
            span_ids: HashMap::new(),
            page_anchor: IndexMap::new(),
            faces: IndexMap::new(),
            languages: IndexMap::new(),
            note_seq: 0,
            labels: HashMap::new(),
            caption_look: None,
            note_paragraph: None,
            seen_topics: HashSet::new(),
            seen_references: HashSet::new(),
            nested: HashMap::new(),
            destinations: IndexMap::new(),
        };
        ctx.index_destinations()?;
        Ok(ctx)
    }
    pub fn page(&self, id: &str) -> Option<&'p Page> {
        self.doc.layout.pages().find(|p| p.id == id)
    }
    pub fn page_id(&mut self, p: &'p Page) -> &str {
        self.page_anchor.entry(&p.id).or_insert_with(|| {
            let key = slug(&p.name, &(p.index + 1).to_string(), false);
            self.anchor_ids.take(&format!("page-{key}"))
        })
    }
    fn drop_change(&self, run: &Run) -> bool {
        if self.opt.reject_changes {
            matches!(run.change, Some(Change::Inserted | Change::Moved))
        } else {
            run.change == Some(Change::Deleted)
        }
    }
    fn off(&self, run: &Run) -> bool {
        // A shared range remains visible while any of its audiences is on.
        // Preserve the existing treatment of unresolved references as visible.
        run.hidden == Some(true)
            || (!run.conditions.is_empty()
                && run.conditions.iter().all(|k| self.doc.design.conditions.get(k).is_some_and(|c| !c.visible)))
    }
    pub fn printed(&self, run: &Run) -> bool {
        !self.drop_change(run)
            && (!self.off(run)
                || self.opt.conditions == Conditions::All
                || (self.opt.conditions == Conditions::When && !run.conditions.is_empty()))
    }
    pub fn shown(&mut self, run: &Run, example: &str) -> bool {
        use Severity::Info;
        if run.change.is_some() {
            self.rep.add(
                "trackedChanges",
                Info,
                if self.opt.reject_changes {
                    "Tracked changes are rejected: inserted text is left out, deleted text kept"
                } else {
                    "Tracked changes are accepted: inserted text is kept, deleted text left out"
                },
                Some(example),
            );
            if self.drop_change(run) {
                return false;
            }
        }
        if self.opt.conditions == Conditions::When && !run.conditions.is_empty() {
            self.rep.add("conditionalText",Info,"Conditional text is set as :when and :::when, its conditions as axes of the book's versions and its condition sets as variants",Some(example));
        } else if !run.conditions.is_empty() || run.hidden == Some(true) {
            if self.off(run) && self.opt.conditions != Conditions::All {
                self.rep.add(
                    "hiddenConditionalText",
                    Info,
                    "Text under a condition that is switched off is left out",
                    Some(example),
                );
                return false;
            }
            self.rep.add(
                "conditionalText",
                Info,
                "Conditional text is set as ordinary text: Postext has no conditions",
                Some(example),
            );
        }
        true
    }
    pub fn ink_style(&mut self, color: Value) -> String {
        let hex = color["hex"].as_str().unwrap_or("");
        let key = color["paletteId"].as_str();
        let id = format!("ink-{}", key.unwrap_or_else(|| hex.trim_start_matches('#')));
        let name = format!("Text colour {}", key.unwrap_or(hex));
        self.mark_styles.entry(id.clone()).or_insert_with(|| {
            json!({
                "id":id,"name":name,"color":color,"background":{"hex":"#ffffff00","model":"hex"},
                "paddingX":{"value":0,"unit":"em"},"paddingY":{"value":0,"unit":"em"}
            })
        });
        id
    }
}
