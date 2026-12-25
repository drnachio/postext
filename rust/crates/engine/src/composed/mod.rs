//! Named page designs for fixed pages and spreads.
//!
//! A catalog indexes a single immutable configuration. Reuse it for the
//! life of that style sheet. Resolution requires neither fonts nor a
//! compositor. The paths in each design point into the unmodified input.
//! Unknown IDs and cyclic designs resolve to `None`.
mod bindings;
pub(crate) use bindings::attributes;
pub use bindings::{Fence, FrameSource, ModuleSource, ModuleUse, NameError, PageSource, Piece, Scope, Slot};
mod repeat;
mod slots;
pub(crate) use slots::{SlotChecks, jump_priority};
mod stories;
pub use slots::{ModuleError, SlotProblem, SlotWarning};
pub use stories::{PagePlan, Story};
mod boxes;
mod grid;
pub(crate) use grid::{GridAnchor, GridMember, GridOrder};
mod order;
pub use boxes::{Areas, FrameBuffer, FrameRect};
pub(crate) use boxes::{Pin, pins};
pub(crate) use order::Instance;
pub use order::Step;
mod merge;
pub(crate) use merge::look as lay;
mod modules;
pub use modules::Module;
mod normalize;
pub(crate) use normalize::look;
mod references;
pub(crate) use references::member;
mod validate;
pub(crate) use validate::authored_keys;
pub(crate) use validate::string;
pub(crate) use validate::string as warning_value;

#[cfg(doc)]
use crate::Styles;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

fn array(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}
fn nonempty(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty())
}
fn take(v: &mut Value, key: &str) -> Option<Value> {
    v.as_object_mut()?.shift_remove(key)
}
fn choose<'a>(v: &'a Value, accepted: &[&str]) -> Option<&'a str> {
    v.as_str().filter(|s| accepted.contains(s))
}
fn object(v: &mut Value) -> &mut Value {
    if !v.is_object() {
        *v = json!({});
    }
    v
}

/// Variant of a non-spread page. A spread uses the base design.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Resolve only shared properties, including for a spread fence.
    #[default]
    Base,
    /// Apply recto patches after the inheritance chain.
    Recto,
    /// Apply verso patches after the inheritance chain.
    Verso,
}
impl Side {
    fn key(self) -> Option<&'static str> {
        match self {
            Self::Base => None,
            Self::Recto => Some("recto"),
            Self::Verso => Some("verso"),
        }
    }
}

/// An invalid or ambiguous design property and the fallback in effect.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    /// Stable warning identifier.
    pub kind: &'static str,
    /// JSON pointer into the original configuration.
    pub path: String,
    /// Supplied value or a textual path through a cycle.
    pub value: String,
    /// Replacement, empty for an omitted setting.
    pub used: String,
    /// A close spelling when a known key or name is available.
    pub suggestion: Option<String>,
    /// Owning resource for an invalid picture label style.
    pub resource_id: Option<String>,
}
impl Issue {
    pub(crate) fn suggest(mut self, known: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        self.suggestion = crate::config::closest(&self.value, known);
        self
    }

    pub(crate) fn new(kind: &'static str, path: impl Into<String>, value: impl Into<String>, used: &str) -> Self {
        Self { kind, path: path.into(), value: value.into(), used: used.into(), suggestion: None, resource_id: None }
    }
}
pub(crate) use references::anchor;
/// Resolved template. An instance may be shared by multiple pages.
#[derive(Debug)]
pub struct Template {
    data: Value,
    frame_order: OnceLock<Vec<usize>>,
    pushes: OnceLock<Box<[usize]>>,
    ranks: OnceLock<Vec<usize>>,
    order: OnceLock<Vec<Step>>,
    instances: OnceLock<Vec<Instance>>,
    grids: OnceLock<Box<[OnceLock<Box<GridOrder>>]>>,
    picture_groups: OnceLock<Box<[Option<usize>]>>,
    frames: BTreeMap<String, usize>,
    groups: BTreeMap<String, usize>,
    issues: Vec<Issue>,
}

impl Template {
    fn new(data: Value, issues: Vec<Issue>) -> Self {
        let index = |what: &str| {
            array(&data[what])
                .iter()
                .enumerate()
                .filter_map(|(i, f)| Some((nonempty(&f["name"])?.to_owned(), i)))
                .collect()
        };
        Self {
            frames: index("frames"),
            groups: index("groups"),
            data,
            issues,
            frame_order: OnceLock::new(),
            pushes: OnceLock::new(),
            ranks: OnceLock::new(),
            order: OnceLock::new(),
            instances: OnceLock::new(),
            grids: OnceLock::new(),
            picture_groups: OnceLock::new(),
        }
    }
    /// A page of the engine's own that only has frames, without a design in
    /// the configuration.
    pub(crate) fn bare(id: &str, frames: Vec<Value>) -> Self {
        let frame = |value| {
            let named = merge::Named { value, path: String::new(), fields: Value::Null };
            normalize::frame(named, &Value::Null)
        };
        let frames: Vec<_> = frames.into_iter().map(frame).collect();
        Self::new(serde_json::json!({"id": id, "frames": frames}), vec![])
    }
    /// The same design with another value for one of its frames.
    pub(crate) fn with_frame(&self, index: usize, change: impl FnOnce(&mut Value)) -> Self {
        let mut data = self.data.clone();
        change(&mut data["frames"][index]);
        Self::new(data, self.issues.clone())
    }
    /// Stable design ID in the source book.
    pub fn id(&self) -> &str {
        self.data["id"].as_str().unwrap_or_default()
    }
    /// Root of the winning template in the original configuration.
    pub fn path(&self) -> &str {
        self.data["configPath"].as_str().unwrap_or_default()
    }
    /// Inspect all effective settings, including inherited field origins.
    /// The returned object is borrowed. No JSON text is generated.
    pub fn settings(&self) -> &Value {
        &self.data
    }
    /// Resolution findings for this side, in traversal order.
    pub fn issues(&self) -> &[Issue] {
        &self.issues
    }
    /// Whether a spread should use this design as one continuous surface.
    pub fn spread(&self) -> bool {
        self.data["spread"] == true
    }
    /// Whether this is a reusable module within a page.
    pub fn module(&self) -> bool {
        self.data["role"] == "module"
    }
    pub(crate) fn pushes(&self) -> &[usize] {
        self.pushes.get_or_init(|| {
            self.frames().iter().enumerate().filter_map(|(i, f)| (f["exclude"] == "push").then_some(i)).collect()
        })
    }
    /// Frame definitions in template order. The position is an index
    /// into this design, independent of z-order and reading order.
    pub fn frames(&self) -> &[Value] {
        array(&self.data["frames"])
    }
    /// Group definitions in template order.
    pub fn groups(&self) -> &[Value] {
        array(&self.data["groups"])
    }
    /// Effective definition of a named frame.
    pub fn frame(&self, name: &str) -> Option<&Value> {
        self.frames().get(*self.frames.get(name)?)
    }
    /// Effective definition of a named group.
    pub fn group(&self, name: &str) -> Option<&Value> {
        self.groups().get(*self.groups.get(name)?)
    }
    /// Where a frame property was last set. A key such as `fit/minScale`
    /// can originate in a different template from the frame itself.
    pub fn origin(&self, frame: &str, field: &str) -> Option<&str> {
        self.frame(frame)?["fieldPaths"][field].as_str()
    }
}

#[derive(Default, Debug)]
struct Entry {
    parent: Option<usize>,
    cyclic: bool,
    variants: [OnceLock<Arc<Template>>; 3],
}

/// Lazy, thread-safe template lookup for one immutable style sheet.
/// Use [`Styles::templates`] to share it with composition.
#[derive(Debug)]
pub struct Catalog {
    settings: Arc<Value>,
    ids: BTreeMap<String, usize>,
    entries: Vec<Entry>,
    issues: Vec<Issue>,
    styles: Option<BTreeSet<String>>,
}

impl Catalog {
    /// Index a configuration without resolving frame fields. The first
    /// declaration of each ID wins. Parent cycles and their dependents
    /// are marked in a single iterative walk.
    pub fn new(settings: Arc<Value>) -> Self {
        let items = array(&settings["pageTemplates"]);
        let mut ids = BTreeMap::new();
        let mut entries = Vec::with_capacity(items.len());
        let mut issues = vec![];
        for (i, t) in items.iter().enumerate() {
            entries.push(Entry::default());
            if let Some(id) = nonempty(&t["id"]) {
                if let std::collections::btree_map::Entry::Vacant(slot) = ids.entry(id.to_owned()) {
                    slot.insert(i);
                } else {
                    issues.push(Issue::new("templateDuplicate", format!("/pageTemplates/{i}"), id, ""))
                }
            }
        }
        for (i, t) in items.iter().enumerate() {
            if let Some(parent) = nonempty(&t["extends"]) {
                entries[i].parent = ids.get(parent).copied();
                if entries[i].parent.is_none() {
                    issues.push(Issue::new(
                        "templateExtendsUnknown",
                        format!("/pageTemplates/{i}/extends"),
                        parent,
                        "",
                    ));
                }
            }
        }
        let mut state = vec![0u8; items.len()];
        let mut path = vec![];
        for start in 0..items.len() {
            let mut cursor = Some(start);
            let mut cycle = false;
            while let Some(i) = cursor {
                if state[i] != 0 {
                    cycle = state[i] == 1 || entries[i].cyclic;
                    break;
                }
                state[i] = 1;
                path.push(i);
                cursor = entries[i].parent;
            }
            for i in path.drain(..) {
                entries[i].cyclic = cycle;
                state[i] = 2;
            }
        }
        for (i, _) in entries.iter().enumerate().filter(|(_, e)| e.cyclic) {
            // Bound only the diagnostic. A long bad chain must not expand
            // to a quadratic volume of error descriptions.
            let mut names = vec![];
            let mut seen = BTreeSet::new();
            let mut at = Some(i);
            while let Some(n) = at {
                if names.len() == 64 {
                    names.push("…");
                    break;
                }
                names.push(items[n]["id"].as_str().unwrap_or_default());
                if !seen.insert(n) {
                    break;
                }
                at = entries[n].parent;
            }
            issues.push(Issue::new(
                "templateExtendsCycle",
                format!("/pageTemplates/{i}/extends"),
                names.join(" → "),
                "",
            ));
        }
        let styles = settings["calloutStyles"]
            .as_array()
            .map(|list| list.iter().filter_map(|s| s["id"].as_str().map(str::to_owned)).collect());
        Self { settings, ids, entries, issues, styles }
    }
    /// Problems with template identities or parent chains. Inspect
    /// [Template::issues] as well for side-specific reference findings.
    pub fn issues(&self) -> &[Issue] {
        &self.issues
    }
    pub(crate) fn has_variants(&self, id: &str) -> bool {
        self.inherits(id, |t| t["variants"].is_object())
    }
    /// Whether a design changes on this side of a sheet.
    pub(crate) fn varies(&self, id: &str, side: &str) -> bool {
        self.inherits(id, |t| t["variants"][side].is_object())
    }
    /// Whether a design or one that it extends meets a condition.
    fn inherits(&self, id: &str, meets: impl Fn(&Value) -> bool) -> bool {
        let Some(mut index) = self.ids.get(id).copied().filter(|&i| !self.entries[i].cyclic) else { return false };
        loop {
            if meets(&self.settings["pageTemplates"][index]) {
                return true;
            }
            let Some(next) = self.entries[index].parent else { return false };
            index = next;
        }
    }
    /// Declared templates, in source order. Skips shadowed definitions.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        array(&self.settings["pageTemplates"]).iter().enumerate().filter_map(|(i, t)| {
            let id = nonempty(&t["id"])?;
            (self.ids.get(id) == Some(&i)).then_some(id)
        })
    }
    fn usable(&self, id: &str) -> bool {
        self.ids.get(id).is_some_and(|&i| !self.entries[i].cyclic)
    }
    /// Borrow a resolved template. Only the requested side is evaluated.
    pub fn resolve(&self, id: &str, side: Side) -> Option<&Template> {
        self.shared(id, side).map(Arc::as_ref)
    }
    /// Retain the resolved template independently of the catalog.
    pub fn shared(&self, id: &str, side: Side) -> Option<&Arc<Template>> {
        let i = *self.ids.get(id)?;
        let entry = &self.entries[i];
        if entry.cyclic {
            return None;
        }
        Some(entry.variants[side as usize].get_or_init(|| Arc::new(merge::resolve(self, i, side))))
    }
    /// Label styles for the edition, with invalid optional properties
    /// removed and minimum scales limited to the supported range.
    pub fn label_styles(&self) -> Vec<Value> {
        normalize::labels(&self.settings["labelStyles"])
    }
}
