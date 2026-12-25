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

    /// The fields of the warning in the 1.x interchange format.
    pub fn details(&self) -> Vec<(&'static str, Value)> {
        let mut out: Vec<(_, Value)> = vec![("template", self.template.as_str().into())];
        match &self.problem {
            SlotProblem::TemplateUnknown | SlotProblem::ModuleAsPage => (),
            SlotProblem::SpreadMismatch { fence, template_spread } => {
                out.extend([("fence", (*fence).into()), ("templateSpread", (*template_spread).into())]);
            }
            SlotProblem::SlotEmpty { frame } => out.push(("frame", frame.as_str().into())),
            SlotProblem::SlotUnknown { slot, frame } => {
                out.push(("slot", slot.as_str().into()));
                out.extend(frame.as_deref().map(|f| ("frame", f.into())));
            }
            SlotProblem::ModuleUnknown { module, name, reason } => {
                let reason = match reason {
                    ModuleError::Unknown => "unknown",
                    ModuleError::NotModule => "notModule",
                    ModuleError::NoGroup => "noGroup",
                };
                out.extend([("module", module.as_str().into()), ("name", name.as_str().into())]);
                out.push(("reason", reason.into()));
            }
            SlotProblem::ModuleNameRejected { module, name, used, reason } => {
                let reason = if *reason == NameError::Taken { "taken" } else { "invalid" };
                out.extend([("module", module.as_str().into()), ("name", name.as_str().into())]);
                out.extend([("used", used.as_str().into()), ("reason", reason.into())]);
            }
            SlotProblem::ModuleNested { module } => out.push(("module", module.as_str().into())),
            SlotProblem::RepeatOverflow { group, frame, item, max, flow_frame } => {
                out.extend([("group", group.as_str().into()), ("frame", frame.as_str().into())]);
                out.extend([("item", (*item).into()), ("max", (*max).into())]);
                out.extend(flow_frame.as_deref().map(|f| ("flowFrame", f.into())));
            }
            SlotProblem::LookUnknown { frame, look, suggestion } => {
                out.extend([("frame", frame.as_str().into()), ("look", look.as_str().into())]);
                out.extend(suggestion.as_deref().map(|s| ("suggestion", s.into())));
            }
        }
        out.push(("fenceIndex", self.index.into()));
        out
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

fn check_looks(page: &PageSource, known: &[&str], out: &mut Vec<SlotWarning>) {
    for frame in &page.frames {
        let Some(look) = frame.fence.attrs.get("look").map(|s| s.trim()).filter(|s| !s.is_empty()) else {
            continue;
        };
        if known.contains(&look) {
            continue;
        }
        let suggestion = Issue::new("lookUnknown", "", look, "").suggest(known).suggestion;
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

pub(crate) fn jump_priority(name: &str, goal: Option<&str>, head: &str, sender: &str) -> u8 {
    if goal == Some(name) {
        0
    } else if name == head {
        1
    } else if name == sender {
        2
    } else {
        3
    }
}

// A jump is consumed by the first subsequent page with this ID,
// including when its design is absent. Hold only the pending requests.
struct Jump<'a> {
    goal: Option<String>,
    head: &'a str,
    name: &'a str,
}
#[derive(Default)]
pub(crate) struct SlotChecks<'a> {
    pending: BTreeMap<String, Vec<Jump<'a>>>,
    pub slots: Vec<SlotWarning>,
    pub looks: Vec<SlotWarning>,
}
impl<'a> SlotChecks<'a> {
    fn receivers(&mut self, catalog: &'a Catalog, page: &PageSource) -> BTreeSet<&'a str> {
        let mut reserved = BTreeSet::new();
        let incoming = page.fence.attrs.get("id").and_then(|id| self.pending.remove(id));
        let Some(design) = catalog.resolve(page.fence.template(), Side::Base) else { return reserved };
        if let Some(incoming) = incoming {
            let flow = page.slots.keys().any(|key| design.frame(key).is_none()) || flow_remains(page, design.frames());
            for Jump { goal, head, name } in incoming {
                let available = design.frames().iter().filter_map(|f| {
                    let n = nonempty(&f["name"])?;
                    if reserved.contains(n)
                        || page.slots.contains_key(n)
                        || !page_takes(page, f).is_empty()
                        || (flow && f["flow"] == true)
                    {
                        return None;
                    }
                    Some(n)
                });
                let choice = available.min_by_key(|&n| jump_priority(n, goal.as_deref(), head, name));
                if let Some(n) = choice {
                    reserved.insert(n);
                }
            }
        }

        let mut previous = None;
        for f in design.frames() {
            let Some((id, goal)) = nonempty(&f["overflow"]["continueIn"]).and_then(|r| page.jump(r)) else { continue };
            let name = f["name"].as_str().unwrap_or_default();
            let mut head = name;
            let mut seen = BTreeSet::from([head]);
            let links = previous.get_or_insert_with(|| {
                let mut links = BTreeMap::new();
                for f in design.frames() {
                    if let Some(next) = nonempty(&f["next"]) {
                        links.entry(next).or_insert(f["name"].as_str().unwrap_or_default());
                    }
                }
                links
            });
            while let Some(&prior) = links.get(head)
                && seen.insert(prior)
            {
                head = prior;
            }
            self.pending.entry(id).or_default().push(Jump { goal, head, name });
        }
        reserved
    }
    pub fn visit(&mut self, catalog: &'a Catalog, page: &PageSource, looks: Option<&[&str]>) -> Result<()> {
        let receivers = self.receivers(catalog, page);
        catalog.check_page(page, &receivers, &mut self.slots)?;
        if let Some(known) = looks {
            check_looks(page, known, &mut self.looks);
        }
        Ok(())
    }
}

impl Catalog {
    /// Check only references to named frame looks. This check also
    /// visits nested and unslotted frame fences.
    pub fn check_looks(&self, pages: &[PageSource]) -> Vec<SlotWarning> {
        let mut out = vec![];
        let known = self.known_looks();
        for page in pages {
            check_looks(page, &known, &mut out);
        }
        out
    }

    pub(crate) fn known_looks(&self) -> Vec<&str> {
        array(&self.settings["frameLooks"]).iter().filter_map(|v| nonempty(&v["id"])).collect()
    }

    /// Validate slot names, required content, repeated grids, modules,
    /// spreads and cross-page jumps. Pass pages in one chapter's reading
    /// order so later receiving frames are recognized.
    pub fn check_slots(&self, pages: &[PageSource]) -> Result<Vec<SlotWarning>> {
        let mut checks = SlotChecks::default();

        for page in pages {
            checks.visit(self, page, None)?;
        }
        Ok(checks.slots)
    }

    fn check_page(&self, page: &PageSource, receivers: &BTreeSet<&str>, out: &mut Vec<SlotWarning>) -> Result<()> {
        let id = page.fence.template();
        let at = page.fence.at("template");
        let Some(&index) = self.ids.get(id) else {
            out.push(page.warning(at, SlotProblem::TemplateUnknown));
            return Ok(());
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
            return Ok(());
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
            out.push(
                page.warning(
                    m.fence.at("template"),
                    SlotProblem::ModuleNested { module: m.fence.template().to_owned() },
                ),
            );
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
            if ["recto", "verso"]
                .iter()
                .any(|side| array(&variants[*side]["frames"]).iter().any(|v| v["name"] == name && v["remove"] != true))
            {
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
            if f["optional"] == true || continued.contains(name) || receivers.contains(name) {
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
                    out.push(page.warning(m.instance.fence.range, SlotProblem::SlotEmpty { frame: name.to_owned() }));
                }
            }
        }
        Ok(())
    }
}
