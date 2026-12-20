//! Validate source ownership independently of a page's physical side.
//! Empty slots are reported in declaration order. Jump targets are
//! reserved before testing emptiness on any receiving page.
use super::{Catalog, Issue, NameError, PageSource, Side, array, nonempty, references::target, repeat::Repeats};
use crate::{Result, SourceRange};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Reason a module's content was returned to the page flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleError {
    /// Missing template or unresolvable inheritance.
    Unknown,
    /// The named design is a page.
    NotModule,
    /// The page has nowhere to place modules.
    NoGroup,
}

/// Details of a page content warning. Names refer to the authored
/// design or, for modules, the scoped instance.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SlotProblem {
    /// The page named no known template.
    TemplateUnknown,
    /// A module design cannot serve as a page.
    ModuleAsPage,
    /// The fence and the effective design disagree about spreads.
    SpreadMismatch {
        /// Value authored in Markdown.
        fence: bool,
        /// Value inherited by the design.
        template_spread: bool,
    },
    /// A required frame received no content.
    SlotEmpty {
        /// Frame name.
        frame: String,
    },
    /// The design has no frame with this name.
    SlotUnknown {
        /// Authored slot.
        slot: String,
        /// Receiving flow frame, if present.
        frame: Option<String>,
    },
    /// The page's module instance could not be placed.
    ModuleUnknown {
        /// Requested template.
        module: String,
        /// Effective instance name.
        name: String,
        /// Reason for falling back to page flow.
        reason: ModuleError,
    },
    /// An implicit name replaced an invalid or duplicate one.
    ModuleNameRejected {
        /// Requested template.
        module: String,
        /// Rejected name.
        name: String,
        /// Effective instance name.
        used: String,
        /// Reason for substitution.
        reason: NameError,
    },
    /// A nested module's content belongs to the enclosing one.
    ModuleNested {
        /// Requested template.
        module: String,
    },
    /// The number of items exceeded a grid's limit.
    RepeatOverflow {
        /// Grid name.
        group: String,
        /// First frame in the set.
        frame: String,
        /// One-based item number.
        item: usize,
        /// Maximum admitted item number.
        max: usize,
        /// Receiving flow frame, if present.
        flow_frame: Option<String>,
    },
    /// The frame names an unavailable appearance.
    LookUnknown {
        /// Scoped slot name, or empty for a frame without a slot.
        frame: String,
        /// Requested look.
        look: String,
        /// Nearest declared look, when close enough.
        suggestion: Option<String>,
    },
}

/// A source diagnostic produced without composing any text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotWarning {
    /// Page template named on the opening line.
    pub template: String,
    /// Zero-based ordinal of the page in its chapter.
    pub index: usize,
    /// Authored value or opening line.
    pub range: SourceRange,
    /// Typed warning fields.
    pub problem: SlotProblem,
}
impl SlotWarning {
    /// Stable content warning code at the host boundary.
    pub fn kind(&self) -> &'static str {
        match self.problem {
            SlotProblem::TemplateUnknown => "templateUnknown",
            SlotProblem::ModuleAsPage => "moduleAsPage",
            SlotProblem::SpreadMismatch { .. } => "spreadMismatch",
            SlotProblem::SlotEmpty { .. } => "slotEmpty",
            SlotProblem::SlotUnknown { .. } => "slotUnknown",
            SlotProblem::ModuleUnknown { .. } => "moduleUnknown",
            SlotProblem::ModuleNameRejected { .. } => "moduleNameRejected",
            SlotProblem::ModuleNested { .. } => "moduleNested",
            SlotProblem::RepeatOverflow { .. } => "repeatOverflow",
            SlotProblem::LookUnknown { .. } => "lookUnknown",
        }
    }
}

impl PageSource {
    fn warning(&self, range: SourceRange, problem: SlotProblem) -> SlotWarning {
        SlotWarning { index: self.index, template: self.fence.template().to_owned(), range, problem }
    }

    /// Read a continuation naming a later page. Attribute placeholders
    /// are expanded once, without evaluating the substituted text.
    pub fn jump(&self, rule: &str) -> Option<(String, Option<String>)> {
        if !rule.starts_with("page:") && !rule.starts_with("{attr.") {
            return None;
        }
        let mut rest = rule;
        let mut text = String::new();
        while let Some((head, tail)) = rest.split_once("{attr.") {
            text.push_str(head);
            if let Some((key, next)) = tail.split_once('}')
                && !key.is_empty()
                && key.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            {
                if let Some(value) = self.fence.attrs.get(key) {
                    text.push_str(value)
                }
                rest = next;
            } else {
                text.push_str("{attr.");
                rest = tail;
            }
        }
        text.push_str(rest);
        let mut key = text.strip_prefix("page:")?.splitn(2, '#').map(str::trim);
        let page = key.next().filter(|s| !s.is_empty())?;
        Some((page.to_owned(), key.next().filter(|s| !s.is_empty()).map(str::to_owned)))
    }
}

fn destinations<'a>(frames: impl Iterator<Item = &'a Value>) -> BTreeSet<&'a str> {
    frames.flat_map(|f| [nonempty(&f["next"]), target(&f["overflow"]["continueIn"])]).flatten().collect()
}
fn page_takes<'a>(page: &'a PageSource, f: &Value) -> &'a [usize] {
    nonempty(&f["takes"]).map_or(&[], |key| page.taken(key))
}
fn flow_remains(page: &PageSource, frames: &[Value]) -> bool {
    let taken = frames.iter().flat_map(|f| page_takes(page, f)).copied().collect::<BTreeSet<_>>();
    page.scope.unassigned.iter().any(|k| !taken.contains(k))
}

pub(super) fn module_takes<'a>(module: &'a Value, scope: &super::Scope) -> BTreeMap<usize, &'a str> {
    let mut taken = BTreeMap::new();
    for (key, value) in module["takes"].as_object().into_iter().flatten() {
        if let Some((k, name)) = scope.heading(key).zip(nonempty(value)) {
            taken.entry(k).or_insert(name);
        }
    }
    taken
}

impl Catalog {
    /// Check only references to named frame looks. This check also
    /// visits nested and unslotted frame fences.
    pub fn check_looks(&self, pages: &[PageSource]) -> Vec<SlotWarning> {
        let mut out = vec![];
        let known = array(&self.settings["frameLooks"]).iter().filter_map(|v| nonempty(&v["id"])).collect::<Vec<_>>();
        for page in pages {
            for frame in &page.frames {
                let Some(look) = frame.fence.attrs.get("look").map(|s| s.trim()).filter(|s| !s.is_empty()) else {
                    continue;
                };
                if known.contains(&look) {
                    continue;
                }
                let suggestion = Issue::new("lookUnknown", "", look, "").suggest(&known).suggestion;
                out.push(page.warning(
                    frame.fence.at("look"),
                    SlotProblem::LookUnknown {
                        frame: frame.slot.clone().unwrap_or_default(),
                        look: look.to_owned(),
                        suggestion,
                    },
                ));
            }
        }
        out
    }

    // Reserve at most one incoming chain per empty receiving frame.
    fn receivers<'a>(&'a self, pages: &[PageSource]) -> BTreeMap<usize, BTreeSet<&'a str>> {
        let mut out = BTreeMap::<usize, BTreeSet<_>>::new();
        let mut ids = BTreeMap::<&str, Vec<usize>>::new();
        for (i, p) in pages.iter().enumerate() {
            if let Some(id) = p.fence.attrs.get("id") {
                ids.entry(id).or_default().push(i)
            }
        }
        if ids.is_empty() {
            return out;
        }
        for (at, page) in pages.iter().enumerate() {
            let Some(template) = self.resolve(page.fence.template(), Side::Base) else { continue };
            let mut prev = BTreeMap::new();
            for f in template.frames() {
                if let Some(next) = nonempty(&f["next"]) {
                    prev.entry(next).or_insert(f["name"].as_str().unwrap_or_default());
                }
            }
            for f in template.frames() {
                let Some((id, goal)) = nonempty(&f["overflow"]["continueIn"]).and_then(|r| page.jump(r)) else {
                    continue;
                };
                let Some(sites) = ids.get(id.as_str()) else { continue };
                let Some(&j) = sites.get(sites.partition_point(|&k| k <= at)) else { continue };
                let to = &pages[j];
                let Some(design) = self.resolve(to.fence.template(), Side::Base) else { continue };
                let name = f["name"].as_str().unwrap_or_default();
                let mut head = name;
                let mut seen = BTreeSet::from([head]);
                while let Some(&prior) = prev.get(head)
                    && seen.insert(prior)
                {
                    head = prior
                }
                let reserved = out.entry(j).or_default();
                let flow = to.slots.keys().any(|key| design.frame(key).is_none()) || flow_remains(to, design.frames());
                let available = design.frames().iter().filter_map(|f| {
                    let n = nonempty(&f["name"])?;
                    if reserved.contains(n)
                        || to.slots.contains_key(n)
                        || !page_takes(to, f).is_empty()
                        || (flow && f["flow"] == true)
                    {
                        return None;
                    }
                    Some(n)
                });
                let choice = available.min_by_key(|&n| {
                    if goal.as_deref() == Some(n) {
                        0
                    } else if n == head {
                        1
                    } else if n == name {
                        2
                    } else {
                        3
                    }
                });
                if let Some(n) = choice {
                    reserved.insert(n);
                }
            }
        }
        out
    }

    /// Validate slot names, required content, repeated grids, modules,
    /// spreads and cross-page jumps. Pass pages in one chapter's reading
    /// order so later receiving frames are recognized.
    pub fn check_slots(&self, pages: &[PageSource]) -> Result<Vec<SlotWarning>> {
        let mut out = vec![];
        let receivers = self.receivers(pages);
        for (i, page) in pages.iter().enumerate() {
            let id = page.fence.template();
            let at = page.fence.at("template");
            let Some(&index) = self.ids.get(id) else {
                out.push(page.warning(at, SlotProblem::TemplateUnknown));
                continue;
            };
            let declared;
            let resolved = self.resolve(id, Side::Base);
            let template = if let Some(t) = resolved {
                t
            } else {
                declared = super::merge::resolve(self, index, Side::Base);
                &declared
            };
            if resolved.is_some() && template.module() {
                out.push(page.warning(at, SlotProblem::ModuleAsPage));
                continue;
            }
            if template.spread() != page.spread {
                let location = page.fence.sources.get("spread").copied().unwrap_or(at);
                out.push(page.warning(
                    location,
                    SlotProblem::SpreadMismatch { fence: page.spread, template_spread: template.spread() },
                ));
            }
            let expanded = self.expand(id, Side::Base, &page.uses().collect::<Vec<_>>())?;
            let design = expanded.as_deref().unwrap_or(template);
            let repeats = if resolved.is_some() { Repeats::read(page, design)? } else { Repeats::default() };
            let filled = repeats.filled();
            let modules = array(&design.settings()["modules"]);
            let has_group = design.groups().iter().any(|g| g["modules"] == true);
            let mut stray = false;
            let mut unlaid = BTreeSet::new();
            for m in &page.modules {
                let instance = &m.instance;
                let fence = &instance.fence;
                let module = fence.template();
                if let Some(reason) = instance.rejected {
                    out.push(page.warning(
                        fence.at("name"),
                        SlotProblem::ModuleNameRejected {
                            module: module.to_owned(),
                            name: fence.attrs["name"].trim().to_owned(),
                            used: instance.name.clone(),
                            reason,
                        },
                    ));
                }
                if modules.iter().any(|v| v["name"] == instance.name) {
                    continue;
                }
                unlaid.insert(instance.name.as_str());
                stray |= m.blocks.len() > 2;
                let reason = match self.resolve(module, Side::Base) {
                    None => ModuleError::Unknown,
                    Some(target) if !target.module() => ModuleError::NotModule,
                    Some(_) if has_group => continue,
                    _ => ModuleError::NoGroup,
                };
                out.push(page.warning(
                    fence.at("template"),
                    SlotProblem::ModuleUnknown { module: module.to_owned(), name: instance.name.clone(), reason },
                ));
            }
            for m in &page.nested {
                out.push(page.warning(
                    m.fence.at("template"),
                    SlotProblem::ModuleNested { module: m.fence.template().to_owned() },
                ));
            }
            let flow = template.frames().iter().find_map(|f| {
                let name = nonempty(&f["name"])?;
                (f["flow"] == true && !repeats.names.contains(name)).then_some(name)
            });
            for extra in &repeats.overflow {
                stray = true;
                out.push(page.warning(
                    extra.piece.source,
                    SlotProblem::RepeatOverflow {
                        group: extra.group.to_owned(),
                        frame: extra.frame.to_owned(),
                        item: extra.item,
                        max: extra.max,
                        flow_frame: flow.map(str::to_owned),
                    },
                ));
            }
            let variants = &self.settings["pageTemplates"][self.ids[id]]["variants"];
            let mut visited = BTreeSet::new();
            for piece in &page.pieces {
                let name = piece.slot.as_str();
                if !visited.insert(name) || design.frame(name).is_some() {
                    continue;
                }
                if ["recto", "verso"].iter().any(|side| {
                    array(&variants[*side]["frames"]).iter().any(|v| v["name"] == name && v["remove"] != true)
                }) {
                    continue;
                }
                stray = true;
                if name.split_once('.').is_some_and(|(key, _)| unlaid.contains(key)) {
                    continue;
                }
                out.push(page.warning(
                    piece.source,
                    SlotProblem::SlotUnknown { slot: name.to_owned(), frame: flow.map(str::to_owned) },
                ));
            }
            let available = stray || flow_remains(page, template.frames());
            let continued = destinations(template.frames().iter());
            for f in template.frames() {
                let Some(name) = nonempty(&f["name"]) else { continue };
                if f["optional"] == true
                    || continued.contains(name)
                    || receivers.get(&i).is_some_and(|r| r.contains(name))
                {
                    continue;
                }
                let full = if repeats.names.contains(name) {
                    filled.contains(name)
                } else {
                    page.slots.contains_key(name) || !page_takes(page, f).is_empty() || (f["flow"] == true && available)
                };
                if !full {
                    out.push(page.warning(page.fence.range, SlotProblem::SlotEmpty { frame: name.to_owned() }));
                }
            }
            for module in modules {
                let Some(m) = page.modules.iter().find(|m| module["name"] == m.instance.name) else { continue };
                let frames = array(&module["frames"]).iter().filter_map(nonempty).filter_map(|n| design.frame(n));
                let into = destinations(frames.clone());
                let taken = module_takes(module, &m.scope);
                let remains = m.scope.unassigned.iter().any(|i| !taken.contains_key(i));
                for f in frames {
                    let Some(name) = nonempty(&f["name"]) else { continue };
                    if f["optional"] == true || into.contains(name) {
                        continue;
                    }
                    let full = if repeats.names.contains(name) {
                        filled.contains(name)
                    } else {
                        page.slots.contains_key(name)
                            || taken.values().any(|&v| v == name)
                            || (module["flow"] == name && remains)
                    };
                    if !full {
                        out.push(
                            page.warning(m.instance.fence.range, SlotProblem::SlotEmpty { frame: name.to_owned() }),
                        );
                    }
                }
            }
        }
        Ok(out)
    }
}
