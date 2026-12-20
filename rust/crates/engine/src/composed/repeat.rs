//! Split each occurrence only once. The repeated grid assigns a direct
//! child to another cell frame only when that frame belongs to the set.
use super::{PageSource, Piece, Template, array, nonempty};
use crate::{Error, Limits, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

pub(super) struct Excess<'a> {
    pub group: &'a str,
    pub frame: &'a str,
    pub item: usize,
    pub max: usize,
    pub piece: &'a Piece,
}

#[derive(Default)]
pub(super) struct Part {
    pub indices: Vec<usize>,
    pub fence: Option<usize>,
}
impl Part {
    fn add(&mut self, source: &Piece, indices: Range<usize>) {
        self.indices.extend(indices);
        if self.fence.is_none() {
            self.fence = source.fence
        }
    }
}
pub(super) struct Cell<'a> {
    pub group: &'a str,
    pub item: usize,
    pub parts: BTreeMap<&'a str, Part>,
}

#[derive(Default)]
pub(super) struct Repeats<'a> {
    pub names: BTreeSet<&'a str>,
    pub items: Vec<Cell<'a>>,
    pub overflow: Vec<Excess<'a>>,
}

impl<'a> Repeats<'a> {
    pub fn read(page: &'a PageSource, template: &'a Template) -> Result<Self> {
        let mut out = Self::default();
        let mut budget = Limits::default().file_bytes;
        for g in template.groups() {
            if g["kind"] != "grid" {
                continue;
            }
            let list = array(&g["repeat"]["frames"]);
            let Some(frame) = list.first().and_then(nonempty) else { continue };
            let Some(group) = nonempty(&g["name"]) else { continue };
            let members = list.iter().filter_map(nonempty).collect::<BTreeSet<_>>();
            out.names.extend(members.iter().copied());
            let max = g["repeat"]["max"].as_f64().map(|n| n as usize);
            let mut item = 0;
            for piece in page.pieces.iter().filter(|p| members.contains(p.slot.as_str())) {
                item += 1;
                budget = budget
                    .checked_sub(size_of::<Cell>() + size_of_val(piece))
                    .and_then(|b| b.checked_sub(piece.indices.len().saturating_mul(size_of::<usize>())))
                    .ok_or(Error::Limit("page grid items"))?;
                if let Some(max) = max
                    && item > max
                {
                    out.overflow.push(Excess { group, frame, item, max, piece });
                    continue;
                }
                let mut main = Part::default();
                let mut parts = BTreeMap::<&str, Part>::new();
                let mut at = piece.indices.start;
                for child in &piece.inner {
                    if child.slot == piece.slot || !members.contains(child.slot.as_str()) {
                        continue;
                    }
                    main.add(piece, at..child.fence.unwrap_or(child.indices.start));
                    parts.entry(&child.slot).or_default().add(child, child.indices.clone());
                    // Both markers of the nested frame stay out of the parent.
                    at = child.indices.end + usize::from(child.fence.is_some());
                }
                main.add(piece, at..piece.indices.end);
                parts.insert(&piece.slot, main);
                out.items.push(Cell { group, item, parts });
            }
        }
        Ok(out)
    }
    pub fn filled(&self) -> BTreeSet<&'a str> {
        self.items
            .iter()
            .flat_map(|i| i.parts.iter())
            .filter_map(|(&k, p)| (!p.indices.is_empty()).then_some(k))
            .collect()
    }
}

use super::{
    modules::weight,
    references::{anchor, target},
    take,
};
use serde_json::{Value, json};
use std::sync::Arc;

fn instance(f: &Value, item: usize, group: &str, owners: &BTreeMap<&str, &str>) -> Value {
    let mut result = f.clone();
    let local = |n: &str| owners.get(n).copied() == Some(group);
    let name = f["name"].as_str().unwrap_or_default();
    result["name"] = format!("{name}[{item}]").into();
    take(&mut result, "takes");
    result["flow"] = false.into();
    if let Some(to) = anchor(f).filter(|s| local(s)) {
        result["placement"]["anchor"]["to"] = format!("#{to}[{item}]").into();
    }
    if let Some(n) = nonempty(&f["next"]) {
        if local(n) {
            result["next"] = format!("{n}[{item}]").into()
        } else {
            take(&mut result, "next");
        }
    }
    if let Some(links) = result.get_mut("growWith").and_then(Value::as_array_mut) {
        for link in links {
            if let Some(n) = link.as_str().filter(|s| local(s)) {
                *link = format!("{n}[{item}]").into()
            }
        }
    }
    if let Some(n) = target(&f["overflow"]["continueIn"]) {
        if local(n) {
            result["overflow"]["continueIn"] = format!("#{n}[{item}]").into()
        } else {
            take(&mut result["overflow"], "continueIn");
        }
    }
    result
}
fn outward(link: &mut Value, owners: &BTreeMap<&str, &str>) {
    if let Some(group) = target(&link["to"]).and_then(|n| owners.get(n)) {
        link["to"] = format!("#{group}").into()
    }
}
fn expand_names(values: &Value, owners: &BTreeMap<&str, &str>, names: &BTreeMap<&str, Vec<Value>>) -> Value {
    let mut out = vec![];
    let mut done = BTreeSet::new();
    for n in array(values) {
        if let Some(&group) = n.as_str().and_then(|key| owners.get(key)) {
            if done.insert(group) {
                out.extend_from_slice(&names[group])
            }
        } else {
            out.push(n.clone())
        }
    }
    Value::Array(out)
}

impl Repeats<'_> {
    /// Materialize only the requested instances. Cap the multiplication
    /// of configuration by input text before allocating frame copies.
    pub fn expand(&self, base: &Arc<Template>, limit: usize) -> Result<Arc<Template>> {
        if self.names.is_empty() {
            return Ok(base.clone());
        }
        let mut owners = BTreeMap::new();
        let mut definitions = BTreeMap::new();
        let mut names = BTreeMap::new();
        let mut cells = BTreeMap::new();
        for group in base.groups().iter().filter(|g| g["kind"] == "grid" && !array(&g["repeat"]["frames"]).is_empty()) {
            let Some(id) = nonempty(&group["name"]) else { continue };
            let mut list = vec![];
            let mut cost = 0usize;
            for key in array(&group["repeat"]["frames"]).iter().filter_map(nonempty) {
                if let Some(f) = base.frame(key)
                    && *owners.entry(key).or_insert(id) == id
                {
                    list.push(f);
                    cost = cost.saturating_add(weight(f)).saturating_add(key.len() * 3 + 64);
                }
            }
            definitions.insert(id, (list, cost));
            names.insert(id, vec![]);
            cells.insert(id, vec![]);
        }
        let mut instances = BTreeMap::<&str, Vec<Value>>::new();
        let mut remaining = limit;
        let mut heads = None;
        for cell in &self.items {
            // The occurrence still participates in source numbering
            // and the author's maximum. Only a story reserves a cell
            // on the physical page. A styled empty head is a story.
            if !cell.parts.iter().any(|(&name, part)| {
                if !part.indices.is_empty() {
                    return true;
                }
                if part.fence.is_none() || base.frame(name).and_then(|f| nonempty(&f["style"])).is_none() {
                    return false;
                }
                let roots = heads.get_or_insert_with(|| base.heads());
                roots.get(name).is_none_or(|&root| root == name || !self.names.contains(root))
            }) {
                continue;
            }
            let (members, cost) = &definitions[cell.group];
            remaining = remaining.checked_sub(*cost).ok_or(Error::Limit("page grid expansion"))?;
            let mut ids = Vec::with_capacity(members.len());
            for &f in members {
                let placed = instance(f, cell.item, cell.group, &owners);
                ids.push(placed["name"].clone());
                instances.entry(cell.group).or_default().push(placed);
            }
            names.get_mut(cell.group).unwrap().extend_from_slice(&ids);
            cells.get_mut(cell.group).unwrap().push(json!({"item":cell.item,"frames":ids}));
        }
        let mut data = base.data.clone();
        let mut frames = vec![];
        for mut f in data["frames"].take().as_array_mut().into_iter().flatten().map(Value::take) {
            if let Some(id) = nonempty(&f["name"]).and_then(|name| owners.get(name)) {
                if let Some(replacements) = instances.remove(id) {
                    frames.extend(replacements)
                }
            } else {
                if let Some(group) = anchor(&f).and_then(|n| owners.get(n)) {
                    f["placement"]["anchor"]["to"] = format!("#{group}").into();
                }
                frames.push(f);
            }
        }
        data["frames"] = Value::Array(frames);
        for g in data["groups"].as_array_mut().into_iter().flatten() {
            let id = nonempty(&g["name"]).unwrap_or_default();
            if let Some(items) = cells.remove(id) {
                g["frames"] = Value::Array(names[id].clone());
                g["items"] = Value::Array(items);
            } else if g["modules"] == true {
                g["frames"] = expand_names(&g["frames"], &owners, &names);
                for cell in g.get_mut("items").and_then(Value::as_array_mut).into_iter().flatten() {
                    cell["frames"] = expand_names(&cell["frames"], &owners, &names);
                }
            }
        }
        for element in data["decoration"]["elements"].as_array_mut().into_iter().flatten() {
            if element["kind"] == "connector" {
                if let Some(from) = element.get_mut("from") {
                    outward(from, &owners)
                }
                if let Some(to) = element.get_mut("to") {
                    if let Some(all) = to.as_array_mut() {
                        for link in all {
                            outward(link, &owners)
                        }
                    } else {
                        outward(to, &owners)
                    }
                }
            } else if let Some(group) = target(&element["placement"]["anchor"]["to"]).and_then(|n| owners.get(n)) {
                element["placement"]["anchor"]["to"] = format!("#{group}").into();
            }
        }
        Ok(Arc::new(Template::new(data, base.issues.clone())))
    }
}
