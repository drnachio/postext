//! Entries and subentries in the order they print. The order never depends
//! on a page, so it is set once for all the passes.
use super::{
    Mark,
    groups::{Group, Grouping, Groups},
    levels,
    pages::{Ranges, Use},
    words::Words,
};
use crate::{
    Diagnostic,
    language::{
        collate::{self, Collator, japanese::Reading},
        tag::{normalized, parts},
    },
};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default)]
struct Node {
    term: String,
    sort: Option<String>,
    reading: Option<String>,
    ruby: Option<String>,
    uses: Vec<Use>,
    ranges: Ranges,
    see: Vec<String>,
    also: Vec<String>,
    children: Vec<usize>,
}

pub(in crate::layout) struct Entry {
    pub(super) level: usize,
    pub(super) term: String,
    pub(super) uses: Vec<Use>,
    pub(super) see: Vec<String>,
    pub(super) also: Vec<String>,
    /// Groups before its own.
    pub(super) group: usize,
    /// It opens a group, under this head when the groups have one.
    pub(super) opens: bool,
    pub(super) head: Option<Arc<str>>,
}

/// The entries of one named index.
pub(in crate::layout) struct Index {
    pub(super) entries: Vec<Entry>,
    pub(super) words: Words,
    pub warnings: Vec<Diagnostic>,
}

/// A key to sort by: letters weighed as the language does, or a reading.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Letters(collate::Key, collate::Key),
    Reading(Reading, Reading),
}

struct Order {
    collator: Collator,
    japanese: bool,
    arabic: bool,
    without_article: bool,
}

impl Order {
    /// What an entry files by.
    fn text(&self, node: &Node) -> String {
        let plain = || crate::Parser::term(&node.term, &Value::Null).value.to_string();
        if self.japanese {
            let read = node.reading.clone().or_else(|| node.ruby.clone());
            return read.or_else(|| node.sort.clone()).unwrap_or_else(plain);
        }
        let own = node.reading.clone().or_else(|| node.sort.clone());
        if !self.arabic {
            return own.unwrap_or_else(plain);
        }
        let article = !self.without_article || own.is_some();
        collate::arabic::key(&own.unwrap_or_else(plain), article)
    }

    fn key(&self, text: &str, term: &str) -> Key {
        if self.japanese {
            Key::Reading(Reading::new(text), Reading::new(term))
        } else {
            Key::Letters(self.collator.key(text), self.collator.key(term))
        }
    }
}

fn add(list: &mut Vec<String>, value: Option<&String>) {
    if let Some(v) = value
        && !list.contains(v)
    {
        list.push(v.clone());
    }
}

struct Tree {
    nodes: Vec<Node>,
    named: HashMap<(usize, String), usize>,
}

impl Tree {
    /// The first node holds the main entries.
    fn node(&mut self, path: &[String]) -> usize {
        let mut at = 0;
        for term in path {
            at = match self.named.get(&(at, term.clone())) {
                Some(&n) => n,
                None => {
                    let n = self.nodes.len();
                    self.nodes.push(Node { term: term.clone(), ..Node::default() });
                    self.nodes[at].children.push(n);
                    self.named.insert((at, term.clone()), n);
                    n
                }
            };
        }
        at
    }

    /// The terms from the main entry down to one, as a mark writes them.
    fn path(&self, node: usize) -> String {
        let term = &self.nodes[node].term;
        match self.nodes.iter().position(|n| n.children.contains(&node)).filter(|n| *n > 0) {
            Some(parent) => format!("{}!{term}", self.path(parent)),
            None => term.clone(),
        }
    }

    /// Whether a cross-reference names an entry, by its term or its key.
    fn holds(&self, target: &str) -> bool {
        let mut at = 0;
        let mut any = false;
        for term in levels(target) {
            let found = self.named.get(&(at, term.clone())).copied().or_else(|| {
                let wanted = term.to_lowercase();
                self.nodes[at].children.iter().copied().find(|&n| {
                    let node = &self.nodes[n];
                    node.sort.as_deref().unwrap_or(&node.term).to_lowercase() == wanted
                })
            });
            let Some(n) = found else { return false };
            at = n;
            any = true;
        }
        any
    }
}

impl Index {
    pub fn build(marks: &[Mark], name: &str, cfg: &Value, locale: &str) -> Self {
        let tag = cfg["locale"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(locale);
        let words = Words::new(cfg, tag);
        let grouping = Grouping::new(cfg["groupBy"].as_str(), tag);
        let tag = normalized(tag);
        let lang = parts(&tag);
        let mut warnings = vec![];
        let warn = |code, text| Diagnostic::warning(code, text).with("index", name);
        let mut tree = Tree { nodes: vec![Node::default()], named: HashMap::new() };
        for (n, mark) in marks.iter().enumerate().filter(|(_, m)| &*m.index == name && !m.path.is_empty()) {
            let at = tree.node(&mark.path);
            let node = &mut tree.nodes[at];
            node.sort = node.sort.take().or_else(|| mark.sort.clone());
            node.reading = node.reading.take().or_else(|| mark.reading.clone());
            node.ruby = node.ruby.take().or_else(|| mark.ruby.clone());
            add(&mut node.see, mark.see.as_ref());
            add(&mut node.also, mark.also.as_ref());
            // The reader is sent elsewhere, so this place is no use of it.
            if mark.see.is_some() {
                continue;
            }
            let (passage, unopened) = node.ranges.read(n, mark);
            if unopened {
                let term = mark.path.join("!");
                let text = format!("a range of {term} ends without a start");
                warnings.push(warn("indexRangeUnclosed", text).with("term", term).with("missing", "start"));
            }
            node.uses.extend(passage);
        }
        for at in 0..tree.nodes.len() {
            for passage in std::mem::take(&mut tree.nodes[at].ranges).rest() {
                let term = tree.path(at);
                let text = format!("a range of {term} starts without an end");
                let notice = warn("indexRangeUnclosed", text).with("term", term);
                warnings.push(notice.with("missing", "end"));
                tree.nodes[at].uses.push(passage);
            }
        }
        for node in &tree.nodes {
            for target in node.see.iter().chain(&node.also).filter(|t| !tree.holds(t)) {
                let text = format!("the index has no entry {target}");
                warnings.push(warn("indexSeeUnknown", text).with("target", target.as_str()));
            }
        }
        // A grouping of Chinese characters sorts by its own order anywhere.
        let han = grouping.han(&tag);
        let sorting = match han {
            Some(_) if lang.language != "zh" => "zh",
            _ => &*tag,
        };
        let order = Order {
            collator: Collator::new(sorting, han),
            japanese: lang.language == "ja" || matches!(grouping, Grouping::Row | Grouping::Kana),
            without_article: cfg["ignoreArticle"].as_bool().unwrap_or(lang.language == "ar"),
            arabic: matches!(lang.script, "arab" | "aran") || cfg["ignoreArticle"] == true,
        };
        let groups = Groups {
            grouping,
            collator: &order.collator,
            words: &words,
            language: lang.language,
            simplified: lang.language == "zh" && lang.script != "hant",
        };
        if order.japanese {
            for node in tree.nodes.iter().skip(1) {
                if collate::japanese::has_ideographs(&order.text(node)) {
                    let text = format!("the index entry {} has no reading", node.term);
                    warnings.push(warn("indexReadingMissing", text).with("term", node.term.as_str()));
                }
            }
        }
        let mut roots: Vec<_> = std::mem::take(&mut tree.nodes[0].children)
            .into_iter()
            .map(|n| {
                let node = &tree.nodes[n];
                let text = order.text(node);
                let key = order.key(&text, &node.term);
                let group = match &key {
                    Key::Reading(reading, _) => groups.reading(reading, &text),
                    Key::Letters(..) => groups.of(&text),
                };
                (group, key, n)
            })
            .collect();
        roots.sort_by(|(a, x, _), (b, y, _)| (a.rank, a.order).cmp(&(b.rank, b.order)).then_with(|| x.cmp(y)));
        let heads = cfg["groups"]["enabled"] != false && grouping != Grouping::None;
        let mut entries = Vec::with_capacity(tree.nodes.len());
        let mut last: Option<Group> = None;
        let mut group = 0;
        for (own, _, n) in roots {
            // Without heads, what parts two groups is their kind.
            let opens = last.as_ref().is_none_or(|last| {
                if grouping == Grouping::None { last.rank != own.rank } else { last.label != own.label }
            });
            if opens && last.is_some() {
                group += 1;
            }
            let first = entries.len();
            list(&mut tree, &order, n, group, &mut entries);
            if opens {
                entries[first].opens = true;
                entries[first].head = Some(&own.label).filter(|s| heads && !s.is_empty()).map(|s| s.as_str().into());
            }
            last = Some(own);
        }
        Self { entries, words, warnings }
    }
}

/// An entry and all those under it. The depth is that of the text, so the
/// ones still to come wait in a list and not in calls.
fn list(tree: &mut Tree, order: &Order, n: usize, group: usize, out: &mut Vec<Entry>) {
    let mut waiting = vec![(n, 0)];
    while let Some((n, level)) = waiting.pop() {
        let node = std::mem::take(&mut tree.nodes[n]);
        out.push(Entry {
            level,
            term: node.term,
            uses: node.uses,
            see: node.see,
            also: node.also,
            group,
            opens: false,
            head: None,
        });
        let mut children = node.children;
        children.sort_by_cached_key(|&n| order.key(&order.text(&tree.nodes[n]), &tree.nodes[n].term));
        waiting.extend(children.into_iter().rev().map(|n| (n, level + 1)));
    }
}
