//! Scope local names during module instantiation. The base template
//! and the module library stay immutable across page edits.
use super::{Catalog, Side, Template, array, nonempty, take};
use crate::{Error, Limits, Result};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// One use of a module template within a page, in Markdown order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Module<'a> {
    /// Local instance name, including any inferred occurrence suffix.
    pub name: &'a str,
    /// ID of a template with the `module` role.
    pub template: &'a str,
}

struct Scope<'a> {
    prefix: &'a str,
    local: BTreeSet<&'a str>,
}
impl Scope<'_> {
    fn rename(&self, name: &str) -> String {
        format!("{}.{name}", self.prefix)
    }
    fn link(&self, to: &mut Value, container: bool, instance: bool) {
        let Some(raw) = to.as_str() else {
            return;
        };
        if raw == "container" && container {
            *to = format!("#{}", self.prefix).into();
            return;
        }
        let Some(id) = raw.strip_prefix('#') else {
            return;
        };
        let base = if instance { id.split('[').next().unwrap_or(id) } else { id };
        if self.local.contains(base) {
            *to = format!("#{}", self.rename(id)).into();
        }
    }
    fn placement(&self, v: &mut Value, container: bool) {
        let Some(p) = v.get_mut("placement").filter(|p| p.is_object()) else {
            return;
        };
        if p["anchor"].is_object() {
            let to = &mut p["anchor"]["to"];
            if to.is_null() {
                *to = "container".into();
            }
            self.link(to, container, false);
        }
        for key in ["width", "height", "maxWidth"] {
            if let Some(to) = p.get_mut("size").and_then(|s| s.get_mut(key)).and_then(|m| m.get_mut("to")) {
                self.link(to, container, false);
            }
        }
    }
    fn names(&self, value: &Value, known: bool) -> Value {
        Value::Array(
            array(value)
                .iter()
                .filter_map(Value::as_str)
                .filter(|s| !known || self.local.contains(s))
                .map(|n| self.rename(n).into())
                .collect(),
        )
    }
    fn frame(&self, f: &Value) -> Value {
        let mut v = f.clone();
        v["name"] = self.rename(f["name"].as_str().unwrap_or_default()).into();
        self.placement(&mut v, false);
        v["flow"] = false.into();
        take(&mut v, "grid");
        take(&mut v, "takes");
        if let Some(next) = nonempty(&f["next"]) {
            if self.local.contains(next) {
                v["next"] = self.rename(next).into();
            } else {
                take(&mut v, "next");
            }
        }
        if f["growWith"].is_array() {
            let names = self.names(&f["growWith"], true);
            if array(&names).is_empty() {
                take(&mut v, "growWith");
            } else {
                v["growWith"] = names;
            }
        }
        if let Some(to) = f["overflow"]["continueIn"].as_str().and_then(|s| s.strip_prefix('#')) {
            if self.local.contains(to) {
                v["overflow"]["continueIn"] = format!("#{}", self.rename(to)).into();
            } else {
                take(&mut v["overflow"], "continueIn");
            }
        }
        v
    }
    fn group(&self, g: &Value) -> Value {
        let mut v = g.clone();
        v["name"] = self.rename(g["name"].as_str().unwrap_or_default()).into();
        v["frames"] = self.names(&g["frames"], false);
        if g["repeat"].is_object() {
            v["repeat"]["frames"] = self.names(&g["repeat"]["frames"], false);
        }
        self.placement(&mut v, false);
        take(&mut v, "grid");
        v
    }
    fn element(&self, e: &Value) -> Value {
        let mut v = e.clone();
        if let Some(id) = e["id"].as_str() {
            v["id"] = self.rename(id).into();
        }
        if e["kind"] == "connector" {
            if let Some(to) = v.get_mut("from").and_then(|s| s.get_mut("to")) {
                self.link(to, false, true);
            }
            if let Some(targets) = v.get_mut("to") {
                let ends = match targets {
                    Value::Array(a) => a.as_mut_slice(),
                    _ => std::slice::from_mut(targets),
                };
                for end in ends {
                    if let Some(to) = end.get_mut("to") {
                        self.link(to, false, true);
                    }
                }
            }
        } else {
            self.placement(&mut v, true);
        }
        v
    }
}

// Count materialized settings before copying them. The budget limits
// amplification by many uses of the same (potentially large) definition.
pub(super) fn weight(data: &Value) -> usize {
    let mut todo = vec![data];
    let mut total = 0usize;
    while let Some(v) = todo.pop() {
        total = total.saturating_add(std::mem::size_of::<Value>());
        match v {
            Value::String(s) => total = total.saturating_add(s.len()),
            Value::Object(m) => {
                for (k, v) in m {
                    total = total.saturating_add(k.len());
                    todo.push(v);
                }
            }
            Value::Array(a) => todo.extend(a),
            _ => (),
        }
    }
    total
}

fn nested<'a>(page: &'a Template, root: &str) -> Vec<&'a Value> {
    page.groups()
        .iter()
        .filter(|g| {
            let mut at = *g;
            while let Some(parent) = nonempty(&at["within"]) {
                if parent == root {
                    return true;
                }
                let Some(found) = page.group(parent) else {
                    break;
                };
                at = found;
            }
            false
        })
        .collect()
}
fn extend(target: &mut Value, items: impl IntoIterator<Item = Value>) {
    target.as_array_mut().expect("normalized array").extend(items);
}
fn names(items: &[Value], field: &str) -> Value {
    Value::Array(items.iter().filter_map(|v| v.get(field).filter(|k| k.is_string()).cloned()).collect())
}

impl Catalog {
    /// Resolve a page and scope the modules requested by its content.
    /// Missing modules, non-module templates and duplicate uses do not
    /// produce instances. An empty expansion reuses the cached design.
    pub fn expand(&self, id: &str, side: Side, uses: &[Module<'_>]) -> Result<Option<Arc<Template>>> {
        self.expand_with_limit(id, side, uses, Limits::default().file_bytes)
    }
    /// Like [Self::expand], with a budget for repeated setting values,
    /// measured in bytes of values and their text (excluding allocator overhead).
    pub fn expand_with_limit(
        &self,
        id: &str,
        side: Side,
        uses: &[Module<'_>],
        mut remaining: usize,
    ) -> Result<Option<Arc<Template>>> {
        let Some(page) = self.shared(id, side) else {
            return Ok(None);
        };
        if uses.is_empty() || page.module() {
            return Ok(Some(page.clone()));
        }
        let Some(root) = page.groups().iter().position(|g| g["modules"] == true && g["within"].is_null()) else {
            return Ok(Some(page.clone()));
        };
        let group = &page.groups()[root];
        let inner = nested(page, group["name"].as_str().unwrap_or_default());
        let parents = inner.iter().filter_map(|g| g["within"].as_str()).collect::<BTreeSet<_>>();
        let mut used = BTreeSet::new();
        let mut weights = BTreeMap::new();
        let mut frames = vec![];
        let mut groups = vec![];
        let mut elements = vec![];
        let mut paths = vec![];
        let mut modules = vec![];
        let mut items = vec![];
        for instance in uses {
            let Some(def) = self.resolve(instance.template, Side::Base).filter(|t| t.module()) else {
                continue;
            };
            if !used.insert(instance.name) {
                continue;
            }
            let cost = *weights.entry(instance.template).or_insert_with(|| weight(&def.data));
            let original = array(&def.data["decoration"]["elements"]);
            let count = def.frames().len() + def.groups().len() + original.len() + 1;
            remaining = remaining
                .checked_sub(cost)
                .and_then(|n| n.checked_sub(instance.name.len().saturating_mul(count)))
                .ok_or(Error::Limit("page module expansion"))?;
            let scope = Scope {
                prefix: instance.name,
                local: def
                    .frames
                    .keys()
                    .chain(def.groups.keys())
                    .map(String::as_str)
                    .chain(original.iter().filter_map(|e| e["id"].as_str()))
                    .collect(),
            };
            let start = frames.len();
            let gs = groups.len();
            let es = elements.len();
            frames.extend(def.frames().iter().map(|f| scope.frame(f)));
            groups.extend(def.groups().iter().map(|g| scope.group(g)));
            elements.extend(original.iter().map(|e| scope.element(e)));
            paths.extend_from_slice(array(&def.data["decorationPaths"]));
            let mut record = json!({"name":instance.name,"template":instance.template,"group":group["name"],
                "configPath":def.path(),"frames":names(&frames[start..],"name"),"groups":names(&groups[gs..],"name"),
                "elements":names(&elements[es..],"id")});
            for f in def.frames() {
                let name = f["name"].as_str().unwrap_or_default();
                if f["flow"] == true && record["flow"].is_null() {
                    record["flow"] = scope.rename(name).into();
                }
                if let Some(key) = nonempty(&f["takes"])
                    && record["takes"][key].is_null()
                {
                    record["takes"][key] = scope.rename(name).into();
                }
            }
            for k in ["width", "grow", "shrink"] {
                if let Some(v) = def.data.get(k) {
                    record[k] = v.clone();
                }
            }
            if !original.is_empty() {
                let at = array(&page.data["decoration"]["elements"]).len() + es;
                record["decoration"] = json!({"start":at,"end":at+original.len()});
            }
            let mut item = json!({"item":items.len()+1,"frames":record["frames"],"module":instance.name});
            if let Some(g) = inner.iter().find(|g| match g["templates"].as_array() {
                Some(list) => list.iter().any(|id| id == instance.template),
                None => !parents.contains(g["name"].as_str().unwrap_or_default()),
            }) {
                record["nested"] = g["name"].clone();
                item["nested"] = g["name"].clone();
            }
            modules.push(record);
            items.push(item);
        }
        if modules.is_empty() {
            return Ok(Some(page.clone()));
        }
        if group["overflow"]["continueIn"] == "next-page" {
            // A module goes on whole, as its track says.
            for f in &mut frames {
                if f["overflow"]["continueIn"].as_str().is_some_and(|rule| !rule.starts_with('#')) {
                    f["overflow"]["unusedRule"] = f["overflow"]["continueIn"].take();
                }
            }
        }
        let mut data = page.data.clone();
        data["groups"][root]["frames"] = names(&frames, "name");
        data["groups"][root]["items"] = Value::Array(items);
        extend(&mut data["frames"], frames);
        extend(&mut data["groups"], groups);
        extend(&mut data["decoration"]["elements"], elements);
        extend(&mut data["decorationPaths"], paths);
        data["modules"] = Value::Array(modules);
        Ok(Some(Arc::new(Template::new(data, page.issues.clone()))))
    }
}
