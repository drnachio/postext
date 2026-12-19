//! Translate older rule sets without stamping over the original manifest.
//! Keep the order of bundle/configVersion/migrate.ts. Pins only supply
//! missing settings, except when an old value needs a unit conversion.
use super::Chapter;
use super::manifest::array;
use super::signals::{Signals, cjk, has_string};
use serde_json::{Value, json};

fn put(root: &mut Value, path: &str, value: impl Into<Value>) {
    let mut node = root;
    let mut keys = path.split('.').peekable();
    while let Some(key) = keys.next() {
        let Some(object) = node.as_object_mut() else { return };
        if keys.peek().is_none() {
            object.entry(key).or_insert_with(|| value.into());
            return;
        }
        node = object.entry(key).or_insert_with(|| json!({}));
    }
}

fn each(root: &mut Value, path: &str, mut update: impl FnMut(&mut Value)) {
    if let Some(list) = root.pointer_mut(path).and_then(Value::as_array_mut) {
        for entry in list.iter_mut().filter(|v| v.is_object()) {
            update(entry);
        }
    }
}

pub(super) fn heading_breaks(config: &mut Value) {
    fn pin(entry: &mut Value) {
        put(entry, "breakBefore.enabled", false);
        if entry["breakBefore"]["enabled"] == true {
            put(entry, "breakBefore.parity", "any");
        }
    }
    if let Some(map) = config.get_mut("headings").and_then(Value::as_object_mut) {
        let list = map.entry("levels").or_insert_with(|| json!([]));
        if let Some(levels) = list.as_array_mut() {
            if let Some(h) = levels.iter_mut().find(|e| e["level"] == 1) {
                pin(h);
            } else {
                levels.push(json!({"level":1,"breakBefore":{"enabled":false}}));
            }
        }
    }
    each(config, "/headingStyles", |style| {
        if style["breakBefore"].is_object() {
            pin(style);
        }
    });
}

fn rename(config: &mut Value) {
    if let Some(body) = config.get_mut("bodyText").and_then(Value::as_object_mut) {
        for (old, new) in [("bindCitations", "citationBreaks"), ("bindOperators", "operatorBreaks")] {
            if body.shift_remove(old) == Some(Value::Bool(true)) {
                body.entry(new).or_insert_with(|| "avoid".into());
            }
        }
    }
}

fn math(config: &mut Value) {
    if config["math"]["enabled"] == false {
        return;
    }
    let Some(math) = config.as_object_mut().unwrap().entry("math").or_insert_with(|| json!({})).as_object_mut() else {
        return;
    };
    let factor = 0.5 / 0.442;
    let size = math.get("fontSizeScale").and_then(Value::as_f64).unwrap_or(1.0) * factor;
    if size == 1.0 {
        math.shift_remove("fontSizeScale");
    } else {
        math.insert("fontSizeScale".into(), size.into());
    }
    for key in ["marginTop", "marginBottom"] {
        let margin = math.entry(key).or_insert_with(|| json!({"unit":"em","value":0.8}));
        if matches!(margin["unit"].as_str(), Some("em" | "rem")) {
            let value = margin["value"].as_f64().unwrap_or(0.8) / factor;
            if value == 0.8 && margin["unit"] == "em" {
                math.shift_remove(key);
            } else {
                margin["value"] = value.into();
            }
        }
    }
}

fn design_caps(v: &mut Value) {
    if v["kind"] == "text" && v["dropCap"].is_object() && v["dropCap"].get("fontSize").is_none() {
        let lines = v["dropCap"]["lines"].as_f64().unwrap_or(2.).round().max(1.);
        let unit = v["fontSize"]["unit"].as_str().unwrap_or("pt");
        if !matches!(unit, "em" | "rem") {
            let size = v["fontSize"]["value"].as_f64().unwrap_or(8.);
            let leading = &v["lineHeight"];
            let (unit, line) = match leading["unit"].as_str() {
                Some("em" | "rem") => (unit, size * leading["value"].as_f64().unwrap_or(1.2)),
                Some(u) => (u, leading["value"].as_f64().unwrap_or(0.)),
                None => (unit, size * leading.as_f64().unwrap_or(1.2)),
            };
            let pixels = lines * line / 0.72;
            if pixels.is_finite() && pixels > 0. {
                let font_size = json!({"unit":unit,"value":pixels});
                v["dropCap"]["fontSize"] = font_size;
            }
        }
    }
    match v {
        Value::Array(values) => values.iter_mut().for_each(design_caps),
        Value::Object(object) => object.values_mut().for_each(design_caps),
        _ => (),
    }
}

fn design(config: &mut Value, version: u64) {
    fn ellipsis(el: &mut Value) {
        if el["kind"] == "text" && el["placement"].is_object() {
            put(el, "overflow", "ellipsis-end");
        }
    }
    if version < 9 {
        each(config, "/paragraphStyles", |style| {
            if style["hangingIndent"]["value"].as_f64().is_some_and(|x| x > 0.) {
                style.as_object_mut().unwrap().shift_remove("firstLineIndent");
            }
        });
    }
    for key in ["/headings/levels", "/headingStyles"] {
        each(config, key, |item| each(item, "/advancedDesign/slot/elements", ellipsis));
    }
    for key in ["/parts/design/elements", "/parts/versoDesign/elements"] {
        each(config, key, ellipsis);
    }
}

fn ragged(config: &Value) -> bool {
    let different = |entry: &Value| entry["textAlign"].as_str().is_some_and(|s| s != "justify");
    different(&config["bodyText"])
        || different(&config["parts"]["bodyStyle"])
        || array(&config["paragraphStyles"]).iter().any(different)
        || array(&config["calloutStyles"]).iter().any(|e| different(&e["body"]))
        || array(&config["headingStyles"]).iter().any(|e| different(&e["bodyStyle"]))
}

fn early(c: &mut Value, v: u64, s: &Signals, styles: bool) {
    if v < 4 && s.math {
        math(c);
    }
    if v < 5 && s.embedded {
        put(c, "layout.inlineResourceGap", "above");
    }
    if v < 6 {
        design_caps(c);
        if s.heading_marks {
            put(c, "headings.inlineMarks", false);
        }
        if s.colon && c["bodyText"]["keepColonWithList"] != false {
            put(c, "bodyText.colonListRoom", "line");
        }
        if s.boxed {
            put(c, "layout.inlineResourceGapInBoxes", false);
        }
        if s.boxes {
            put(c, "layout.boxChildSplitMinLines", 1);
        }
    }
    if v < 7 {
        if s.dashes {
            put(c, "bodyText.breakAfterDashes", false);
        }
        if c["bodyText"]["optimalLineBreaking"] != false && (ragged(c) || ragged(&c["htmlViewer"]["overrides"])) {
            put(c, "bodyText.optimalRagged", false);
        }
    }
    if v < 8 {
        if s.headings && c["headings"]["keepWithNext"] != false && c["bodyText"]["avoidOrphans"] != false {
            put(c, "headings.keepWithNextSplit", "fill");
        }
        if s.paragraphs && styles {
            put(c, "bodyText.paragraphContainerSpacing", "add");
        }
        if s.compounds && c["bodyText"]["optimalLineBreaking"] != false {
            put(c, "bodyText.breakAfterHyphens", false);
        }
    }
    if v < 9 {
        if s.plain_verse {
            put(c, "bodyText.verse.layout", "bayt");
        }
        if s.forced {
            put(c, "bodyText.hardLineBreaks", false);
        }
        if s.code {
            put(c, "codeStyle.blocks", false);
        }
    }
    if v < 10 {
        if s.line_verse || (s.plain_verse && c["bodyText"]["verse"]["layout"] != "bayt") {
            put(c, "bodyText.verse.tighten", false);
        }
        design(c, v);
        if let Some(over) = c.pointer_mut("/htmlViewer/overrides") {
            design(over, v);
        }
    }
    if v < 11 {
        if c["cjk"]["grid"]["enabled"] == true && c["layout"]["writingMode"] != "vertical-rl" {
            put(c, "headings.balancing.enabled", true);
        }
        if s.titles {
            put(c, "cjk.titleMinChars", 1);
        }
        if s.circled {
            put(c, "cjk.circledNumbers", "western");
        }
        if s.cjk || has_string(c, |s| s.chars().any(cjk)) {
            put(c, "cjk.composeDesignText", false);
        }
        if s.embedded {
            put(c, "tableStyle.splitInline", false);
        }
        if s.columns {
            put(c, "layout.flowColumns", false);
        }
        if s.headings
            && array(&c["headings"]["levels"]).iter().chain(array(&c["headingStyles"])).any(|h| h["span"] == "page")
        {
            put(c, "layout.floatsUnderOpener", false);
        }
    }
}

fn twelfth(c: &mut Value, s: &Signals) {
    let grid = c["cjk"]["grid"]["enabled"] == true;
    let default_balance = !grid && c["layout"]["writingMode"] != "vertical-rl";
    if c["headings"]["balancing"]["enabled"].as_bool().unwrap_or(default_balance) {
        let cap = c["headings"]["balancing"]["maxLinesPerHeading"].as_u64().unwrap_or(4);
        if s.headings && cap > 2 {
            put(c, "headings.balancing.maxLinesBeforeLoose", cap);
        }
        if s.floats && c["headings"]["balancing"]["stretchAfterFloats"] != false {
            put(c, "headings.balancing.stretchAfterWideFloats", "always");
        }
        let bal = &c["headings"]["balancing"];
        if s.off_grid && (bal["trailing"] != false || bal["beforeSpan"] != false) {
            put(c, "headings.balancing.trailingStep", "grid");
        }
    }
    let locale = c["locale"].as_str().or_else(|| c["bodyText"]["hyphenation"]["locale"].as_str()).unwrap_or("en");
    let japan = c["cjk"]["region"].as_str().map_or_else(|| locale.starts_with("ja"), |s| s == "japan");
    if s.index {
        put(c, "index.groups.splitMinEntries", 1);
    }
    if grid {
        put(c, "bodyText.avoidWidows", true);
        if japan {
            put(c, "bodyText.avoidOrphans", true);
        }
    }
    if s.notes || c["citations"]["notes"] == "warichu" {
        put(c, "cjk.warichu.minChars", 1);
    }
    if s.cjk && japan {
        put(c, "cjk.latinSpacingEdge", "letters");
    }
    if s.embedded && c["layout"]["layoutType"] == "oneAndHalf" {
        put(c, "layout.inlineCaptionSide", false);
    }
    if s.refs {
        put(c, "crossRefs.breakLabels", false);
    }
    if s.comics {
        put(c, "comics.lettering.strictPlacement", false);
    }
    put(c, "bodyText.scriptContext", false);
}

pub(super) fn apply(c: &mut Value, version: u64, chapters: &[Chapter]) {
    rename(c);
    each(c, "/chapterStyles", |style| {
        if let Some(cfg) = style.get_mut("config") {
            rename(cfg);
        }
    });
    if version >= super::CONFIG_VERSION {
        return;
    }
    let s = Signals::read(chapters, version);
    let styles =
        !array(&c["paragraphStyles"]).is_empty() || !array(&c["htmlViewer"]["overrides"]["paragraphStyles"]).is_empty();
    if version < 12 {
        early(c, version, &s, styles);
        twelfth(c, &s);
    }
    if version < 13 && s.tasks {
        put(c, "unorderedLists.taskBox", "character");
    }
    if version < 14 {
        put(c, "bodyText.shapingLanguage", "host");
    }
    if version < 17 && styles {
        put(c, "bodyText.paragraphStylesInBoxes", "document");
    }
    if version < 18 && (s.marks || has_string(c, |s| s.contains(":mark["))) {
        put(c, "markStyles", json!([{"id":"mark","name":"Mark"}]));
        each(c, "/markStyles", |style| put(style, "borderRadius", json!({"value":0.2,"unit":"em"})));
    }
    if version < 19 {
        put(c, "bodyText.breakAfterSlashes", false);
    }
    if version < 20 && s.scores {
        put(c, "scoreStyle.enabled", false);
    }
    if version < 22 {
        put(c, "htmlViewer.optimalLineBreaking", false);
    }
    if version < 23 && s.gfm {
        put(c, "markdown.compat", "none");
    }
    if version < 24 && s.diagrams {
        put(c, "diagrams.enabled", false);
    }
    if version < 25 && s.diagram_input {
        put(c, "diagrams.inputs", json!(["mermaid"]));
    }
    if version < 26 {
        if s.boxes && c["bodyText"]["indentAfterHeading"] == false {
            put(c, "bodyText.indentFirstInBox", true);
        }
        if s.fpage {
            put(c, "page.pageNumbering.fromArticle", false);
        }
    }
    if version < 27 && s.mathml {
        put(c, "markdown.mathml", false);
    }
    if version < 28 && (s.diagrams || s.diagram_input) && c["diagrams"]["enabled"] != false {
        put(c, "diagrams.print.thickenStrokes", false);
    }
    if version < 29 {
        if s.spaces && c["markdown"]["compat"] != "none" {
            put(c, "markdown.trailingSpaceBreaks", false);
        }
        if s.code && c["codeStyle"]["blocks"] != false {
            put(c, "codeStyle.lineNumberColor", json!({"hex":"#8a8a8a","model":"hex"}));
        }
    }
}
