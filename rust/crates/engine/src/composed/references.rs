//! Resolve template-local names. Use explicit traversal stacks for
//! author-controlled graphs (including malformed chains).
use super::{Catalog, Issue, array, merge::Named, nonempty, take};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn target(v: &Value) -> Option<&str> {
    v.as_str()?.strip_prefix('#').filter(|s| !s.is_empty())
}
pub(super) fn anchor(v: &Value) -> Option<&str> {
    if v["grid"].is_object() { None } else { target(&v["placement"]["anchor"]["to"]) }
}
pub(super) fn member(name: &str) -> Option<(&str, usize)> {
    let (base, ordinal) = name.strip_suffix(']')?.rsplit_once('[')?;
    if base.is_empty() || ordinal.len() > 6 || !ordinal.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((base, ordinal.parse::<usize>().ok().filter(|n| *n > 0)?))
}
fn field(v: &Value, key: &str) -> String {
    v["fieldPaths"][key]
        .as_str()
        .map_or_else(|| format!("{}/{key}", v["configPath"].as_str().unwrap_or_default()), str::to_owned)
}

fn cycle(edges: &[Vec<usize>]) -> Option<Vec<usize>> {
    let mut state = vec![0u8; edges.len()];
    let mut path = Vec::new();
    for start in 0..edges.len() {
        if state[start] != 0 {
            continue;
        }
        path.push((start, 0));
        state[start] = 1;
        while let Some((i, next)) = path.last_mut() {
            if let Some(&j) = edges[*i].get(*next) {
                *next += 1;
                match state[j] {
                    0 => {
                        state[j] = 1;
                        path.push((j, 0));
                    }
                    1 => return Some(path.iter().map(|&(n, _)| n).skip_while(|&n| n != j).chain([j]).collect()),
                    _ => {}
                }
            } else {
                state[*i] = 2;
                path.pop();
            }
        }
    }
    None
}

fn name(v: &Value) -> &str {
    v["name"].as_str().unwrap_or_default()
}

fn claims(groups: &mut [Value], frames: &BTreeSet<String>, issues: &mut Vec<Issue>) -> BTreeSet<String> {
    for g in groups.iter() {
        if frames.contains(name(g)) {
            issues.push(Issue::new("frameDuplicate", g["configPath"].as_str().unwrap_or_default(), name(g), ""));
        }
    }
    let mut claimed = BTreeSet::new();
    let mut repeated = BTreeSet::new();
    for repeat in [true, false] {
        for g in groups.iter_mut().filter(|g| g["repeat"].is_object() == repeat) {
            let mut kept = Vec::new();
            for (i, key) in array(&g["frames"]).iter().filter_map(Value::as_str).enumerate() {
                let kind = if !frames.contains(key) {
                    "groupFrameUnknown"
                } else if !claimed.insert(key.to_owned()) {
                    "groupFrameTwice"
                } else {
                    if repeat {
                        repeated.insert(key.to_owned());
                    }
                    kept.push(Value::from(key));
                    continue;
                };
                let base = if repeat { format!("{}/frames", field(g, "repeat")) } else { field(g, "frames") };
                issues.push(Issue::new(kind, format!("{base}/{i}"), key, ""));
            }
            if repeat {
                if kept.is_empty() {
                    take(g, "repeat");
                } else {
                    g["repeat"]["frames"] = Value::Array(kept.clone());
                }
            }
            g["frames"] = Value::Array(kept);
        }
    }
    repeated
}

fn anchors(
    boxes: &mut [&mut Value],
    ids: &BTreeMap<String, usize>,
    known: impl Fn(&str) -> bool,
    issues: &mut Vec<Issue>,
) {
    let mut edges = Vec::with_capacity(boxes.len());
    for b in boxes.iter_mut() {
        let mut next = Vec::new();
        if let Some(key) = anchor(b) {
            if let Some(i) = ids.get(key) {
                next.push(*i);
            } else if !known(key) {
                issues.push(Issue::new(
                    "frameAnchorUnknown",
                    format!("{}/anchor/to", field(b, "placement")),
                    format!("#{key}"),
                    "container",
                ));
                b["placement"]["anchor"]["to"] = "container".into();
            }
        }
        // A group with no explicit box depends on all its members.
        if b["placement"].is_null() && b["grid"].is_null() {
            next.extend(array(&b["frames"]).iter().filter_map(|s| ids.get(s.as_str()?).copied()));
        }
        edges.push(next);
    }
    while let Some(nodes) = cycle(&edges) {
        let Some(i) = nodes.iter().copied().filter(|&i| anchor(boxes[i]).is_some()).max() else {
            break;
        };
        let path = nodes.iter().map(|&i| name(boxes[i])).collect::<Vec<_>>().join(" → ");
        issues.push(Issue::new(
            "frameAnchorUnknown",
            format!("{}/anchor/to", field(boxes[i], "placement")),
            path,
            "container",
        ));
        boxes[i]["placement"]["anchor"]["to"] = "container".into();
        edges[i].clear();
    }
}

fn decorations(
    entries: &mut [Named],
    module: bool,
    known: impl Fn(&str) -> bool,
    repeated: &BTreeSet<String>,
    issues: &mut Vec<Issue>,
) {
    let ids = entries.iter().filter_map(|e| e.value["id"].as_str().map(str::to_owned)).collect::<BTreeSet<_>>();
    let valid = |id: &str| known(id) || ids.contains(id);
    for entry in entries {
        let v = &mut entry.value;
        if v["kind"] == "connector" {
            let mut check = |end: &Value, many: bool, path: String| {
                let to = &end["to"];
                if target(to).is_some_and(|key| {
                    module || valid(key) || many && key.strip_suffix("[*]").is_some_and(|n| repeated.contains(n))
                }) {
                    return true;
                }
                let raw = to.as_str().unwrap_or(if end.get("to").is_some() { "null" } else { "undefined" });
                issues.push(Issue::new("frameAnchorUnknown", format!("{}/{path}/to", entry.path), raw, ""));
                false
            };
            let lost = !check(&v["from"], false, "from".into());
            if lost {
                take(v, "from");
            }
            let many = v["to"].is_array();
            let ends = if many { array(&v["to"]) } else { std::slice::from_ref(&v["to"]) };
            let kept = ends
                .iter()
                .enumerate()
                .filter(|(i, end)| check(end, true, if many { format!("to/{i}") } else { "to".into() }))
                .map(|(_, v)| v.clone())
                .collect::<Vec<_>>();
            if lost || kept.len() != ends.len() {
                v["to"] = Value::Array(kept);
            }
        } else if let Some(to) = target(&v["placement"]["anchor"]["to"])
            && !valid(to)
        {
            issues.push(Issue::new(
                "frameAnchorUnknown",
                format!("{}/placement/anchor/to", entry.path),
                format!("#{to}"),
                "container",
            ));
            v["placement"]["anchor"]["to"] = "container".into();
        }
    }
}

fn chains(catalog: &Catalog, frames: &mut [Value], issues: &mut Vec<Issue>) {
    let index = frames.iter().enumerate().map(|(i, f)| (name(f).to_owned(), i)).collect::<BTreeMap<_, _>>();
    let mut edges = Vec::with_capacity(frames.len());
    for f in frames.iter_mut() {
        let mut next = vec![];
        if let Some(key) = nonempty(&f["next"]) {
            if let Some(&i) = index.get(key) {
                next.push(i);
            } else {
                issues.push(Issue::new("overflowTargetUnknown", field(f, "next"), key, ""));
                take(f, "next");
            }
        }
        let link = &f["overflow"]["continueIn"];
        if let Some(dest) = link.as_str() {
            if let Some(&i) = target(link).and_then(|id| index.get(id)) {
                next.push(i);
            } else if !(dest == "next-page"
                || dest
                    .strip_prefix("page:")
                    .is_some_and(|s| !s.split('#').next().unwrap_or_default().trim().is_empty())
                || dest.strip_prefix("template:").is_some_and(|id| catalog.usable(id)))
            {
                issues.push(Issue::new("overflowTargetUnknown", field(f, "overflow/continueIn"), dest, ""));
                take(&mut f["overflow"], "continueIn");
            }
        }
        edges.push(next);
    }
    while let Some(nodes) = cycle(&edges) {
        let path = nodes.iter().map(|&i| name(&frames[i])).collect::<Vec<_>>().join(" → ");
        let i = nodes[nodes.len() - 2];
        let to = nodes[0];
        let first = frames[i]["next"] == name(&frames[to]);
        let key = if first { "next" } else { "overflow/continueIn" };
        issues.push(Issue::new("frameChainLoop", field(&frames[i], key), path, ""));
        if first {
            take(&mut frames[i], "next");
            edges[i].remove(0);
        } else {
            take(&mut frames[i]["overflow"], "continueIn");
            edges[i].pop();
        }
    }
}

pub(super) fn settle(
    catalog: &Catalog,
    frames: &mut [Value],
    groups: &mut [Value],
    elements: &mut [Named],
    data: &Value,
    issues: &mut Vec<Issue>,
) {
    let names = frames.iter().map(|f| name(f).to_owned()).collect::<BTreeSet<_>>();
    if let Some(styles) = &catalog.styles {
        for f in frames.iter_mut() {
            if let Some(id) = nonempty(&f["style"])
                && !styles.contains(id)
            {
                issues.push(Issue::new("frameStyleUnknown", field(f, "style"), id, ""));
                take(f, "style");
            }
        }
    }
    let repeated = claims(groups, &names, issues);
    let mut boxes = frames.iter_mut().chain(groups.iter_mut().filter(|g| !names.contains(name(g)))).collect::<Vec<_>>();
    let index = boxes.iter().enumerate().map(|(i, b)| (name(b).to_owned(), i)).collect::<BTreeMap<_, _>>();
    let known = |key: &str| index.contains_key(key) || member(key).is_some_and(|(base, _)| repeated.contains(base));
    anchors(&mut boxes, &index, known, issues);
    decorations(elements, data["role"] == "module", known, &repeated, issues);
    chains(catalog, frames, issues);
}

pub(super) fn nest(groups: &mut [Value], module: bool) {
    let roots = groups
        .iter()
        .filter(|g| g["modules"] == true)
        .map(|g| (name(g).to_owned(), nonempty(&g["within"]).map(str::to_owned)))
        .collect::<BTreeMap<_, _>>();
    for g in groups.iter_mut().filter(|g| g["modules"] == true) {
        if module {
            for key in ["modules", "overflow", "within", "templates"] {
                take(g, key);
            }
        } else if g["within"].is_string() {
            let mut cursor = name(g);
            let mut visited = BTreeSet::new();
            let ok = loop {
                if !visited.insert(cursor) {
                    break false;
                }
                match roots.get(cursor) {
                    Some(Some(next)) => cursor = next,
                    Some(None) => break true,
                    None => break false,
                }
            };
            if !ok {
                take(g, "within");
                take(g, "templates");
            }
        }
    }
}
