//! Combine only the keys that the template format declares mergeable.
//! Keep source pointers while applying a patch, before the field values
//! are normalized. One bad patch must not mutate a sibling variant.
use super::{Catalog, Issue, Side, Template, array, nonempty, normalize, object, references};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug)]
pub(super) struct Named {
    pub value: Value,
    pub path: String,
    pub fields: Value,
}

#[derive(Default)]
struct List {
    entries: Vec<Option<Named>>,
    by_name: BTreeMap<String, usize>,
}

/// Lay the settings of a look over others, down to its colours and lengths.
pub(crate) fn look(target: &mut Value, value: &Value) {
    let whole = |v: &Value| ["hex", "unit", "kind"].iter().any(|k| v.get(*k).is_some());
    for (k, v) in value.as_object().into_iter().flatten() {
        if v.is_object() && !whole(v) && target[k].is_object() {
            look(&mut target[k], v);
        } else {
            target[k] = v.clone();
        }
    }
}

impl List {
    fn patch(&mut self, values: &Value, base: &str, decoration: bool, issues: &mut Vec<Issue>) {
        let key = if decoration { "id" } else { "name" };
        let mut written = BTreeSet::new();
        for (i, v) in array(values).iter().enumerate().filter(|(_, v)| v.is_object()) {
            let name = nonempty(&v[key]);
            if !decoration && name.is_none() {
                continue;
            }
            let path = format!("{base}/{i}");
            if !decoration
                && let Some(name) = name
                && !written.insert(name)
            {
                issues.push(Issue::new("frameDuplicate", path, name, ""));
                continue;
            }
            if v["remove"] == true {
                if let Some(at) = name.and_then(|n| self.by_name.remove(n)) {
                    self.entries[at] = None;
                }
                continue;
            }
            let at = name.and_then(|n| self.by_name.get(n).copied()).unwrap_or_else(|| {
                let position = self.entries.len();
                if let Some(n) = name {
                    self.by_name.insert(n.to_owned(), position);
                }
                let size = v.as_object().map_or(0, serde_json::Map::len);
                let mut value = Value::Object(serde_json::Map::with_capacity(size));
                if !decoration {
                    value["name"] = json!(name);
                }
                self.entries.push(Some(Named {
                    value,
                    path: String::new(),
                    fields: Value::Object(serde_json::Map::with_capacity(if decoration { 0 } else { size })),
                }));
                position
            });
            let e = self.entries[at].as_mut().expect("live named entry");
            e.path = path;
            for (field, raw) in v.as_object().into_iter().flatten() {
                if decoration {
                    e.value[field] = raw.clone();
                    continue;
                }
                if matches!(field.as_str(), "remove" | "name") {
                    continue;
                }
                let pointer = format!("{}/{field}", e.path);
                if field == "look" && raw.is_object() {
                    look(object(&mut e.value[field]), raw);
                } else if matches!(field.as_str(), "fit" | "overflow" | "padding" | "rules")
                    && let Some(fields) = raw.as_object()
                {
                    let dest = object(&mut e.value[field]);
                    for (sub, value) in fields {
                        dest[sub] = value.clone();
                        e.fields[format!("{field}/{sub}")] = Value::String(format!("{pointer}/{sub}"));
                    }
                } else {
                    e.value[field] = raw.clone();
                }
                e.fields[field] = Value::String(pointer);
            }
        }
    }
    fn finish(self) -> impl Iterator<Item = Named> {
        self.entries.into_iter().flatten()
    }
}

#[derive(Default)]
struct Merged {
    settings: Value,
    paths: Value,
    frames: List,
    groups: List,
    elements: List,
    issues: Vec<Issue>,
}

impl Merged {
    fn patch(&mut self, patch: &Value, path: &str, variant: bool) {
        for key in ["area", "overflowTemplate", "bodyStyle", "palette", "header", "footer"] {
            if let Some(v) = patch.get(key) {
                self.settings[key] = v.clone();
                self.paths[key] = Value::String(format!("{path}/{key}"));
            }
        }
        if !variant {
            for key in ["spread", "gutter", "role", "width", "grow", "shrink"] {
                if let Some(v) = patch.get(key) {
                    self.settings[key] = v.clone();
                }
            }
        }
        for key in ["page", "grid"] {
            if let Some(fields) = patch[key].as_object() {
                let dest = object(&mut self.settings[key]);
                for (k, v) in fields {
                    if k == "margins"
                        && key == "page"
                        && let Some(sides) = v.as_object()
                    {
                        let margins = object(&mut dest[k]);
                        for (side, d) in sides {
                            margins[side] = d.clone();
                        }
                    } else {
                        dest[k] = v.clone();
                    }
                }
            }
        }
        self.frames.patch(&patch["frames"], &format!("{path}/frames"), false, &mut self.issues);
        self.groups.patch(&patch["groups"], &format!("{path}/groups"), false, &mut self.issues);
        self.elements.patch(
            &patch["decoration"]["elements"],
            &format!("{path}/decoration/elements"),
            true,
            &mut self.issues,
        );
    }
}

pub(super) fn resolve(catalog: &Catalog, index: usize, side: Side) -> Template {
    let source = array(&catalog.settings["pageTemplates"]);
    let mut chain = Vec::new();
    let mut at = Some(index);
    // Content validation may need the declarations in a broken
    // inheritance chain. Layout never admits a cyclic template.
    let mut visited = catalog.entries[index].cyclic.then(BTreeSet::new);
    while let Some(i) = at {
        if visited.as_mut().is_some_and(|seen| !seen.insert(i)) {
            break;
        }
        chain.push(i);
        at = catalog.entries[i].parent;
    }
    let mut merged = Merged::default();
    for &i in chain.iter().rev() {
        merged.patch(&source[i], &format!("/pageTemplates/{i}"), false);
    }
    let mut variant = None;
    if merged.settings["spread"] != true
        && let Some(key) = side.key()
    {
        for &i in chain.iter().rev() {
            let v = &source[i]["variants"][key];
            if v.is_object() {
                merged.patch(v, &format!("/pageTemplates/{i}/variants/{key}"), true);
                variant = Some(key);
            }
        }
    }
    let Merged { settings, paths, frames, groups, elements, mut issues } = merged;
    let mut data = normalize::template(&source[index], settings, &paths);
    data["configPath"] = json!(format!("/pageTemplates/{index}"));
    data["chain"] = Value::Array(chain.iter().map(|&i| source[i]["id"].clone()).collect());
    if let Some(side) = variant {
        data["variant"] = side.into();
    }
    let mut frames = frames.finish().map(|e| normalize::frame(e, &data["grid"])).collect::<Vec<_>>();
    let mut groups = groups.finish().map(|e| normalize::group(e, &data["grid"])).collect::<Vec<_>>();
    let mut elements = elements.finish().collect::<Vec<_>>();
    references::settle(catalog, &mut frames, &mut groups, &mut elements, &data, &mut issues);
    if let Some(id) = data.get("overflowTemplate")
        && !id.as_str().is_some_and(|id| catalog.usable(id))
    {
        issues.push(Issue::new(
            "overflowTargetUnknown",
            paths["overflowTemplate"].as_str().unwrap_or_default(),
            id.as_str().map_or_else(|| id.to_string(), str::to_owned),
            "",
        ));
        super::take(&mut data, "overflowTemplate");
    }
    references::nest(&mut groups, data["role"] == "module");
    data["frames"] = Value::Array(frames);
    data["groups"] = Value::Array(groups);
    let (values, paths) = elements.into_iter().map(|e| (e.value, Value::String(e.path))).unzip();
    data["decoration"]["elements"] = Value::Array(values);
    data["decorationPaths"] = Value::Array(paths);
    Template::new(data, issues)
}
