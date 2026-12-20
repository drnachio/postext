use super::super::{
    Document,
    spreads::{Item, Page, Side, Spread},
};
use super::{Bounds, Located, inverse};
use crate::{Point, Transform};
use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};

/// One master object painted on a particular document page.
#[derive(Clone, Debug)]
pub struct MasterItem<'a> {
    /// Object in the template.
    pub item: &'a Item,
    /// Its master spread.
    pub master: &'a Spread,
    /// Page within the master spread.
    pub master_page: &'a Page,
    /// Transform from the item's inner space to the target page.
    pub to_page: Transform,
    /// Resulting bounding box on the target page.
    pub bounds: Bounds,
    /// Zero for the directly applied master, one for its parent, etc.
    pub depth: usize,
}
#[derive(Default, Debug)]
pub(super) struct MasterLookup<'a> {
    masters: HashMap<&'a str, &'a Spread>,
    pages: HashMap<&'a str, Vec<(&'a Spread, usize)>>,
    overrides: HashMap<&'a str, Vec<&'a str>>,
}
impl Spread {
    /// Pick the template page on the same side of the spine, falling back
    /// to the corresponding position and then the last available page.
    pub fn master_page_for(&self, page: &Page, position: usize) -> Option<&Page> {
        let index = self.matching_page(page, position)?;
        self.pages.get(index)
    }
    fn matching_page(&self, page: &Page, position: usize) -> Option<usize> {
        let last = self.pages.len().checked_sub(1)?;
        if page.side != Side::Single
            && let Some(i) = self.pages.iter().position(|v| v.side == page.side)
        {
            Some(i)
        } else {
            Some(position.min(last))
        }
    }
}
impl<'a> MasterLookup<'a> {
    pub(super) fn new(doc: &'a Document, items: &IndexMap<&'a str, Located<'a>>) -> Self {
        let mut lookup = Self::default();
        for spread in doc.layout.spreads.iter().chain(&doc.layout.master_spreads) {
            if spread.master {
                lookup.masters.entry(&spread.id).or_insert(spread);
            }
            for (i, p) in spread.pages.iter().enumerate() {
                lookup.pages.entry(&p.id).or_default().push((spread, i))
            }
        }
        for at in items.values() {
            if let Some(key) = at.item.overrides.as_deref() {
                lookup.overrides.entry(&at.spread.id).or_default().push(key);
            }
        }
        lookup
    }
    fn hidden(&self, spread: &'a Spread, page: &'a Page, over: &mut HashSet<&'a str>) {
        over.extend(page.override_list.iter().map(String::as_str));
        if let Some(keys) = self.overrides.get(spread.id.as_str()) {
            over.extend(keys.iter().copied())
        }
    }
    pub(super) fn resolve(&self, page: &Page) -> Vec<MasterItem<'a>> {
        let Some(&(spread, mut position)) = self
            .pages
            .get(page.id.as_str())
            .and_then(|options| options.iter().find(|(s, i)| std::ptr::eq(&s.pages[*i], page)))
        else {
            return Vec::new();
        };
        if !spread.show_master_items {
            return Vec::new();
        }
        let mut applying = &spread.pages[position];
        let mut current = Transform::translation(Point::new(-page.bounds.left, -page.bounds.top));
        let mut seen = HashSet::new();
        let mut over = HashSet::new();
        self.hidden(spread, applying, &mut over);
        let mut chain = Vec::new();
        while let Some(key) = applying.applied_master.as_deref() {
            if !seen.insert(key) {
                break;
            }
            let Some(&master) = self.masters.get(key) else { break };
            let Some(i) = master.matching_page(applying, position) else { break };
            let source = &master.pages[i];
            current = applying.master_page_transform.then(current);
            chain.push((master, source, current));
            self.hidden(master, source, &mut over);
            if !master.show_master_items {
                break;
            }
            applying = source;
            position = i;
        }
        let mut output = Vec::new();
        for (depth, (master, master_page, from_page)) in chain.into_iter().enumerate().rev() {
            let from_spread = inverse(master_page.transform).then(from_page);
            for item in &master.items {
                if over.contains(item.id.as_str()) {
                    continue;
                }
                let transform = item.transform;
                let Some(b) = item.extent(transform) else { continue };
                if master.page_under(b).is_some_and(|p| std::ptr::eq(p, master_page)) {
                    output.push(MasterItem {
                        item,
                        master,
                        master_page,
                        to_page: transform.then(from_spread),
                        bounds: b.transformed(from_spread),
                        depth,
                    })
                }
            }
        }
        output
    }
}
