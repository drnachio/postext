//! Words of a design that did not fit in the width of their element.
use crate::{
    BlockKind, Fragment, Snapshot, SourceRange,
    vdt::{BlankReason, CutText, DecorationSource, HeadingContent, Location, Page, PartContent, PartElement, Role},
};
use std::{collections::BTreeSet, sync::Arc};

/// Text of a design that prints with an ellipsis or without its end.
#[derive(Clone, Debug, PartialEq)]
pub struct DesignTextNotice {
    /// `header`, `footer`, `heading`, `part` or `tocRow`.
    pub slot: &'static str,
    /// Element of the design, when it has a name.
    pub element: Option<Arc<str>>,
    /// The whole text and what prints of it.
    pub cut: Arc<CutText>,
    /// The words of the manuscript that it prints, if they are.
    pub source: Option<SourceRange>,
    /// Zero-based page.
    pub page: usize,
}

impl Snapshot {
    /// Texts of the designs that were cut. A running head repeats on every
    /// page of a chapter, and is told once for it.
    pub fn design_text_notices(&self) -> Vec<DesignTextNotice> {
        let mut out = vec![];
        let mut chapter = Arc::from("");
        let mut told = BTreeSet::new();
        for page in self.pages() {
            // A blank page before a chapter belongs to it, as its running heads.
            let filler = |p: &&Page| p.blank_reason == Some(BlankReason::Parity);
            let opened = self.pages().skip(page.index).find(|p| !filler(p)).unwrap_or(page);
            // The title of a part is not that of a chapter.
            let named = |f: &&Fragment| self.block(f.block).is_some_and(|b| matches!(b.kind, BlockKind::Heading(_)));
            let titles = opened.fragments.iter().filter(|f| f.role == Role::Heading(1) && f.first_line == 0);
            let mut titles = titles.filter(named);
            if let Some(title) = titles.next_back().and_then(|f| self.resolved_text(f.block)) {
                chapter = title.value.clone();
            }
            let mut margin = |head: bool, out: &mut Vec<_>| {
                let slot = if head { "header" } else { "footer" };
                for e in page.running.iter() {
                    let Some(cut) = &e.cut else { continue };
                    let ours = match e.source {
                        DecorationSource::Header(_) => head,
                        DecorationSource::Footer(_) => !head,
                        _ => false,
                    };
                    let element = e.source.element().cloned();
                    if ours && told.insert((slot, element.clone(), chapter.clone())) {
                        out.push(DesignTextNotice { slot, element, cut: cut.clone(), source: None, page: page.index });
                    }
                }
            };
            margin(true, &mut out);
            let from = out.len();
            self.titles(page, &mut out);
            // The rows of a list share their elements.
            let key = |n: &DesignTextNotice| (n.slot, n.element.clone(), n.source.map(|s| s.start.utf16));
            let mut seen = BTreeSet::new();
            let kept: Vec<_> = out.drain(from..).filter(|n| seen.insert(key(n))).collect();
            out.extend(kept);
            margin(false, &mut out);
        }
        out
    }

    fn titles(&self, page: &Page, out: &mut Vec<DesignTextNotice>) {
        let mut parts = |slot, elements: &[PartElement], source| {
            for e in elements {
                if let PartContent::Text { cut: Some(cut), .. } = &e.content {
                    let (element, cut) = (e.id.clone(), cut.clone());
                    out.push(DesignTextNotice { slot, element, cut, source, page: page.index });
                }
            }
        };
        if let Some(band) = &page.part_band {
            parts("part", &band.elements, self.part_title_source(page.index));
        }
        for row in page.fragments.iter().filter_map(|f| f.contents_design()) {
            parts("tocRow", &row.elements, None);
        }
        for band in page.heading_bands.iter() {
            let at = Location { page: page.index, fragment: band.fragment };
            for (i, e) in band.elements.iter().enumerate() {
                if let HeadingContent::Text { cut: Some(cut), .. } = &e.content {
                    let source = self.heading_element_source(at, i);
                    let (element, cut) = (Some(e.id.clone()), cut.clone());
                    out.push(DesignTextNotice { slot: "heading", element, cut, source, page: page.index });
                }
            }
        }
    }
}
