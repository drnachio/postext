//! Template and ordinary spreads, including items embedded in text.
mod items;
mod media;
mod model;
use super::{
    CancellationToken, Code, Error, Limits, Package, Result, Warning,
    design::Parts,
    geometry::Bounds,
    resources::{Direction, Margins, Properties},
    xml::{Budget, Element},
};
use crate::Point;
pub use media::link_name;
pub use model::*;
use std::collections::HashSet;

impl Page {
    fn read(el: &Element) -> Self {
        Self {
            id: el.string("Self"),
            name: el.string("Name"),
            bounds: Bounds::from_edges(el.values("GeometricBounds").unwrap_or_default()),
            transform: el.matrix("ItemTransform"),
            master_page_transform: el.matrix("MasterPageTransform"),
            applied_master: el.reference("AppliedMaster"),
            margins: Margins::read(el.child("MarginPreference")),
            override_list: el.attr("OverrideList").unwrap_or("").split_whitespace().map(String::from).collect(),
            index: -1,
            side: Side::Single,
        }
    }
    fn place(&mut self, position: usize, binding: usize) {
        let x = self.transform.apply(Point::new(self.bounds.center().x, 0.)).x;
        let width = self.bounds.width();
        let left = if width > 0. && x.abs() > width / 4. { x < 0. } else { position < binding };
        self.side = if left { Side::Left } else { Side::Right };
    }
}
impl Spread {
    fn read(root: Element, master: bool, facing: bool, part: &str) -> Option<Self> {
        let target = if master { "MasterSpread" } else { "Spread" };
        let matches = |el: &Element| el.local() == target && el.attr("Self").is_some();
        let el = if matches(&root) { root } else { root.into_elements().find(matches)? };
        let binding = el.number("BindingLocation").unwrap_or(if master { 1. } else { 0. }).round().max(0.) as usize;
        let mut spread = Self {
            id: el.string("Self"),
            master,
            transform: el.matrix("ItemTransform"),
            hidden: el.boolean("SpreadHidden") == Some(true),
            show_master_items: el.boolean("ShowMasterItems") != Some(false),
            binding_location: binding,
            part: Some(part.into()),
            ..Self::default()
        };
        if master {
            spread.name = el.nonempty("Name").map(String::from);
            spread.name_prefix = el.nonempty("NamePrefix").map(String::from);
            spread.base_name = el.nonempty("BaseName").map(|_| el.plain("BaseName"));
        }
        for child in el.into_elements() {
            match child.local() {
                "Page" => {
                    let mut page = Page::read(&child);
                    if facing {
                        page.place(spread.pages.len(), binding)
                    }
                    if master && spread.based_on.is_none() {
                        spread.based_on = page.applied_master.as_ref().filter(|s| **s != spread.id).cloned();
                    }
                    spread.pages.push(page)
                }
                "Guide" => spread.guides.push(Guide {
                    orientation: if child.attr("Orientation") == Some("Vertical") {
                        Direction::Vertical
                    } else {
                        Direction::Horizontal
                    },
                    location: child.number("Location").unwrap_or_default(),
                }),
                tag => {
                    if let Some(kind) = ItemKind::parse(tag) {
                        spread.items.push(Item::read(child, kind, 0))
                    }
                }
            }
        }
        Some(spread)
    }
}
impl Warning {
    pub(super) fn missing(part: &str) -> Self {
        let part: String = part.chars().take(120).collect();
        Self {
            code: "missingPart".into(),
            message: format!("{part} is named by the document and is not in the package"),
            part: Some(part),
        }
    }
    pub(super) fn empty(part: &str, what: &str) -> Self {
        let part: String = part.chars().take(120).collect();
        Self { code: "emptyPart".into(), message: format!("{part} holds no {what}"), part: Some(part) }
    }
}
impl Spreads {
    pub(super) fn read(
        pkg: &Package<'_>,
        parts: &Parts,
        facing: bool,
        warnings: &mut Vec<Warning>,
        budget: &mut Budget<'_>,
    ) -> Result<Self> {
        let mut seen = HashSet::new();
        let mut spreads = Self::default();
        for (members, master, output) in
            [(&parts.master_spreads, true, &mut spreads.master_spreads), (&parts.spreads, false, &mut spreads.spreads)]
        {
            for src in members {
                let Some(part) = budget.part(pkg, src)? else {
                    warnings.push(Warning::missing(src));
                    continue;
                };
                let Some(spread) = Spread::read(part.root, master, facing, src) else {
                    warnings.push(Warning::empty(src, if master { "master spread" } else { "spread" }));
                    continue;
                };
                if !seen.insert(spread.id.clone()) {
                    warnings.push(Warning::duplicate("Spread", &spread.id, &src.chars().take(120).collect::<String>()));
                    continue;
                }
                output.push(spread)
            }
        }
        if let Some(first) = parts.spreads.first()
            && spreads.spreads.is_empty()
        {
            return Err(
                Error::new(Code::MissingPart, "None of the spreads the document names is in the package").at(first)
            );
        }
        for (index, page) in spreads.spreads.iter_mut().flat_map(|s| &mut s.pages).enumerate() {
            page.index = index as isize
        }
        Ok(spreads)
    }
    /// All regular pages in publication order.
    pub fn pages(&self) -> impl Iterator<Item = &Page> {
        self.spreads.iter().flat_map(|s| &s.pages)
    }
}
impl Package<'_> {
    /// Read all declared spreads. Pass the facing-pages setting from
    /// the document preferences to resolve sides around the binding.
    pub fn spreads(
        &self,
        parts: &Parts,
        facing: bool,
        limits: Limits,
        cancel: &CancellationToken,
    ) -> Result<(Spreads, Vec<Warning>)> {
        let mut warnings = Vec::new();
        let spreads = Spreads::read(self, parts, facing, &mut warnings, &mut Budget::new(limits, cancel))?;
        Ok((spreads, warnings))
    }
}
