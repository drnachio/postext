//! Validate the authored properties first, then the effective design on
//! each side. Deduplicate inherited findings by original source location.
mod fields;
mod resolved;
use super::{Catalog, Issue, Side, array, nonempty};
use serde_json::Value;
use std::collections::BTreeSet;

pub(crate) fn string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.as_f64().unwrap_or_default().to_string(),
        Value::Array(a) => a.iter().map(string).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".to_string(),
        _ => v.to_string(),
    }
}
fn written(v: &Value) -> String {
    if v.is_object() || v.is_array() { v.to_string() } else { string(v) }
}

/// Check fields in the original objects without resolving either page side.
pub(crate) fn authored_keys(settings: &Value) -> impl Iterator<Item = Issue> {
    let mut list = Findings::default();
    list.authored(settings, None);
    list.labels(settings);
    list.issues.into_iter().filter(|w| w.kind == "unknownConfigKey")
}

#[derive(Default)]
struct Findings {
    issues: Vec<Issue>,
    seen: BTreeSet<(&'static str, String, String)>,
}
impl Findings {
    fn push(&mut self, issue: Issue) {
        if self.seen.insert((issue.kind, issue.path.clone(), issue.value.clone())) {
            self.issues.push(issue);
        }
    }
    fn bad(&mut self, path: String, value: impl Into<String>, used: &str) {
        self.push(Issue::new("unknownConfigValue", path, value, used));
    }
    fn keys(&mut self, v: &Value, path: &str, allowed: &str) {
        if let Some(fields) = v.as_object() {
            for name in fields.keys().filter(|k| !allowed.split_ascii_whitespace().any(|a| a == *k)) {
                let token = name.replace('~', "~0").replace('/', "~1");
                let w = Issue::new("unknownConfigKey", format!("{path}/{token}"), name, "");
                self.push(w.suggest(allowed.split_ascii_whitespace()));
            }
        }
    }
    fn choice(&mut self, v: &Value, path: &str, key: &str, allowed: &str, used: &str) {
        if let Some(raw) = v.get(key)
            && !allowed.split_ascii_whitespace().any(|a| raw == a)
        {
            let mut issue = Issue::new("unknownConfigValue", format!("{path}/{key}"), string(raw), used);
            if raw.is_string() {
                issue = issue.suggest(allowed.split_ascii_whitespace());
            }
            self.push(issue);
        }
    }
    fn id(&mut self, v: &Value, key: &str, path: &str) -> bool {
        if !v.is_object() {
            return false;
        }
        if nonempty(&v[key]).is_some() {
            return true;
        }
        self.bad(format!("{path}/{key}"), if v[key].is_null() { String::new() } else { string(&v[key]) }, "");
        false
    }

    fn authored(&mut self, config: &Value, catalog: Option<&Catalog>) {
        let raw = array(&config["pageTemplates"]);
        for (i, t) in raw.iter().enumerate() {
            let path = format!("/pageTemplates/{i}");
            if !self.id(t, "id", &path) {
                continue;
            }
            if let Some(id) = nonempty(&t["id"])
                && catalog.is_some_and(|c| c.ids.get(id) != Some(&i))
            {
                self.push(Issue::new("templateDuplicate", &path, id, ""));
            }
            self.patch(t, &path, None);
            let variants = &t["variants"];
            if variants.is_object() {
                self.keys(variants, &format!("{path}/variants"), "recto verso");
                for key in ["recto", "verso"] {
                    if variants[key].is_object() {
                        self.patch(&variants[key], &format!("{path}/variants/{key}"), Some(key));
                    }
                }
            }
        }
    }

    fn collect(&mut self, catalog: &Catalog, dpi: f64, em: f64) {
        let config = &catalog.settings;
        let raw = array(&config["pageTemplates"]);
        self.authored(config, Some(catalog));
        let cycles = catalog
            .issues()
            .iter()
            .filter(|w| w.kind == "templateExtendsCycle")
            .map(|w| (w.path.as_str(), w))
            .collect::<std::collections::BTreeMap<_, _>>();
        for id in catalog.ids() {
            let index = catalog.ids[id];
            let path = format!("/pageTemplates/{index}");
            let t = &raw[index];
            if let Some(v) = t.get("extends")
                && !v.as_str().is_some_and(|s| catalog.ids.contains_key(s))
            {
                let w = Issue::new("templateExtendsUnknown", format!("{path}/extends"), string(v), "");
                self.push(if v.is_string() { w.suggest(catalog.ids().filter(|s| *s != id)) } else { w });
            }
            if catalog.entries[index].cyclic {
                if let Some(w) = cycles.get(format!("{path}/extends").as_str()) {
                    self.push((*w).clone());
                }
                continue;
            }
            let mut at = Some(index);
            let mut variants = false;
            while let Some(i) = at {
                if raw[i]["variants"].is_object() {
                    variants = true;
                    break;
                }
                at = catalog.entries[i].parent;
            }
            for side in [Side::Base, Side::Recto, Side::Verso] {
                if !variants && side != Side::Base {
                    break;
                }
                if let Some(template) = catalog.resolve(id, side) {
                    self.effective(catalog, template, dpi, em);
                    if side == Side::Base {
                        self.modules(t, &path, template);
                    }
                }
            }
        }
        self.labels(config);
    }
}
impl Catalog {
    /// Check the full page template and label configuration. Compare
    /// absolute and relative lengths at 96 dpi and 16 pixels per em.
    pub fn validate(&self) -> Vec<Issue> {
        self.validate_with(&[], 96., 16.)
    }
    /// Check design fields, source pointers, effective bounds, viewer
    /// overrides and resource anchor styles in the given measurement space.
    pub fn validate_with(&self, resources: &[Value], dpi: f64, em: f64) -> Vec<Issue> {
        let mut result = Findings::default();
        if self.styles.is_some() {
            result.collect(self, dpi, em);
        } else {
            // The public standalone resolver accepts unknown style IDs
            // when no list is supplied. The validator uses the book default.
            let mut checks = Self::new(self.settings.clone());
            checks.styles = Some(BTreeSet::from(["note".into()]));
            result.collect(&checks, dpi, em);
        }
        let overrides = &self.settings["htmlViewer"]["overrides"];
        if overrides.is_object() {
            let mut settings = overrides.clone();
            if settings["calloutStyles"].is_null() {
                settings["calloutStyles"] = self.settings["calloutStyles"].clone();
            }
            let mut checks = Self::new(settings.into());
            checks.styles.get_or_insert_with(|| BTreeSet::from(["note".into()]));
            let mut more = Findings::default();
            more.collect(&checks, dpi, em);
            for mut issue in more.issues {
                issue.path.insert_str(0, "/htmlViewer/overrides");
                result.push(issue);
            }
        }
        result.resources(&self.settings, resources);
        result.issues
    }
}
