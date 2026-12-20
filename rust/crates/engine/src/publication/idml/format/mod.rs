//! Resolve effective paragraph and character properties without materializing
//! a copy of the merged XML for each run. See [StyleResolver].
mod character;
mod model;
mod paragraph;
pub use super::resources::StyleResolver;
use super::{
    design::{plain, reference},
    resources::Properties,
    xml::Element,
};
pub use model::*;

/// An effective view of the contributing style and range values.
/// Every value borrows its original or computed definition.
#[derive(Clone, Copy, Debug)]
pub struct Cascade<'a> {
    layers: [Option<&'a Properties>; 4],
}
impl<'a> Cascade<'a> {
    pub(super) fn new(layers: [Option<&'a Properties>; 4]) -> Self {
        Self { layers }
    }
    /// Interpret a single property set without applying any styles.
    pub fn direct(props: &'a Properties) -> Self {
        Self::new([Some(props), None, None, None])
    }
    /// Most specific authored or inherited attribute, including the range
    /// control attributes themselves.
    pub fn attr(self, key: &str) -> Option<&'a str> {
        self.layers.into_iter().rev().flatten().find_map(|p| p.attrs.get(key).map(String::as_str))
    }
    /// Most specific property subtree for this name.
    pub fn property(self, key: &str) -> Option<&'a Element> {
        self.layers.into_iter().rev().flatten().find_map(|p| p.properties.get(key))
    }
    /// Materialize an independent property set for editing. The properties
    /// that selected the two styles and the conditions stay on the ranges.
    pub fn merged(self) -> Properties {
        let mut result = Properties::default();
        for (i, p) in self.layers.into_iter().enumerate() {
            let Some(p) = p else { continue };
            for (key, value) in &p.attrs {
                if i % 2 == 1
                    && matches!(key.as_str(), "AppliedParagraphStyle" | "AppliedCharacterStyle" | "AppliedConditions")
                {
                    continue;
                }
                result.attrs.insert(key.clone(), value.clone());
            }
            result.properties.extend(p.properties.clone());
        }
        result
    }
    fn text(self, key: &str) -> Option<String> {
        self.property(key).map(|p| p.text().trim().to_owned()).filter(|s| !s.is_empty())
    }
    fn property_ref(self, key: &str) -> Option<String> {
        self.text(key).filter(|s| reference(s).is_some())
    }
    fn named(self, key: &str) -> Option<String> {
        self.attr(key).and_then(reference).map(String::from).or_else(|| self.property_ref(key))
    }
    fn number(self, key: &str) -> Option<f64> {
        let s = self.nonempty(key)?.trim();
        if s.is_empty() { Some(0.) } else { s.parse::<f64>().ok().filter(|n| n.is_finite()) }
    }
    fn nonempty(self, key: &str) -> Option<&'a str> {
        self.attr(key).filter(|s| !s.is_empty())
    }
    fn flag(self, key: &str) -> bool {
        self.attr(key) == Some("true")
    }
    fn tint(self, key: &str) -> Option<f64> {
        self.number(key).filter(|n| *n >= 0.)
    }
}
