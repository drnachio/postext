//! Pages that lost a folio or a running head that their siblings have.
use crate::{
    CancellationToken, Page, Result, Snapshot, SourceRange,
    layout::furniture,
    vdt::{Decoration, DecorationSource},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// A composed page that draws nothing in the place of a folio, a running
/// head or a running foot that most pages of its template and side draw.
#[derive(Clone, Debug, PartialEq)]
pub struct FurnitureNotice {
    /// Template of the page.
    pub template: Arc<str>,
    /// Element of the design.
    pub element: Arc<str>,
    /// Where it was written: `header`, `footer` or `decoration`.
    pub slot: &'static str,
    /// It prints the page number.
    pub folio: bool,
    /// The page is on the right in a book that opens to the left.
    pub recto: bool,
    /// Pages of the same side that draw it.
    pub drawn_on: usize,
    /// The other pages of the same side that would draw it.
    pub siblings: usize,
    /// Fences of the page.
    pub source: Option<SourceRange>,
    /// Zero-based page.
    pub page: usize,
}

impl FurnitureNotice {
    /// Warning kind in the 1.x interchange vocabulary.
    pub fn code(&self) -> &'static str {
        "folioMissing"
    }
}

fn slot(source: &DecorationSource) -> &'static str {
    match source {
        DecorationSource::Template { .. } => "decoration",
        source => source.slot(),
    }
}

fn drawn(page: &Page) -> BTreeSet<(&'static str, &str)> {
    let texts = page.running.iter().filter(|e| {
        page.decorations[e.decorations.clone()]
            .iter()
            .any(|d| matches!(d, Decoration::Text(line) if !line.line.text.trim().is_empty()))
    });
    texts.filter_map(|e| Some((slot(&e.source), e.source.element()?.as_ref()))).collect()
}

impl Snapshot {
    /// Composed pages without a folio or a running head that at least two
    /// pages of their template and side have, and more than half of the
    /// rest. A page whose fence turns the element off is not one of them.
    pub fn furniture_notices(&self) -> Vec<FurnitureNotice> {
        self.furniture_notices_with(&CancellationToken::new()).unwrap_or_default()
    }

    /// Cancellable form of [Self::furniture_notices]. No layout work is
    /// performed.
    pub fn furniture_notices_with(&self, cancel: &CancellationToken) -> Result<Vec<FurnitureNotice>> {
        type Key = (&'static str, Arc<str>);
        struct Use<'a> {
            folio: bool,
            pages: Vec<(&'a Page, bool)>,
        }
        let mut sides = BTreeMap::<(&str, bool), (usize, BTreeMap<Key, Use<'_>>)>::new();
        for page in self.pages() {
            cancel.check()?;
            let Some(sheet) = page.composed.as_deref() else { continue };
            let Some(role) = self.design_role(page.index) else { continue };
            let has = drawn(page);
            let (count, uses) = sides.entry((&*sheet.template, self.styles().page.recto(page.index))).or_default();
            *count += 1;
            for (source, folio) in furniture::wanted(self.styles(), page, role) {
                let Some(id) = source.element() else { continue };
                let slot = slot(&source);
                uses.entry((slot, id.clone()))
                    .or_insert_with(|| Use { folio, pages: vec![] })
                    .pages
                    .push((page, has.contains(&(slot, id.as_ref()))));
            }
        }
        let mut out = vec![];
        for ((template, recto), (count, uses)) in sides {
            if count < 3 {
                continue;
            }
            for ((slot, element), Use { folio, pages }) in uses {
                let drawn_on = pages.iter().filter(|(_, drawn)| *drawn).count();
                let siblings = pages.len() - 1;
                if drawn_on < 2 || drawn_on * 2 <= siblings {
                    continue;
                }
                for (page, _) in pages.iter().filter(|(_, drawn)| !drawn) {
                    // An empty label takes the number away on purpose.
                    let sheet = page.composed.as_deref();
                    if folio && page.label.is_empty() && sheet.is_some_and(|c| c.attrs.contains_key("label")) {
                        continue;
                    }
                    out.push(FurnitureNotice {
                        template: template.into(),
                        element: element.clone(),
                        slot,
                        folio,
                        recto,
                        drawn_on,
                        siblings,
                        source: self.page_source(page.index),
                        page: page.index,
                    });
                }
            }
        }
        out.sort_by_key(|n| n.page);
        Ok(out)
    }
}
