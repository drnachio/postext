//! Round trip edition axes, condition sets and custom text variables.
use super::super::design::Condition;
use super::{Document, Map, Value, json};
use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};
use unicode_normalization::UnicodeNormalization;

/// NFKD slug common to the IDML condition and named style importers.
/// The latter have a length limit and do not keep underscores.
pub(super) fn slug(s: &str, fallback: &str, edition: bool) -> String {
    let mut name = String::new();
    let mut hyphen = false;
    for c in s.nfkd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() || (edition && matches!(c, '-' | '_')) {
            if hyphen && !name.is_empty() {
                name.push('-')
            }
            name.push(c);
            hyphen = false;
        } else {
            hyphen = true
        }
    }
    let raw = name.trim_matches('-');
    let raw = if edition { raw } else { raw[..raw.len().min(48)].trim_end_matches('-') };
    if raw.is_empty() { fallback.to_owned() } else { raw.to_owned() }
}

#[derive(Default, Debug)]
pub(super) struct Ids(HashMap<String, usize>);
impl Ids {
    pub fn take(&mut self, base: &str) -> String {
        let mut next = match self.0.get(base) {
            None => {
                self.0.insert(base.into(), 2);
                return base.into();
            }
            Some(&n) => n,
        };
        loop {
            let value = format!("{base}-{next}");
            next += 1;
            if !self.0.contains_key(&value) {
                self.0.insert(base.into(), next);
                self.0.insert(value.clone(), 2);
                return value;
            }
        }
    }
}

#[derive(Debug)]
enum Term {
    Expression(String),
    Is(String, String),
}
#[derive(Default, Debug)]
struct Axis {
    values: Vec<String>,
    selected: Option<String>,
    label: Option<String>,
    labels: Map<String, Value>,
}
#[derive(Default, Debug)]
pub(super) struct Editions {
    terms: HashMap<String, Term>,
    axes: IndexMap<String, Axis>,
    flags: HashSet<String>,
    variables: Map<String, Value>,
    names: HashMap<String, String>,
}

impl Editions {
    pub(super) fn new(doc: &Document) -> Self {
        let mut out = Self::default();
        for condition in doc.design.conditions.values() {
            out.read(condition)
        }
        let mut used = Ids::default();
        for (id, v) in &doc.design.text_variables {
            if v.kind != "CustomTextType" {
                continue;
            }
            let name = used.take(&slug(&v.name, "variable", true));
            out.variables.insert(name.clone(), v.contents.as_deref().unwrap_or("").into());
            out.names.insert(id.clone(), name);
        }
        out
    }
    fn read(&mut self, c: &Condition) {
        if self.terms.contains_key(&c.id) {
            return;
        }
        let get = |key: &str| c.label.as_ref()?.get(key).filter(|s| !s.is_empty());
        let term = if let Some(expr) = get("postext:when") {
            Term::Expression(expr.clone())
        } else if let (Some(key), Some(value)) = (get("postext:axis"), get("postext:value")) {
            let axis = self.axes.entry(key.clone()).or_default();
            if !axis.values.contains(value) {
                axis.values.push(value.clone());
            }
            if c.visible && axis.selected.is_none() {
                axis.selected = Some(value.clone())
            }
            if let Some((a, b)) = c.name.split_once(": ") {
                if a != key {
                    axis.label = Some(a.to_owned())
                }
                if b != value {
                    axis.labels.insert(value.clone(), b.into());
                }
            }
            Term::Is(key.clone(), value.clone())
        } else {
            let display = if c.name.is_empty() { c.id.strip_prefix("Condition/").unwrap_or(&c.id) } else { &c.name };
            let mut name = slug(display, "condition", true);
            if self.axes.contains_key(&name) {
                let base = slug(&c.name, "condition", true);
                let mut n = 2;
                while self.axes.contains_key(&name) {
                    name = format!("{base}-{n}");
                    n += 1;
                }
            }
            self.flags.insert(name.clone());
            self.axes.insert(
                name.clone(),
                Axis {
                    values: vec!["shown".into(), "hidden".into()],
                    selected: Some(if c.visible { "shown" } else { "hidden" }.into()),
                    label: Some(display.into()),
                    ..Default::default()
                },
            );
            Term::Is(name, "shown".into())
        };
        self.terms.insert(c.id.clone(), term);
    }
    pub(super) fn variable(&self, id: &str) -> Option<&str> {
        self.names.get(id).map(String::as_str)
    }
    pub(super) fn when(&mut self, ids: &[String]) -> Option<String> {
        if ids.is_empty() {
            return None;
        }
        for id in ids {
            if !self.terms.contains_key(id) {
                self.read(&Condition {
                    id: id.clone(),
                    name: id.strip_prefix("Condition/").unwrap_or(id).to_owned(),
                    visible: true,
                    label: None,
                });
            }
        }
        let mut by_axis = IndexMap::<&str, Vec<&str>>::new();
        let mut expressions = Vec::new();
        for id in ids {
            match &self.terms[id] {
                Term::Expression(e) => expressions.push(if ids.len() > 1 { format!("({e})") } else { e.clone() }),
                Term::Is(name, value) => {
                    let choices = by_axis.entry(name).or_default();
                    if !choices.contains(&value.as_str()) {
                        choices.push(value)
                    }
                }
            }
        }
        let tests = by_axis.into_iter().rev().map(|(key, vs)| {
            if vs.len() == 1 { format!("{key}={}", vs[0]) } else { format!(r#"{key}="{}""#, vs.join(" ")) }
        });
        Some(tests.chain(expressions).collect::<Vec<_>>().join(" or "))
    }

    pub(super) fn append(&self, doc: &Document, conditions: bool, config: &mut Map<String, Value>) {
        if !self.variables.is_empty() {
            config.insert("variables".into(), Value::Object(self.variables.clone()));
        }
        if self.axes.is_empty() || !conditions {
            return;
        }
        let mut axes = Map::new();
        for (key, a) in &self.axes {
            let mut obj = json!({"values":a.values});
            if let Some(selected) = a.selected.as_ref().filter(|s| Some(*s) != a.values.first()) {
                obj["default"] = selected.as_str().into()
            }
            if let Some(label) = a.label.as_ref().filter(|l| !l.is_empty()) {
                obj["label"] = label.as_str().into()
            }
            if !a.labels.is_empty() {
                obj["labels"] = Value::Object(a.labels.clone())
            }
            axes.insert(key.clone(), obj);
        }
        let mut conditions = json!({"axes": axes});
        let mut variants = Map::new();
        for set in &doc.design.condition_sets {
            if set.name.is_empty() {
                continue;
            }
            let mut values = Map::new();
            for (id, &shown) in &set.visibility {
                let Some(Term::Is(k, v)) = self.terms.get(id) else { continue };
                if self.flags.contains(k) {
                    values.insert(k.clone(), if shown { "shown" } else { "hidden" }.into());
                } else if shown && !values.contains_key(k) {
                    values.insert(k.clone(), v.as_str().into());
                }
            }
            if !values.is_empty() {
                variants.insert(set.name.clone(), Value::Object(values));
            }
        }
        if let Some(active) =
            doc.design.condition_sets.iter().find(|s| Some(&s.id) == doc.design.active_condition_set.as_ref())
            && variants.contains_key(&active.name)
        {
            conditions["active"] = active.name.as_str().into()
        }
        if !variants.is_empty() {
            conditions["variants"] = Value::Object(variants)
        }
        config.insert("conditions".into(), conditions);
    }
}
