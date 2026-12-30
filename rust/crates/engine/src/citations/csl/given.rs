//! The citations of a longer book, read once for all the layouts of the
//! chapters that are set alone. It is the `CitationContext` of 1.x.
use super::{Cite, Cluster, edition::Formatted};
use crate::citations::{References, normalize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

/// The works and the citations of a book, and those that one chapter prints.
#[derive(Debug, Default)]
pub(crate) struct Given {
    /// Optional rich runs from a processor registered by the host.
    pub supplied: Option<Value>,
    pub works: Arc<References>,
    pub clusters: Arc<[Cluster]>,
    /// The chapter of each citation, where the book says it.
    pub sections: Option<Vec<usize>>,
    /// The citations of this chapter, in the order of its text.
    pub local: Vec<usize>,
    /// Those of the caption and of the note of each resource it places.
    pub captions: BTreeMap<(String, &'static str), Vec<usize>>,
    /// Some chapter says where the works are listed.
    pub placed: bool,
    /// It is the last chapter of the book.
    pub last: bool,
    /// The last form that the book was given, with its settings.
    pub formatted: Mutex<Option<(Value, String, Arc<Formatted>)>>,
}

fn numbers(v: &Value) -> Vec<usize> {
    // One that is not a number names no citation, and keeps its place.
    let number = |v: &Value| v.as_u64().and_then(|n| usize::try_from(n).ok()).unwrap_or(usize::MAX);
    v.as_array().into_iter().flatten().map(number).collect()
}

impl Cluster {
    /// Read a citation cluster from the book context interchange format.
    /// Optional affixes, locators, suppression and note indices have the
    /// same defaults as in a standalone document.
    pub fn from_interchange(v: &Value) -> Self {
        let cite = |v: &Value| {
            let get = |key: &str| v[key].as_str().unwrap_or_default().to_owned();
            Cite {
                id: get("id"),
                locator: get("locator"),
                label: get("label"),
                prefix: get("prefix"),
                suffix: get("suffix"),
                suppress_author: v["suppressAuthor"] == true,
            }
        };
        Cluster {
            items: v["items"].as_array().into_iter().flatten().map(cite).collect(),
            narrative: v["mode"] == "narrative",
            note_index: v["noteIndex"].as_u64().and_then(|n| usize::try_from(n).ok()).unwrap_or(0),
        }
    }
}

impl Given {
    pub fn read(v: &Value) -> Self {
        let list = |key: &str| v[key].as_array().map_or(&[][..], Vec::as_slice);
        let mut works = References::default();
        for item in list("items").iter().filter_map(normalize) {
            works.add(item);
        }
        works.nocite.extend(list("nocite").iter().filter_map(Value::as_str).map(str::to_owned));
        let mut captions = BTreeMap::new();
        for (id, parts) in v["captions"].as_object().into_iter().flatten() {
            for part in ["caption", "note"] {
                captions.insert((id.clone(), part), numbers(&parts[part]));
            }
        }
        let clusters: Arc<[Cluster]> = list("clusters").iter().map(Cluster::from_interchange).collect();
        Self {
            supplied: v.get("supplied").filter(|v| v.is_object()).cloned(),
            works: works.into(),
            sections: v["chapters"].is_array().then(|| numbers(&v["chapters"])).filter(|c| c.len() == clusters.len()),
            clusters,
            local: numbers(&v["local"]),
            captions,
            placed: v["placed"] == true,
            last: v["last"] == true,
            formatted: Mutex::default(),
        }
    }

    /// Whether a list of the works of the book has any.
    pub fn lists(&self, all: bool) -> bool {
        let known = |id: &String| self.works.get(id).is_some();
        let cited = || self.clusters.iter().flat_map(|c| &c.items).any(|cite| known(&cite.id));
        !self.works.items().is_empty()
            && (all || self.works.nocite().iter().any(|id| id == "*" || known(id)) || cited())
    }
}
