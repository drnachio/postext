//! Document preferences, graphic resources and authoring styles.
mod graphic;
pub(super) use graphic::label_pairs;
mod model;
mod preferences;
mod preview;
pub use preview::*;
mod styles;
use super::{
    Package, Result, Warning,
    design::Parts,
    format::Cascade,
    story::{Paragraph, Run},
    xml::{Budget, Element},
};
use indexmap::IndexMap;
pub use model::*;
use std::collections::BTreeMap;

impl Properties {
    /// Capture direct values without following style references.
    pub fn from_element(el: &Element) -> Self {
        let properties = el
            .child("Properties")
            .into_iter()
            .flat_map(Element::elements)
            .map(|p| (p.local().to_owned(), p.clone()))
            .collect();
        Self { attrs: el.attrs.clone(), properties }
    }
    pub(in super::super) fn take_range(el: &mut Element) -> Self {
        let attrs = std::mem::take(&mut el.attrs);
        let mut properties = IndexMap::new();
        if let Some(i) =
            el.children.iter().position(|v| matches!(v,super::xml::Node::Element(e) if e.local()=="Properties"))
            && let super::xml::Node::Element(group) = el.children.remove(i)
        {
            for child in group.into_elements() {
                properties.insert(child.local().to_owned(), child);
            }
        }
        Self { attrs, properties }
    }
    pub(in super::super) fn from_owned(mut el: Element, include_frame: bool) -> Self {
        let attrs = std::mem::take(&mut el.attrs);
        let mut group = None;
        let mut frame = None;
        for child in el.into_elements() {
            match child.local() {
                "Properties" if group.is_none() => group = Some(child),
                "TextFramePreference" if include_frame && frame.is_none() => frame = Some(child),
                _ => {}
            }
        }
        let mut properties = IndexMap::new();
        if let Some(group) = group {
            for p in group.into_elements() {
                properties.insert(p.local().to_owned(), p);
            }
        }
        if let Some(frame) = frame {
            properties.insert("TextFramePreference".into(), frame);
        }
        Self { attrs, properties }
    }
    /// Overlay direct attributes and properties, preserving the original values.
    pub fn merged(&self, over: &Self) -> Self {
        let mut out = self.clone();
        out.overlay(over, |_| true);
        out
    }
    fn overlay(&mut self, values: &Self, keep: impl Fn(&str) -> bool) {
        for (k, v) in &values.attrs {
            if keep(k) {
                self.attrs.insert(k.clone(), v.clone());
            }
        }
        for (k, v) in &values.properties {
            if keep(k) {
                self.properties.insert(k.clone(), v.clone());
            }
        }
    }
}

fn fonts(root: &Element) -> Vec<Font> {
    let mut faces = Vec::new();
    for family in root.named("FontFamily") {
        for f in family.named("Font") {
            let read = |k| f.attr(k).filter(|v| !v.is_empty()).map(String::from);
            faces.push(Font {
                family: f.attr("FontFamily").or_else(|| family.attr("Name")).unwrap_or("").into(),
                style: f.string("FontStyleName"),
                post_script_name: read("PostScriptName"),
                full_name: read("FullName"),
                font_type: read("FontType"),
                status: read("Status"),
            });
        }
    }
    faces
}

impl Resources {
    pub(super) fn read(
        pkg: &Package<'_>,
        parts: &Parts,
        warnings: &mut Vec<Warning>,
        budget: &mut Budget<'_>,
    ) -> Result<Self> {
        let mut resources = Self::default();
        for (kind, path) in [
            ("Graphic", &parts.graphic),
            ("Fonts", &parts.fonts),
            ("Styles", &parts.styles),
            ("Preferences", &parts.preferences),
        ] {
            let Some(name) = path else {
                warnings.push(Warning {
                    code: "missingResource".into(),
                    message: format!("The document names no {kind} part; defaults are used"),
                    part: None,
                });
                continue;
            };
            let Some(part) = budget.part(pkg, name)? else {
                let location: String = name.chars().take(120).collect();
                warnings.push(Warning {
                    code: "missingResource".into(),
                    message: format!(
                        "{location} is named by the document and is not in the package; defaults are used"
                    ),
                    part: Some(location),
                });
                continue;
            };
            match kind {
                "Graphic" => resources.graphics(&part.root, warnings, name),
                "Fonts" => resources.fonts = fonts(&part.root),
                "Styles" => resources.styles = Styles::read(part.root, warnings, name),
                _ => resources.preferences = Preferences::read(part.root),
            }
        }
        Ok(resources)
    }
}

/// A reusable style resolver, separate from the authored records. Dropping
/// this view releases the memoized property sets.
pub struct StyleResolver<'a> {
    styles: &'a Styles,
    cache: BTreeMap<(StyleKind, usize), Properties>,
    empty: Properties,
}
impl<'a> StyleResolver<'a> {
    /// Begin a view borrowing a stylesheet. Editing the stylesheet requires
    /// dropping this view so stale property sets cannot be reused.
    pub fn new(styles: &'a Styles) -> Self {
        Self { styles, cache: BTreeMap::new(), empty: Properties::default() }
    }
    /// Compute or borrow the inherited formatting for one style. A missing
    /// reference contributes no formatting.
    pub fn computed(&mut self, kind: StyleKind, id: &str) -> &Properties {
        let Some(key) = self.prepare(kind, Some(id)) else { return &self.empty };
        &self.cache[&key]
    }
    fn prepare(&mut self, kind: StyleKind, id: Option<&str>) -> Option<(StyleKind, usize)> {
        let id = id?;
        let i = self.styles.family(kind).get_index_of(id)?;
        let key = (kind, i);
        self.cache.entry(key).or_insert_with(|| self.styles.compute(kind, id));
        Some(key)
    }
    /// Borrow the effective paragraph formatting without copying XML values.
    pub fn paragraph<'b>(&'b mut self, p: &'b Paragraph) -> Cascade<'b> {
        let style = self.prepare(StyleKind::Paragraph, p.paragraph_style.as_deref());
        Cascade::new([style.map(|k| &self.cache[&k]), Some(&p.props), None, None])
    }
    /// Combine paragraph style, direct paragraph formatting, character
    /// style, and run overrides, from least to most specific.
    pub fn run<'b>(&'b mut self, p: &'b Paragraph, r: &'b Run) -> Cascade<'b> {
        let para = self.prepare(StyleKind::Paragraph, p.paragraph_style.as_deref());
        let ch = self.prepare(StyleKind::Character, r.character_style.as_deref());
        Cascade::new([para.map(|k| &self.cache[&k]), Some(&p.props), ch.map(|k| &self.cache[&k]), Some(&r.props)])
    }
}
impl Package<'_> {
    /// Read the four resource parts identified by a design map, keeping
    /// recoverable missing-part and duplicate-ID warnings in source order.
    pub fn resources(
        &self,
        parts: &Parts,
        limits: super::Limits,
        cancel: &crate::CancellationToken,
    ) -> Result<(Resources, Vec<Warning>)> {
        let mut warnings = Vec::new();
        let data = Resources::read(self, parts, &mut warnings, &mut Budget::new(limits, cancel))?;
        Ok((data, warnings))
    }
}
