//! Offline catalogue evidence for the CLI. Metadata never registers a font
//! or changes an already composed line.
use super::{Args, Report};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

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
        let cache = crate::fonts::cache(args);
        let mut catalog = BTreeMap::<String, BTreeSet<postext::Cut>>::new();
        let mut seen = BTreeSet::new();
        // Keep the first use even when a running element precedes the
        // first body paragraph to request the same cut.
        requests.sort_by_key(|r| r.page);
        for Variant { family, weight, italic, mut record, .. } in requests {
            let name = family.to_lowercase();
            if !seen.insert((name.clone(), weight, italic)) {
                continue;
            }
            let shipped = cache.as_ref().is_some_and(|cache| {
                catalog
                    .entry(name)
                    .or_insert_with_key(|name| cache.family(name).map(|f| f.cuts()).unwrap_or_default())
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
