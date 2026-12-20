//! Validation that needs effective names and inherited lengths.
use super::super::{Template, normalize::dim};
use super::{Catalog, Findings, Issue, array, nonempty, string, written};
use crate::style::pixels;
use serde_json::Value;

fn names(t: &Template) -> impl Iterator<Item = &str> {
    t.frames().iter().chain(t.groups()).filter_map(|v| v["name"].as_str())
}
fn pointer(f: &Value, k: &str) -> String {
    f["fieldPaths"][k]
        .as_str()
        .map_or_else(|| format!("{}/{k}", f["configPath"].as_str().unwrap_or_default()), str::to_owned)
}

impl Findings {
    pub(super) fn effective(&mut self, catalog: &Catalog, t: &Template, dpi: f64, em: f64) {
        for w in t.issues().iter().cloned() {
            let frames = || t.frames().iter().filter_map(|f| nonempty(&f["name"]));
            let ids = || catalog.ids().filter(|s| catalog.usable(s));
            let issue = match w.kind {
                "groupFrameUnknown" => w.suggest(frames()),
                "frameStyleUnknown" => {
                    let styles = array(&catalog.settings["calloutStyles"]);
                    if catalog.settings["calloutStyles"].is_array() {
                        w.suggest(styles.iter().filter_map(|s| s["id"].as_str()))
                    } else {
                        w.suggest(["note"])
                    }
                }
                "frameAnchorUnknown" if !w.value.contains(" → ") => {
                    let decoration = w.path.contains("/decoration/");
                    let elements = array(&t.settings()["decoration"]["elements"])
                        .iter()
                        .filter(|_| decoration)
                        .filter_map(|e| e["id"].as_str());
                    w.suggest(names(t).chain(elements).map(|id| format!("#{id}")))
                }
                "overflowTargetUnknown" if w.path.ends_with("/next") => w.suggest(frames()),
                "overflowTargetUnknown" if w.path.ends_with("/overflowTemplate") => w.suggest(ids()),
                "overflowTargetUnknown" if w.value.starts_with('#') => w.suggest(frames().map(|n| format!("#{n}"))),
                "overflowTargetUnknown" if w.value.starts_with("template:") => {
                    w.suggest(ids().map(|n| format!("template:{n}")))
                }
                "overflowTargetUnknown" => w.suggest(["next-page", "page:<id>"]),
                _ => w,
            };
            self.push(issue);
        }
        for f in t.frames() {
            self.bounds(f, dpi, em);
            for name in array(&f["growWith"]).iter().filter_map(Value::as_str) {
                if f["name"] != name && (t.frame(name).is_some() || t.group(name).is_some()) {
                    continue;
                }
                let w = Issue::new("unknownConfigValue", pointer(f, "growWith"), name, "");
                self.push(w.suggest(names(t).filter(|n| f["name"] != *n)));
            }
        }
    }

    fn bounds(&mut self, f: &Value, dpi: f64, em: f64) {
        let px = |v: &Value| pixels(v, dpi, em).ok();
        let text = |v: &Value| format!("{}{}", string(&v["value"]), v["unit"].as_str().unwrap_or_default());
        for (axis, key) in [("Width", "width"), ("Height", "height")] {
            let lo = format!("min{axis}");
            let hi = format!("max{axis}");
            let min = &f[&lo];
            let max = &f[&hi];
            let lower = px(min);
            let upper = px(max);
            if let (Some(a), Some(b)) = (lower, upper)
                && a > b + 1e-6
            {
                self.push(Issue::new(
                    "frameMinMax",
                    pointer(f, &lo),
                    format!("{lo} {} > {hi} {}", text(min), text(max)),
                    &text(min),
                ));
            }
            let Some(size) = px(&f[key]) else {
                continue;
            };
            let path = || {
                if f["fieldPaths"].get(key).is_none()
                    && let Some(p) = f["fieldPaths"]["placement"].as_str()
                {
                    format!("{p}/size/{key}")
                } else {
                    pointer(f, key)
                }
            };
            if lower.is_some_and(|n| size < n - 1e-6) {
                self.push(Issue::new(
                    "frameMinMax",
                    path(),
                    format!("{key} {} < {lo} {}", text(&f[key]), text(min)),
                    &text(min),
                ));
            } else if let Some(b) = upper {
                let used = if lower.is_some_and(|a| a > b) { min } else { max };
                if size > lower.unwrap_or_default().max(b) + 1e-6 {
                    self.push(Issue::new(
                        "frameMinMax",
                        path(),
                        format!("{key} {} > {hi} {}", text(&f[key]), text(max)),
                        &text(used),
                    ));
                }
            }
        }
    }

    pub(super) fn modules(&mut self, t: &Value, path: &str, design: &Template) {
        let module = design.module();
        if let Some(v) = t.get("width")
            && (!module || !(v == "fill" || dim(v) || v["percent"].as_f64().is_some_and(|p| p > 0.)))
        {
            self.bad(format!("{path}/width"), written(v), if module { "fill" } else { "" });
        }
        for k in ["grow", "shrink"] {
            if let Some(v) = t.get(k)
                && (!module || v.as_f64().is_none_or(|n| n < 0.))
            {
                self.bad(format!("{path}/{k}"), string(v), "");
            }
        }
        if module {
            for key in ["page", "area", "header", "footer", "variants", "spread", "gutter", "overflowTemplate"] {
                if let Some(value) = t.get(key) {
                    self.bad(format!("{path}/{key}"), written(value), "");
                }
            }
        }
        for (i, g) in array(&t["groups"]).iter().enumerate().filter(|(_, g)| g["modules"] == true) {
            if module {
                self.bad(format!("{path}/groups/{i}/modules"), "true", "false");
            } else if let Some(parent) = nonempty(&g["within"])
                && g["name"] != parent
                && nonempty(&g["name"]).and_then(|id| design.group(id)).is_none_or(|g| g["within"] != parent)
            {
                self.bad(format!("{path}/groups/{i}/within"), parent, "");
            }
        }
    }
}
