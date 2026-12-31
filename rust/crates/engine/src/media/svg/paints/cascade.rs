//! Resolve the two paints a data-spot applies to with the same selector
//! engine as usvg. An unpainted contour must stay hollow on every plate.
use super::{Ink, Replace, paint};
use roxmltree::{Document, Node};
use simplecss::{AttributeOperator, DeclarationTokenizer, Element, PseudoClass, StyleSheet};
use std::fmt::Write;

struct Shape<'a, 'i>(Node<'a, 'i>);

impl Element for Shape<'_, '_> {
    fn parent_element(&self) -> Option<Self> {
        self.0.parent_element().map(Self)
    }
    fn prev_sibling_element(&self) -> Option<Self> {
        self.0.prev_sibling_element().map(Self)
    }
    fn has_local_name(&self, name: &str) -> bool {
        self.0.tag_name().name() == name
    }
    fn attribute_matches(&self, name: &str, test: AttributeOperator) -> bool {
        self.0.attribute(name).is_some_and(|s| test.matches(s))
    }
    fn pseudo_class_matches(&self, class: PseudoClass) -> bool {
        matches!(class, PseudoClass::FirstChild) && self.0.prev_sibling_element().is_none()
    }
}

pub(super) struct Cascade<'a> {
    rules: StyleSheet<'a>,
    pub(super) important: bool,
}

impl<'a> Cascade<'a> {
    pub(super) fn new(doc: &'a Document<'_>) -> Self {
        let mut rules = StyleSheet::new();
        for n in doc.descendants().filter(|n| n.has_tag_name("style")) {
            if n.attribute("type").is_none_or(|t| t == "text/css")
                && let Some(css) = n.text()
            {
                rules.parse_more(css);
            }
        }
        let important = rules
            .rules
            .iter()
            .flat_map(|r| &r.declarations)
            .any(|d| d.important && matches!(d.name, "fill" | "stroke"));
        Self { rules, important }
    }

    /// Return the winning local value and whether a sheet marks it important.
    /// usvg resolves presentation attributes before rules, then inline styles.
    fn local(&self, node: Node<'a, '_>, key: &str) -> (Option<&'a str>, bool) {
        let mut value = node.attribute(key);
        for rule in &self.rules.rules {
            if !rule.selector.matches(&Shape(node)) {
                continue;
            }
            for d in &rule.declarations {
                if d.name == key {
                    value = Some(d.value);
                    if d.important {
                        return (value, true);
                    }
                }
            }
        }
        for d in DeclarationTokenizer::from(node.attribute("style").unwrap_or_default()) {
            if d.name == key {
                value = Some(d.value);
                if d.important {
                    break;
                }
            }
        }
        (value, false)
    }

    /// On the private copy, promote important stylesheet paints to the
    /// start of the inline style. This keeps the winning declaration even
    /// for unmarked shapes sharing a rule with a marked one.
    pub(super) fn inline(&self, node: Node<'a, '_>, ink: Option<Ink<'_>>, replace: &mut Replace<'_>) -> String {
        let mut prefix = String::new();
        if ink.is_none() && !self.important {
            return prefix;
        }
        for (key, default) in [("fill", "black"), ("stroke", "none")] {
            let (own, important) = self.local(node, key);
            if ink.is_none() && !important {
                continue;
            }
            let mut raw = own.unwrap_or("inherit");
            if raw == "inherit" && ink.is_some() {
                raw = node
                    .ancestors()
                    .skip(1)
                    .filter(|n| n.is_element())
                    .filter_map(|n| self.local(n, key).0)
                    .find(|&v| v != "inherit")
                    .unwrap_or(default);
            }
            let new = paint(raw, ink, replace);
            if new.is_some() || important {
                let value = new.as_deref().unwrap_or(raw);
                let _ = write!(prefix, "{key}:{value} !important;");
            }
        }
        prefix
    }
}
