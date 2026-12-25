//! Review original settings in memory before stripping defaults, resolving
//! styles or loading any fonts. Paths follow the 1.x configuration checker.
//! The ordered vocabulary also drives the TypeScript compatibility tables.
mod content;
pub(crate) use content::ContentReview;
pub use content::{ContentInConfig, ContentRule, DesignTextVerdict, content_in_config, design_text_literal};
mod effective;
pub use effective::effective;
mod notices;
pub(crate) use notices::fence_attributes;
pub use notices::{SettingNotice, setting_notices};
mod schema;
pub use schema::{schema, section_schema, sections};
mod styles;
mod suggestion;
mod vocabulary;
use serde_json::Value;
use std::fmt;
pub(crate) use suggestion::closest;
use vocabulary::*;

/// An unrecognized setting, with an optional replacement in its owning
/// section. A suggestion can name a different level, such as `font.family`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownKey {
    /// A dotted path with bracketed indices, or a JSON pointer for a
    /// template, frame or label style. This is a display path.
    pub path: String,
    /// Original property name, even if it contains dots or slashes.
    pub key: String,
    /// A curated hint or the first closest spelling in declaration order.
    pub suggestion: Option<String>,
}

impl fmt::Display for UnknownKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: unknown setting \"{}\" — ignored", self.path, self.key)?;
        if let Some(key) = &self.suggestion {
            write!(f, " (did you mean \"{key}\"?)")?;
        }
        Ok(())
    }
}

/// Review configuration keys in public warning order. This inspects the
/// root and HTML overrides, the page, layout, body, Markdown, mathematics,
/// footnote, link, table, caption and diagram sections, heading and
/// paragraph styles, tabs and drop caps, canvas viewer, check options,
/// line numbers, code and comic settings, along with the template
/// fields covered by the native design checker. Dictionaries of user names
/// stay open. This is a key check, independent of value and print checks.
///
/// ```
#[doc = concat!(" use ", module_path!(), "::unknown_keys;")]
/// let config = serde_json::json!({"bodyText":{"fontSzie":12}});
/// let issues = unknown_keys(&config);
/// assert_eq!(issues[0].path, "bodyText.fontSzie");
/// assert_eq!(issues[0].suggestion.as_deref(), Some("fontSize"));
/// ```
pub fn unknown_keys(settings: &Value) -> Vec<UnknownKey> {
    let mut list = Review::default();
    let overrides = &settings["htmlViewer"]["overrides"];
    list.styles(settings, "");
    if overrides.is_object() {
        list.styles(overrides, "htmlViewer.overrides.");
    }
    for (node, path) in [(settings, ""), (overrides, "htmlViewer.overrides")] {
        if node.is_object() {
            list.check(node, path, CONFIG_KEYS, TOP_LEVEL_HINTS);
        }
    }
    list.tabs(settings);
    list.initials(settings, "");
    if overrides.is_object() {
        list.initials(overrides, "htmlViewer.overrides.");
    }
    list.extras(settings);
    for (node, prefix) in [(settings, ""), (overrides, "htmlViewer.overrides.")] {
        if node.is_object() {
            list.sections(node, prefix);
        }
    }
    for (node, prefix) in [(settings, ""), (overrides, "/htmlViewer/overrides")] {
        if node.get("pageTemplates").is_some() || node.get("labelStyles").is_some() || node.get("frameLooks").is_some()
        {
            list.0.extend(crate::composed::authored_keys(node).map(|issue| UnknownKey {
                path: format!("{prefix}{}", issue.path),
                key: issue.value,
                suggestion: issue.suggestion,
            }));
        }
    }
    list.0
}

#[derive(Default)]
struct Review(Vec<UnknownKey>);
type Hints = &'static [(&'static str, &'static str)];

impl Review {
    fn check(&mut self, node: &Value, path: &str, names: Names, hints: Hints) {
        let Some(fields) = node.as_object() else { return };
        let allowed = || names.iter().filter(|n| path != "htmlViewer.overrides" || *n != "htmlViewer");
        for key in fields.keys() {
            if path.is_empty() && key == "$schema" || allowed().any(|name| name == key) {
                continue;
            }
            let suggestion = hints
                .iter()
                .find(|(from, _)| *from == key)
                .map(|&(_, to)| to.to_owned())
                .or_else(|| closest(key, allowed()));
            self.0.push(UnknownKey {
                path: if path.is_empty() { key.clone() } else { format!("{path}.{key}") },
                key: key.clone(),
                suggestion,
            });
        }
    }
    fn parts(&mut self, node: &Value, prefix: &str, groups: &[(&str, Names)]) {
        for &(name, keys) in groups {
            if let Some(part) = node.get(name).filter(|v| v.is_object()) {
                self.check(part, &format!("{prefix}{name}"), keys, &[]);
            }
        }
    }
    fn sections(&mut self, c: &Value, prefix: &str) {
        if c["diagrams"].is_object() {
            self.diagram(&c["diagrams"], &format!("{prefix}diagrams"), false);
        }
        if let Some(themes) = c["diagramThemes"].as_array() {
            for (i, t) in themes.iter().enumerate() {
                self.diagram(t, &format!("{prefix}diagramThemes[{i}]"), true);
            }
        }
        self.parts(
            c,
            prefix,
            &[
                ("page", PAGE_KEYS),
                ("layout", LAYOUT_KEYS),
                ("bodyText", BODY_TEXT_KEYS),
                ("markdown", MARKDOWN_KEYS),
                ("math", MATH_KEYS),
                ("footnotes", FOOTNOTES_KEYS),
                ("links", LINKS_KEYS),
                ("tableStyle", TABLE_STYLE_KEYS),
                ("captionStyle", CAPTION_STYLE_KEYS),
            ],
        );
    }
    fn layer(&mut self, node: &Value, path: &str, keys: Names) {
        self.check(node, path, keys, LAYER_HINTS);
        self.parts(
            node,
            &format!("{path}."),
            &[
                ("font", DIAGRAM_FONT_KEYS),
                ("node", DIAGRAM_NODE_KEYS),
                ("edge", DIAGRAM_EDGE_KEYS),
                ("group", DIAGRAM_GROUP_KEYS),
                ("note", DIAGRAM_NOTE_KEYS),
                ("spacing", DIAGRAM_SPACING_KEYS),
            ],
        );
    }
    fn diagram(&mut self, node: &Value, path: &str, theme: bool) {
        if !node.is_object() {
            return;
        }
        self.layer(node, path, if theme { DIAGRAM_THEME_KEYS } else { DIAGRAMS_KEYS });
        let (part, known) = if theme { ("grid", DIAGRAM_GRID_KEYS) } else { ("print", DIAGRAM_PRINT_KEYS) };
        if let Some(child) = node.get(part) {
            self.check(child, &format!("{path}.{part}"), known, &[]);
        }
        if let Some(classes) = node["classes"].as_array() {
            for (i, c) in classes.iter().enumerate() {
                let at = format!("{path}.classes[{i}]");
                self.check(c, &at, DIAGRAM_CLASS_KEYS, CLASS_HINTS);
                self.parts(
                    c,
                    &format!("{at}."),
                    &[("node", DIAGRAM_CLASS_NODE_KEYS), ("edge", DIAGRAM_CLASS_EDGE_KEYS)],
                );
            }
        }
        if let Some(types) = node["types"].as_object() {
            self.check(&node["types"], &format!("{path}.types"), DIAGRAM_TYPE_KEYS, &[]);
            for (name, t) in types {
                if DIAGRAM_TYPE_KEYS.iter().any(|k| k == name) {
                    self.layer(t, &format!("{path}.types.{name}"), LAYER_KEYS);
                }
            }
        }
    }
}
