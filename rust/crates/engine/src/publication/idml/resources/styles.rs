use super::super::design::plain;
use super::{Element, NestedKind, NestedStyle, Properties, Style, StyleKind, Styles, Warning};
use indexmap::IndexMap;
use std::collections::HashSet;

fn kind(tag: &str) -> Option<StyleKind> {
    match tag {
        "ParagraphStyle" => Some(StyleKind::Paragraph),
        "CharacterStyle" => Some(StyleKind::Character),
        "ObjectStyle" => Some(StyleKind::Object),
        "TableStyle" => Some(StyleKind::Table),
        "CellStyle" => Some(StyleKind::Cell),
        _ => None,
    }
}
fn group(tag: &str) -> bool {
    tag.strip_suffix("Group").and_then(|s| kind(s.strip_prefix("Root").unwrap_or(s))).is_some()
}
fn nested(el: &Element) -> Option<Vec<NestedStyle>> {
    let mut rules = Vec::new();
    for (field, kind) in [
        ("AllNestedStyles", NestedKind::Nested),
        ("AllLineStyles", NestedKind::Line),
        ("AllGREPStyles", NestedKind::Grep),
    ] {
        let Some(list) = el.property(field) else { continue };
        for r in list.named("ListItem") {
            let text = |key| r.child(key).map(Element::text);
            let number = |key| {
                text(key).and_then(|s| {
                    if s.trim().is_empty() { Some(0.) } else { s.trim().parse::<f64>().ok().filter(|n| n.is_finite()) }
                })
            };
            let mut item = NestedStyle {
                kind,
                character_style: text("AppliedCharacterStyle").unwrap_or_default(),
                ..NestedStyle::default()
            };
            match kind {
                NestedKind::Nested => {
                    item.delimiter = text("Delimiter");
                    item.repetition = number("Repetition");
                    item.inclusive = Some(text("Inclusive").as_deref() == Some("true"));
                }
                NestedKind::Line => item.repetition = number("LineCount"),
                NestedKind::Grep => item.expression = text("GrepExpression"),
            }
            rules.push(item)
        }
    }
    (!rules.is_empty()).then_some(rules)
}

impl Style {
    fn read(el: &Element, kind: StyleKind, groups: &[String]) -> Self {
        let mut props = Properties::from_element(el);
        if kind == StyleKind::Object
            && let Some(frame) = el.child("TextFramePreference")
        {
            props.properties.insert("TextFramePreference".into(), frame.clone());
        }
        let id = el.string("Self");
        let full = el.plain("Name");
        let root = (full.starts_with("[No ") || full.starts_with("[None]")) && id.contains("/$ID/");
        let name = if groups.is_empty() {
            full
        } else {
            full.strip_prefix(&format!("{}:", groups.join(":"))).unwrap_or(&full).to_owned()
        };
        let based_on = el.property("BasedOn").and_then(|p| {
            let value = p.text();
            if value.is_empty() || value == "n" {
                return None;
            }
            let prefix = format!("{}/", el.local());
            let key =
                if p.attr("type") == Some("object") || value.starts_with(&prefix) { value } else { prefix + &value };
            (key != id).then_some(key)
        });
        Self {
            kind,
            id,
            name,
            groups: groups.to_vec(),
            root,
            based_on,
            props,
            nested: if kind == StyleKind::Paragraph { nested(el) } else { None },
        }
    }
    fn join(&self, separator: &str) -> String {
        self.groups.iter().chain(std::iter::once(&self.name)).map(String::as_str).collect::<Vec<_>>().join(separator)
    }
    /// Human-readable group path with slash separators.
    pub fn path(&self) -> String {
        self.join("/")
    }
}

fn resolve_parents(styles: &mut IndexMap<String, Style>) {
    let mut by_name = None;
    // Keep an immutable view of all IDs until the resolution pass finishes.
    let mut patches = Vec::new();
    for (index, style) in styles.values().enumerate() {
        let Some(parent) = style.based_on.as_deref().filter(|s| !styles.contains_key(*s)) else { continue };
        let at = parent.find('/').map_or(0, |i| i + 1);
        let (prefix, bare) = parent.split_at(at);
        let escaped = format!("{prefix}{}", bare.replace('%', "%25").replace(':', "%3a"));
        let target = if styles.contains_key(&escaped) {
            Some(escaped)
        } else {
            let aliases = by_name.get_or_insert_with(|| {
                styles.values().map(|s| (s.join(":"), s.id.as_str())).collect::<IndexMap<_, _>>()
            });
            aliases.get(plain(bare)).filter(|&&key| key != style.id).map(|&key| key.to_owned())
        };
        patches.push((index, target));
    }
    for (i, key) in patches {
        styles[i].based_on = key;
    }
}

impl Styles {
    /// Return all definitions of one family in source order.
    pub fn family(&self, kind: StyleKind) -> &IndexMap<String, Style> {
        match kind {
            StyleKind::Paragraph => &self.paragraph,
            StyleKind::Character => &self.character,
            StyleKind::Object => &self.object,
            StyleKind::Table => &self.table,
            StyleKind::Cell => &self.cell,
        }
    }
    fn family_mut(&mut self, kind: StyleKind) -> &mut IndexMap<String, Style> {
        match kind {
            StyleKind::Paragraph => &mut self.paragraph,
            StyleKind::Character => &mut self.character,
            StyleKind::Object => &mut self.object,
            StyleKind::Table => &mut self.table,
            StyleKind::Cell => &mut self.cell,
        }
    }
    /// Find a definition by its containing groups followed by its own name.
    pub fn by_path(&self, kind: StyleKind, path: &[&str]) -> Option<&Style> {
        let (name, groups) = path.split_last()?;
        self.family(kind).values().find(|s| s.name == *name && s.groups == groups)
    }
    /// Root-first inheritance chain. A cycle ends at its first repeated ID.
    pub fn chain(&self, kind: StyleKind, id: &str) -> Vec<&Style> {
        let map = self.family(kind);
        let mut seen = HashSet::new();
        let mut chain = Vec::new();
        let mut current = map.get(id);
        while let Some(style) = current {
            if !seen.insert(style.id.as_str()) {
                break;
            }
            chain.push(style);
            current = style.based_on.as_ref().and_then(|key| map.get(key));
        }
        chain.reverse();
        chain
    }
    /// Resolve inherited formatting, excluding style identity and authoring
    /// controls. Use the style resolver for repeated requests.
    pub fn compute(&self, kind: StyleKind, id: &str) -> Properties {
        let mut result = Properties::default();
        for style in self.chain(kind, id) {
            result.overlay(&style.props, |key| {
                !matches!(
                    key,
                    "Self"
                        | "Name"
                        | "BasedOn"
                        | "NextStyle"
                        | "KeyboardShortcut"
                        | "ExtendedKeyboardShortcut"
                        | "StyleUniqueId"
                        | "Imported"
                        | "SplitDocument"
                        | "EmitCss"
                        | "IncludeClass"
                        | "EpubAriaRole"
                        | "PreviewColor"
                )
            });
        }
        result
    }

    pub(super) fn read(root: &Element, warnings: &mut Vec<Warning>, part: &str) -> Self {
        let mut styles = Self::default();
        for child in root.elements().filter(|x| group(x.local())) {
            styles.walk(child, &mut Vec::new(), warnings, part);
        }
        for map in
            [&mut styles.paragraph, &mut styles.character, &mut styles.object, &mut styles.table, &mut styles.cell]
        {
            resolve_parents(map)
        }
        styles
    }
    fn walk(&mut self, parent: &Element, groups: &mut Vec<String>, warnings: &mut Vec<Warning>, part: &str) {
        for child in parent.elements() {
            let tag = child.local();
            if let Some(kind) = kind(tag) {
                let Some(key) = child.attr("Self").filter(|s| !s.is_empty()) else { continue };
                let map = self.family_mut(kind);
                if map.contains_key(key) {
                    warnings.push(Warning::duplicate("Style", key, part));
                } else {
                    map.insert(key.into(), Style::read(child, kind, groups));
                }
            } else if group(tag) && !tag.starts_with("Root") {
                groups.push(child.plain("Name"));
                self.walk(child, groups, warnings, part);
                groups.pop();
            }
        }
    }
}
