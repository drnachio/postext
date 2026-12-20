//! Compact the fields authored by the IDML converter. Preserve unknown
//! keys and explicit overrides of inherited styles. Use the same defaults
//! as the native edition resolver, before any locale or parent overrides.
use crate::{
    language::tag::{normalized, parts},
    style::defaults,
};
use serde_json::{Value, json};

fn same(v: &Value, d: &Value) -> bool {
    if let (Some(a), Some(b)) = (v.as_f64(), d.as_f64()) {
        return a == b;
    }
    if v.get("unit").is_some() {
        return v["unit"] == d["unit"] && v["value"].as_f64() == d["value"].as_f64();
    }
    if v.get("hex").is_some() {
        return ["hex", "model", "paletteId", "tint"].iter().all(|k| v[*k] == d[*k])
            && (v["overprint"] == true) == (d["overprint"] == true);
    }
    v == d
}
fn remove(v: &mut Value, k: &str) {
    if let Some(m) = v.as_object_mut() {
        m.remove(k);
    }
}
fn fields(v: &mut Value, d: &Value, keys: &[&str]) {
    for &k in keys {
        if let Some(value) = v.get(k)
            && same(value, &d[k])
        {
            remove(v, k)
        }
    }
}
fn section(v: &mut Value, k: &str, write: impl FnOnce(&mut Value)) {
    if let Some(s) = v.get_mut(k) {
        write(s);
        if s.as_object().is_some_and(|o| o.is_empty()) || s.as_array().is_some_and(|a| a.is_empty()) {
            remove(v, k)
        }
    }
}
fn zeros(v: &mut Value, keys: &[&str]) {
    for &k in keys {
        if v[k]["value"].as_f64() == Some(0.) {
            remove(v, k)
        }
    }
}
fn headings(v: &mut Value, d: &Value) {
    // Font properties inherit the general value. A level must keep its
    // own default when the general heading style has changed.
    if let Some(mut rows) = v.get_mut("levels").map(Value::take) {
        if let Some(levels) = rows.as_array_mut() {
            for row in levels.iter_mut() {
                let Some(level) = row["level"].as_u64().and_then(|n| n.checked_sub(1)).filter(|n| *n < 6) else {
                    continue;
                };
                let baseline = &d["levels"][level as usize];
                fields(row, baseline, &["fontSize", "italic", "numberingTemplate", "numberSeparator", "hidden"]);
                for k in ["fontFamily", "lineHeight", "color", "fontWeight", "marginTop", "marginBottom"] {
                    let inherited = v.get(k).unwrap_or(&d[k]);
                    if same(&row[k], &baseline[k]) && same(&row[k], inherited) {
                        remove(row, k)
                    }
                }
                for k in ["snapToGrid", "regainGrid", "snapTopToGrid"] {
                    if same(&row[k], v.get(k).unwrap_or(&d[k])) {
                        remove(row, k)
                    }
                }
                fields(row, &json!({"span":"column","textTransform":"none"}), &["span", "textTransform"]);
                zeros(row, &["letterSpacing", "wordSpacing"]);
                section(row, "breakBefore", |b| {
                    for k in ["enabled", "parity"] {
                        if b[k] == baseline["breakBefore"][k] && b[k] == d["levels"][1]["breakBefore"][k] {
                            remove(b, k)
                        }
                    }
                });
            }
            levels.retain(|row| row.as_object().is_none_or(|o| o.len() > 1 || !o.contains_key("level")));
        }
        if rows.as_array().is_some_and(|a| a.is_empty()) { remove(v, "levels") } else { v["levels"] = rows }
    }
    fields(
        v,
        d,
        &["textAlign", "snapToGrid", "fontFamily", "lineHeight", "fontWeight", "color", "marginTop", "marginBottom"],
    );
}
fn body(v: &mut Value, d: &Value, locale: &str) {
    fields(
        v,
        d,
        &[
            "fontFamily",
            "fontSize",
            "fontWeight",
            "lineHeight",
            "textAlign",
            "color",
            "boldColor",
            "italicColor",
            "firstLineIndent",
            "paragraphSpacing",
            "orphanMinLines",
            "widowMinLines",
            "justifyHardBreaks",
            "minWordSpacing",
            "maxWordSpacing",
            "tabInterval",
        ],
    );
    section(v, "blockquote", |q| fields(q, &d["blockquote"], &["italic", "color", "indent"]));
    let tag = normalized(locale);
    let tag = parts(&tag);
    let unhyphenated = tag.rtl()
        || matches!(tag.language, "zh" | "ja" | "ko")
        || matches!(tag.script, "thai" | "laoo" | "khmr" | "mymr");
    if !unhyphenated && v["hyphenation"] == json!({"enabled":true}) {
        remove(v, "hyphenation")
    }
}
fn callout(v: &mut Value) {
    fields(
        v,
        &json!({"backgroundEnabled":true,"background":{"hex":"#f4f4f4","model":"hex"},"borderRadius":{"unit":"em","value":0}}),
        &["backgroundEnabled", "background", "borderRadius"],
    );
    section(v, "border", |b| {
        fields(
            b,
            &json!({"enabled":false,"color":{"hex":"#cccccc","model":"hex"},"width":{"value":0.5,"unit":"pt"}}),
            &["enabled", "color", "width"],
        )
    });
    section(v, "stripe", |s| fields(s, &json!({"enabled":false}), &["enabled"]));
    section(v, "icon", |s| fields(s, &json!({"kind":"none"}), &["kind"]));
}
fn named(config: &mut Value, k: &str) {
    let Some(rows) = config.get_mut(k).and_then(Value::as_array_mut) else { return };
    for v in rows {
        if v.get("extends").is_some() {
            continue;
        }
        if v["name"] == v["id"] {
            remove(v, "name")
        }
        match k {
            "paragraphStyles" => {
                zeros(
                    v,
                    &[
                        "indent",
                        "hangingIndent",
                        "endIndent",
                        "spaceBetween",
                        "marginBottom",
                        "marginTop",
                        "letterSpacing",
                        "wordSpacing",
                    ],
                );
                fields(
                    v,
                    &json!({"italic":false,"smallCaps":false,"snapToGrid":true,"textTransform":"none"}),
                    &["italic", "smallCaps", "snapToGrid", "textTransform"],
                );
            }
            "characterStyles" => {
                if v["italic"] == false {
                    remove(v, "italic")
                }
            }
            "calloutStyles" => callout(v),
            _ => {}
        }
    }
}
pub(super) fn compact(config: &mut Value) {
    let d = defaults();
    let locale = config["locale"].as_str().unwrap_or("").to_owned();
    section(config, "page", |v| {
        let p = &d["page"];
        fields(v, p, &["sizePreset", "dpi"]);
        // A left binding can override a right-to-left script. Only the
        // unresolved automatic value is redundant in a saved project.
        if v["binding"] == "auto" {
            remove(v, "binding")
        }
        section(v, "cutLines", |c| fields(c, &p["cutLines"], &["enabled", "bleed"]));
        section(v, "margins", |m| fields(m, &p["margins"], &["top", "right", "bottom", "left", "mirror"]));
        section(v, "pageNumbering", |m| fields(m, &p["pageNumbering"], &["format", "startAt"]));
    });
    section(config, "layout", |v| {
        fields(
            v,
            &d["layout"],
            &[
                "layoutType",
                "gutterWidth",
                "columnCount",
                "sideColumnRole",
                "sideColumnSide",
                "sideColumnPercent",
                "writingMode",
            ],
        )
    });
    section(config, "bodyText", |v| body(v, &d["bodyText"], &locale));
    section(config, "headings", |v| headings(v, &d["headings"]));
    for k in ["orderedLists", "unorderedLists"] {
        section(config, k, |v| {
            fields(
                v,
                &d[k],
                &[
                    "bulletChar",
                    "fontWeight",
                    "numberFormat",
                    "separator",
                    "indent",
                    "gap",
                    "marginTop",
                    "marginBottom",
                    "itemSpacing",
                ],
            )
        });
    }
    section(config, "captionStyle", |v| {
        fields(v, &d["captionStyle"], &["align", "labelBold", "labelItalic", "descriptionItalic"])
    });
    for k in ["calloutStyles", "paragraphStyles", "tableStyles", "characterStyles"] {
        named(config, k)
    }
}
