//! Offline catalogue evidence for the CLI. Metadata never registers a font
//! or changes an already composed line.
use super::{Args, Report};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

type Cuts = BTreeSet<(u16, bool)>;

fn cuts(root: &Path, family: &str) -> Option<Cuts> {
    let slug =
        family.split(|c: char| !c.is_ascii_alphanumeric()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-");
    if slug.is_empty() {
        return None;
    }
    let dir = root.join("fonts").join(slug);
    let path = dir.join("meta.json");
    if dir.is_symlink() || path.is_symlink() || !path.is_file() {
        return None;
    }
    let data = crate::input::bytes(&path, 1 << 20).ok()?;
    let meta: Value = serde_json::from_slice(&data).ok()?;
    if meta["available"] != true {
        return None;
    }
    let absent: BTreeSet<_> = meta["absent"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let styles = meta["styles"].as_array();
    let normal = styles.is_none_or(|s| s.is_empty() || s.iter().any(|v| v == "normal"));
    let italic = styles.is_some_and(|s| s.iter().any(|v| v == "italic"));
    let mut result = Cuts::new();
    for weight in meta["weights"].as_array()?.iter().filter_map(Value::as_u64).filter(|w| (1..=1000).contains(w)) {
        if normal && !absent.contains(format!("{weight}-normal").as_str()) {
            result.insert((weight as u16, false));
        }
        if italic && !absent.contains(format!("{weight}-italic").as_str()) {
            result.insert((weight as u16, true));
        }
    }
    Some(result)
}

pub(super) struct Variant {
    pub page: usize,
    pub family: Arc<str>,
    pub weight: u16,
    pub italic: bool,
    pub record: Value,
}

impl Report {
    pub(super) fn fallback(&mut self, record: Value) {
        let fonts = &mut self.data["fonts"];
        if record["expected"] == false {
            fonts["unexpected"] = (fonts["unexpected"].as_u64().unwrap_or_default() + 1).into();
        }
        fonts["fallbacks"].as_array_mut().unwrap().push(record);
    }

    pub(super) fn variants(&mut self, args: &Args, mut requests: Vec<Variant>) {
        if requests.is_empty() {
            return;
        }
        let cache = args
            .get("cache-dir")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("POSTEXT_CACHE_DIR").filter(|s| !s.is_empty()).map(PathBuf::from));
        let mut catalog = BTreeMap::<String, Cuts>::new();
        let mut seen = BTreeSet::new();
        // Keep the first use even when a running element precedes the
        // first body paragraph to request the same cut.
        requests.sort_by_key(|r| r.page);
        for Variant { family, weight, italic, mut record, .. } in requests {
            let name = family.to_lowercase();
            if !seen.insert((name.clone(), weight, italic)) {
                continue;
            }
            let shipped = cache.as_ref().is_some_and(|root| {
                catalog
                    .entry(name)
                    .or_insert_with_key(|name| cuts(root, name).unwrap_or_default())
                    .contains(&(weight, italic))
            });
            if shipped {
                record["kind"] = "faceNotLoaded".into();
                record["expected"] = false.into();
                let style = if italic { "italic" } else { "normal" };
                let actual = &record["resolved"];
                let message = format!(
                    "{family} {weight} {style} is listed in the offline catalogue but was not loaded. Using {} {} instead.",
                    actual["weight"],
                    actual["style"].as_str().unwrap_or("normal")
                );
                let mut warning = json!({"kind":"fontFallback","severity":"warning","message":message,
                    "page":record["page"],"data":{"requested":record["requested"],"resolved":actual}});
                if let Some(at) = record.get("at") {
                    warning["at"] = at.clone();
                }
                self.warn(warning);
            }
            self.fallback(record);
        }
    }
}
