//! Settings a book writes that no part of the engine can use as they
//! stand: an unknown word in a closed list, a number outside its range, a
//! list written as an object. Each notice names the value in effect.
//!
//! The check reads the authored settings alone. It resolves no style and
//! loads no font, so it can run before a book is composed.
mod choices;
mod conformance;
mod cover;
mod design;
mod exercises;
mod production;
mod versions;

pub(crate) use design::fence_attributes;

use super::closest;
use crate::composed::string;
use serde_json::{Map, Value};
use std::fmt;

/// A setting that is not used as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingNotice {
    /// Stable name of the rule, such as `unknownConfigValue`.
    pub kind: &'static str,
    /// Where the setting is: a dotted path with bracketed indices.
    pub path: String,
    /// What the settings say.
    pub value: String,
    /// The value in effect, empty when the setting is left out.
    pub used: String,
    /// A close spelling among the known words.
    pub suggestion: Option<String>,
    /// The figure whose anchor has the setting.
    pub resource: Option<String>,
}

impl SettingNotice {
    pub(crate) fn new(
        kind: &'static str,
        path: impl Into<String>,
        value: impl Into<String>,
        used: impl Into<String>,
    ) -> Self {
        Self { kind, path: path.into(), value: value.into(), used: used.into(), suggestion: None, resource: None }
    }

    /// The record hosts exchange. Native callers read the fields.
    pub fn exchange(&self) -> Value {
        let mut record = serde_json::json!({
            "kind": self.kind, "path": self.path, "value": self.value, "used": self.used,
        });
        if let Some(word) = &self.suggestion {
            record["suggestion"] = Value::from(word.as_str());
        }
        if let Some(id) = &self.resource {
            record["resourceId"] = Value::from(id.as_str());
        }
        record
    }
}

impl From<&crate::composed::Issue> for SettingNotice {
    fn from(issue: &crate::composed::Issue) -> Self {
        let mut notice = Self::new(issue.kind, issue.path.as_str(), issue.value.as_str(), issue.used.as_str());
        notice.suggestion.clone_from(&issue.suggestion);
        notice.resource.clone_from(&issue.resource_id);
        notice
    }
}

impl From<&super::UnknownKey> for SettingNotice {
    fn from(key: &super::UnknownKey) -> Self {
        let mut notice = Self::new("unknownConfigKey", key.path.as_str(), key.key.as_str(), "");
        notice.suggestion.clone_from(&key.suggestion);
        notice
    }
}

impl fmt::Display for SettingNotice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: \"{}\" is not used", self.path, self.value)?;
        if !self.used.is_empty() {
            write!(f, " — {} applies", self.used)?;
        }
        if let Some(word) = &self.suggestion {
            write!(f, " (did you mean \"{word}\"?)")?;
        }
        Ok(())
    }
}

/// Review every setting outside a chapter's composition: names, words of
/// closed lists, numbers and shapes, in the order of the public checker.
///
/// Settings that need a resolved page (the share of a side column) are
/// reported by the composed document.
///
/// ```
/// use postext_engine::config::setting_notices;
/// let config = serde_json::json!({"lineNumbers":{"restart":"pages"}});
/// let notice = &setting_notices(&config)[0];
/// assert_eq!(notice.path, "lineNumbers.restart");
/// assert_eq!((notice.used.as_str(), notice.suggestion.as_deref()), ("poem", Some("page")));
/// ```
pub fn setting_notices(settings: &Value) -> Vec<SettingNotice> {
    let mut list = Review(Vec::new());
    list.shapes(settings, "");
    list.shapes(&settings["htmlViewer"]["overrides"], "htmlViewer.overrides.");
    list.values(settings, "", "");
    list.columns(settings);
    list.0.extend(super::unknown_keys(settings).iter().map(SettingNotice::from));
    list.choices(settings);
    list.boxes(settings);
    list.designs(settings);
    list.exercises(settings);
    list.chapter_styles(settings);
    list.die_cuts(settings);
    list.production(settings);
    list.cover(settings);
    list.versions(settings);
    list.conformance(settings);
    list.0
}

struct Review(Vec<SettingNotice>);

/// Shapes a die-cut can take.
const SHAPES: &str = "rect roundRect circle ellipse path";

/// The words of a list written as one string.
fn words(list: &str) -> impl Iterator<Item = &str> + Clone {
    list.split_ascii_whitespace()
}

fn items(node: &Value) -> impl Iterator<Item = (usize, &Value)> {
    node.as_array().into_iter().flatten().enumerate()
}

fn fields(node: &Value) -> impl Iterator<Item = (&String, &Value)> {
    node.as_object().into_iter().flat_map(Map::iter)
}

/// How a report quotes a value: text as written, a list or object as JSON.
fn quoted(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}

/// A number held between zero and one, as a report writes it.
fn share(value: f64) -> String {
    value.clamp(0., 1.).to_string()
}

impl Review {
    fn bad(&mut self, path: impl Into<String>, value: impl Into<String>, used: &str) {
        self.0.push(SettingNotice::new("unknownConfigValue", path, value, used));
    }

    /// Check a word against a closed list and offer the closest one.
    fn choice(&mut self, value: Option<&Value>, path: impl Into<String>, known: &str, used: &str) {
        self.word(value, path, known, used, true);
    }

    /// The same check for the settings whose reports carry no suggestion.
    fn plain(&mut self, value: Option<&Value>, path: impl Into<String>, known: &str, used: &str) {
        self.word(value, path, known, used, false);
    }

    fn word(&mut self, value: Option<&Value>, path: impl Into<String>, known: &str, used: &str, hint: bool) {
        let Some(value) = value else { return };
        if value.as_str().is_some_and(|v| words(known).any(|w| w == v)) {
            return;
        }
        let written = string(value);
        let suggestion = if hint { closest(&written, words(known)) } else { None };
        self.bad(path, written, used);
        if let Some(last) = self.0.last_mut() {
            last.suggestion = suggestion;
        }
    }

    fn keys(&mut self, node: &Value, path: &str, known: &str) {
        for (key, _) in fields(node).filter(|(key, _)| !words(known).any(|w| w == key.as_str())) {
            let mut notice = SettingNotice::new("unknownConfigKey", format!("{path}.{key}"), key.as_str(), "");
            notice.suggestion = closest(key, words(known));
            self.0.push(notice);
        }
    }

    /// Collections given as something other than a list.
    fn shapes(&mut self, settings: &Value, prefix: &str) {
        const LISTS: &str = "tableStyles scoreStyles diagramThemes paragraphStyles calloutStyles exerciseStyles \
            chipStyles characterStyles markStyles headingStyles pageTemplates chapterStyles labelStyles frameLooks \
            colorPalette customFonts fontVariations resourceTypes";
        const NESTED: &str = "diagrams.inputs diagrams.classes headings.levels toc.levels unorderedLists.levels \
            orderedLists.levels comics.panelStyles comics.balloonStyles comics.cast";
        let mut check = |path: String, value: Option<&Value>| {
            let found = match value {
                None | Some(Value::Array(_)) => return,
                Some(Value::Null) => "null",
                Some(Value::Bool(_)) => "boolean",
                Some(Value::Number(_)) => "number",
                Some(Value::String(_)) => "string",
                Some(Value::Object(_)) => "object",
            };
            self.0.push(SettingNotice::new("configTypeMismatch", path, found, "array"));
        };
        for name in words(LISTS) {
            check(format!("{prefix}{name}"), settings.get(name));
        }
        for path in words(NESTED) {
            let (section, name) = path.split_once('.').unwrap_or((path, ""));
            check(format!("{prefix}{path}"), settings[section].get(name));
        }
        for (i, theme) in items(&settings["diagramThemes"]) {
            check(format!("{prefix}diagramThemes[{i}].classes"), theme.get("classes"));
        }
    }

    /// Number formats no counter knows and font stacks, anywhere.
    fn values(&mut self, node: &Value, path: &str, parent: &str) {
        for (i, item) in items(node) {
            self.values(item, &format!("{path}[{i}]"), parent);
        }
        for (key, value) in fields(node) {
            let at = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
            let Some(text) = value.as_str() else {
                self.values(value, &at, key);
                continue;
            };
            let fallback = match key.as_str() {
                "numberFormat" => Some("arabic"),
                "counterFormat" => Some("decimal"),
                "format" if parent == "pageNumbering" || parent == "lineNumbers" => Some("decimal"),
                _ => None,
            };
            let symbols = key == "numberFormat"
                && parent == "footnotes"
                && matches!(text.trim().to_lowercase().as_str(), "*" | "symbols");
            if let Some(used) = fallback
                && !symbols
                && crate::numerals::parse_number_format(text, "").is_none()
            {
                self.0.push(SettingNotice::new("unknownNumberFormat", at, text, used));
            } else if (key == "fontFamily" || key.ends_with("FontFamily"))
                && let Some(family) = first_family(text)
            {
                self.0.push(SettingNotice::new("fontFamilyStack", at, text, family));
            }
        }
    }

    fn columns(&mut self, settings: &Value) {
        let mut check = |layout: &Value, path: String| {
            let Some(value) = layout.get("columnCount").filter(|_| layout["layoutType"] == "multiple") else { return };
            let used = crate::style::column_count(value);
            if value.as_f64() != Some(used as f64) {
                self.0.push(SettingNotice::new("columnCountClamped", path, string(value), used.to_string()));
            }
        };
        check(&settings["layout"], "layout.columnCount".into());
        for (i, style) in items(&settings["headingStyles"]) {
            check(&style["layout"], format!("headingStyles[{i}].layout.columnCount"));
        }
    }

    /// Settings a chapter style names that stay the book's.
    fn chapter_styles(&mut self, settings: &Value) {
        const BOOK: &str = "locale direction numerals customFonts symbolFont resourceTypes numbering print \
            pdfGeneration epubGeneration braille htmlViewer canvasViewer folio production cover dieCuts debug checks \
            contrast chapterStyles composedViewerLeaf markdown conditions variables glossary";
        const PAGE: &str = "sizePreset width height dpi cutLines binding";
        for (i, style) in items(&settings["chapterStyles"]) {
            let own = &style["config"];
            let book = words(BOOK).filter(|key| own.get(key).is_some()).map(str::to_owned);
            let page = words(PAGE).filter(|key| own["page"].get(key).is_some()).map(|key| format!("page.{key}"));
            for key in book.chain(page) {
                let path = format!("chapterStyles[{i}].config.{key}");
                self.0.push(SettingNotice::new("chapterStyleBookSetting", path, key, ""));
            }
        }
    }

    fn die_cuts(&mut self, settings: &Value) {
        let cuts = &settings["dieCuts"];
        if !cuts.is_object() {
            return;
        }
        self.keys(cuts, "dieCuts", "shapes pages corners outline");
        let mut ids = Vec::new();
        for (i, shape) in items(&cuts["shapes"]) {
            let path = format!("dieCuts.shapes[{i}]");
            self.keys(shape, &path, "id name shape x y width height radius d viewBox leaves wrap");
            let id = shape["id"].as_str().map(str::trim).filter(|id| !id.is_empty());
            let length = |key: &str| shape[key]["value"].as_f64().is_some() && shape[key]["unit"].is_string();
            let data = shape["d"].as_str().map(str::trim).filter(|d| !d.is_empty());
            let drawn = shape["shape"].as_str().is_some_and(|s| words(SHAPES).any(|w| w == s))
                && ["x", "y", "width", "height"].into_iter().all(length)
                && (shape["shape"] != "path" || data.is_some());
            let Some(id) = id.filter(|_| drawn) else {
                self.bad(path, shape.get("id").map(string).unwrap_or_default(), "");
                continue;
            };
            ids.push(id);
            if let Some(d) = data.filter(|d| shape["shape"] == "path" && design::path_fails(d)) {
                self.bad(format!("{path}.d"), head(d, 40), "box");
            }
        }
        for (i, page) in items(&cuts["pages"]).filter(|(_, page)| page.is_object()) {
            if let Some(die) = page["die"].as_str().filter(|die| !ids.contains(&die.trim())) {
                self.bad(format!("dieCuts.pages[{i}].die"), die, "");
                if let Some(last) = self.0.last_mut() {
                    last.suggestion = closest(die.trim(), &ids);
                }
            }
            if !page["pages"].as_str().is_some_and(names_a_page) {
                let written = page.get("pages").filter(|v| !v.is_null()).map(string).unwrap_or_default();
                self.bad(format!("dieCuts.pages[{i}].pages"), written, "");
            }
        }
        if let Some(d) = cuts["outline"]["d"].as_str().filter(|d| !d.trim().is_empty() && design::path_fails(d.trim()))
        {
            self.bad("dieCuts.outline.d", head(d, 40), "");
        }
    }
}

/// Whether a list such as `3, 5-8` names at least one page.
fn names_a_page(list: &str) -> bool {
    list.split(',').any(|part| {
        let number = |s: &str| {
            let s = s.trim();
            (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.bytes().any(|b| b != b'0'))
        };
        match part.split_once('-') {
            None => number(part) == Some(true),
            Some((from, to)) => number(from).zip(number(to)).is_some_and(|(from, to)| from || to),
        }
    })
}

/// The start of a long value.
fn head(text: &str, count: usize) -> String {
    text.chars().take(count).collect()
}

/// The first name of a CSS font stack. `None` for a single family, whose
/// name may hold a comma inside quotes.
fn first_family(value: &str) -> Option<String> {
    let mut quote = None;
    let mut split = false;
    let parts = value.split(|c: char| {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == ',' => {
                split = true;
                return true;
            }
            None => {}
        }
        false
    });
    let first = parts
        .map(|part| {
            let part = part.trim();
            ['"', '\'']
                .into_iter()
                .find_map(|q| part.strip_prefix(q)?.strip_suffix(q))
                .map_or(part, str::trim)
                .to_owned()
        })
        .fold(None, |found: Option<String>, name| found.or_else(|| (!name.is_empty()).then_some(name)));
    first.filter(|_| split)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_stack_is_cut_to_its_first_family() {
        assert_eq!(first_family("'EB Garamond', Georgia, serif").as_deref(), Some("EB Garamond"));
        assert_eq!(first_family(", Georgia").as_deref(), Some("Georgia"));
        assert_eq!(first_family("'Smith, Regular'"), None);
        assert_eq!(first_family("Lora"), None);
    }

    #[test]
    fn page_lists_need_a_page() {
        assert!(names_a_page("x, 3 - 5"));
        assert!(!names_a_page("0"));
        assert!(!names_a_page("a-b"));
    }

    /// Settings with faults and the reports of 1.x, see
    /// `migration/config/notice-cases.ts`.
    #[test]
    fn versions_editions_covers_and_conformance_are_told_as_in_1_x() {
        let stored: Value =
            serde_json::from_str(include_str!("../../../../../migration/config/notice-cases.json")).unwrap();
        let mut wrong = Vec::new();
        for (i, case) in stored.as_array().unwrap().iter().enumerate() {
            let mut list = Review(Vec::new());
            list.production(&case["config"]);
            list.cover(&case["config"]);
            list.versions(&case["config"]);
            // 1.x takes an unknown standard for PDF/X here, and here it is none.
            let mut own = case["config"].clone();
            if own["print"]["standard"] == "x4" {
                own["print"]["standard"] = json!("pdfx4");
            }
            list.conformance(&own);
            let found: Vec<_> = list.0.iter().map(SettingNotice::exchange).collect();
            let mut expected = case["notices"].as_array().unwrap().clone();
            for notice in &mut expected {
                notice["value"] = string(&notice["value"]).into();
            }
            if found != expected {
                if wrong.len() < 9 {
                    let odd = found.iter().zip(&expected).position(|(a, b)| a != b);
                    let odd = odd.unwrap_or(found.len().min(expected.len()));
                    println!("{}\n{:?}\n{:?}\n", case["config"], expected.get(odd), found.get(odd));
                }
                wrong.push(i);
            }
        }
        assert!(wrong.is_empty(), "{} cases differ: {wrong:?}", wrong.len());
    }

    #[test]
    fn notices_name_the_value_in_effect() {
        let found = |config| {
            setting_notices(&config).into_iter().map(|n| (n.kind, n.path, n.value, n.used)).collect::<Vec<_>>()
        };
        let one = |kind, path: &str, value: &str, used: &str| vec![(kind, path.into(), value.into(), used.into())];
        assert_eq!(
            found(json!({"layout":{"layoutType":"multiple","columnCount":12}})),
            one("columnCountClamped", "layout.columnCount", "12", "8")
        );
        assert_eq!(
            found(json!({"lineNumbers":{"format":"roman"}})),
            one("unknownNumberFormat", "lineNumbers.format", "roman", "decimal")
        );
        assert_eq!(found(json!({"footnotes":{"numberFormat":"Symbols"}})), []);
        assert_eq!(found(json!({"calloutStyles":{}})), one("configTypeMismatch", "calloutStyles", "object", "array"));
        assert_eq!(
            found(json!({"chapterStyles":[{"id":"a","config":{"page":{"width":{"value":1,"unit":"cm"}}}}]})),
            one("chapterStyleBookSetting", "chapterStyles[0].config.page.width", "page.width", "")
        );
        assert_eq!(
            found(json!({"calloutStyles":[{"id":"a","label":{"joined":true,"offset":{"value":3,"unit":"pt"}}}]})),
            one("unknownConfigValue", "calloutStyles[0].label.offset", "3", "0")
        );
        assert_eq!(
            found(json!({"header":{"elements":[{"kind":"path","d":"nonsense"},{"kind":"box","opacity":1.7}]}})),
            [
                one("unknownConfigValue", "header.elements[0].d", "nonsense", ""),
                one("unknownConfigValue", "header.elements[1].opacity", "1.7", "1"),
            ]
            .concat()
        );
        assert_eq!(
            found(json!({"exercises":{"edition":"pupil"}})),
            one("unknownConfigValue", "exercises.edition", "pupil", "student")
        );
    }
}
