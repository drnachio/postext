//! Style resolution for the content between a part's fences.
use super::{Insets, Styles, array, pixels};
use crate::Result;
use serde_json::Value;
use std::sync::Arc;

// General settings and level settings use different names in the
// published schema. Separators inherit until a level overrides them.
fn level_key(key: &str) -> Option<&str> {
    Some(match key {
        "bulletFontSize" | "numberFontSize" => "fontSize",
        "bulletVerticalOffset" | "numberVerticalOffset" => "verticalOffset",
        "fontFamily"
        | "fontWeight"
        | "color"
        | "italic"
        | "bulletChar"
        | "indent"
        | "numberFormat"
        | "prefix"
        | "separator"
        | "separatorFontFamily"
        | "separatorFontWeight"
        | "separatorItalic"
        | "separatorColor"
        | "separatorGap" => key,
        _ => return None,
    })
}

const DEPENDENTS: [(&str, &str); 4] = [
    ("fontFamily", "separatorFontFamily"),
    ("fontWeight", "separatorFontWeight"),
    ("italic", "separatorItalic"),
    ("color", "separatorColor"),
];

fn same(a: &Value, b: &Value) -> bool {
    if !a["hex"].is_null() { a["hex"] == b["hex"] } else { a == b }
}

fn set(target: &mut Value, key: &str, v: &Value, ordered: bool) {
    if ordered
        && let Some((_, dep)) = DEPENDENTS.iter().find(|(k, _)| *k == key)
        && same(&target[*dep], &target[key])
    {
        target[*dep] = v.clone();
    }
    target[key] = v.clone();
}

fn apply(list: &mut Value, settings: &Value, ordered: bool) {
    let Some(fields) = settings.as_object() else { return };
    // Parent properties precede dependent properties irrespective of
    // JSON key order. Explicit level values always win.
    for dependent in [false, true] {
        for (key, value) in fields {
            if key == "levels" || key.starts_with("separator") != dependent {
                continue;
            }
            if let Some(level) = level_key(key) {
                let old = list[key].clone();
                let parent = DEPENDENTS.iter().find(|(_, d)| *d == key).map(|p| p.0);
                if let Some(levels) = list["levels"].as_array_mut() {
                    for l in levels {
                        if same(&l[level], &old) || parent.is_some_and(|k| same(&l[level], &l[k])) {
                            set(l, level, value, ordered);
                        }
                    }
                }
            }
            set(list, key, value, ordered);
        }
    }
    for local in array(&settings["levels"]) {
        let Some(level) =
            list["levels"].as_array_mut().and_then(|levels| levels.iter_mut().find(|l| l["level"] == local["level"]))
        else {
            continue;
        };
        if let Some(values) = local.as_object() {
            for dependent in [false, true] {
                for (key, value) in values {
                    if key.starts_with("separator") == dependent
                        && (level_key(key).is_some_and(|k| k == key)
                            || matches!(key.as_str(), "fontSize" | "verticalOffset"))
                    {
                        set(level, key, value, ordered);
                    }
                }
            }
        }
    }
}

impl Styles {
    pub(crate) fn list(&self, ordered: bool) -> &Value {
        match &self.part_lists {
            Some(pair) => &pair[usize::from(ordered)],
            None => &self.settings[if ordered { "orderedLists" } else { "unorderedLists" }],
        }
    }

    pub(crate) fn part_body(&self) -> Result<Self> {
        let mut local = self.clone();
        let part = &self.settings["parts"];
        let m = &part["margins"];
        let dpi = self.page.dpi;
        let px = |name: &str| pixels(&m[name], dpi, dpi * 8. / 72.);
        let page = &mut local.page;
        page.margins = Insets { top: px("top")?, right: px("right")?, bottom: px("bottom")?, left: px("left")? };
        page.mirror = m["mirror"] == true;
        page.columns = 1;
        page.side = None;
        page.balance = false;
        page.flow = true;
        page.validate()?;
        let v = &part["bodyStyle"];
        let mut body = self.body.overlay(v, page)?;
        let base = &self.settings["bodyText"];
        let indent = super::dim(&base["firstLineIndent"], dpi, body.text.size, body.first_indent);
        if base["hangingIndent"] == true {
            body.indent = indent;
        } else {
            body.first_indent = indent;
        }
        local.body = Arc::new(body);
        let mut bullets = self.list(false).clone();
        let mut numbers = self.list(true).clone();
        apply(&mut bullets, &serde_json::json!({"color":v["bulletColor"]}), false);
        apply(
            &mut numbers,
            &serde_json::json!({"color":v["numberColor"],"fontWeight":self.body.text.bold_weight}),
            true,
        );
        apply(&mut bullets, &v["unorderedLists"], false);
        apply(&mut numbers, &v["orderedLists"], true);
        local.part_lists = Some(Arc::new([bullets, numbers]));
        Ok(local)
    }
}
