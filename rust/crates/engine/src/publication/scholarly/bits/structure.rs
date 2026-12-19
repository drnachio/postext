//! Split only at top-level chapter headings. A heading in a box does
//! not start a chapter, and each source chapter has its own scope.
use super::super::{
    document::{Heading, Item},
    flow::end_of_group,
};
use crate::{BlockId, BlockKind};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Piece<'s, 'a> {
    pub heading: Option<Item<'a>>,
    pub part: Option<Item<'a>>,
    pub body: &'s [Item<'a>],
    pub named: Option<&'static str>,
    pub list: &'s str,
    pub index: &'s str,
    pub front: bool,
    pub main: bool,
}
fn quiet(i: &Item<'_>) -> bool {
    matches!(&i.b.kind,BlockKind::Directive(n) if matches!(n.as_ref(),"pagebreak"|"columnbreak"|"numbering"|"space"|"terms"|"references"))
}
fn named(heading: Item<'_>) -> Option<&'static str> {
    let s = heading.attr("style").to_lowercase();
    let t = heading.b.text.value.trim().to_lowercase();
    [
        (
            "preface",
            &[
                "preface",
                "prefacio",
                "préface",
                "vorwort",
                "prefazione",
                "prefácio",
                "pròleg",
                "prólogo",
                "prologue",
                "prologo",
                "prolog",
            ][..],
        ),
        (
            "foreword",
            &["foreword", "avant-propos", "geleitwort", "presentación", "apresentação", "presentazione", "presentació"]
                [..],
        ),
        (
            "dedication",
            &["dedication", "dedicatoria", "dédicace", "widmung", "dedica", "dedicatória", "dedicatòria"][..],
        ),
    ]
    .into_iter()
    .find(|(name, words)| s == *name || words.contains(&t.as_str()))
    .map(|(name, _)| name)
}
fn boundary(i: &Item<'_>) -> bool {
    matches!(i.b.kind, BlockKind::Heading(1)) || matches!(&i.b.kind,BlockKind::Begin(n) if n.as_ref()=="part")
}
pub(super) fn split<'s, 'a>(items: &'s [Item<'a>], heads: &BTreeMap<BlockId, Heading>) -> Vec<Piece<'s, 'a>> {
    let mut pieces = vec![];
    for chapter in items.chunk_by(|a, b| a.id.chapter == b.id.chapter) {
        let mut j = 0;
        while j < chapter.len() {
            let i = chapter[j];
            if quiet(&i) {
                j += 1;
                continue;
            }
            if matches!(&i.b.kind,BlockKind::Begin(n) if n.as_ref()=="part") {
                let end = end_of_group(chapter, j);
                pieces.push(Piece { part: Some(i), body: &chapter[j + 1..end], main: true, ..Piece::default() });
                j = (end + 1).min(chapter.len());
                continue;
            }
            let heading = matches!(i.b.kind, BlockKind::Heading(1)).then_some(i);
            j += usize::from(heading.is_some());
            let start = j;
            while j < chapter.len() && !boundary(&chapter[j]) {
                if matches!(chapter[j].b.kind, BlockKind::Begin(_)) {
                    j = (end_of_group(chapter, j) + 1).min(chapter.len());
                } else {
                    j += 1;
                }
            }
            let body = &chapter[start..j];
            let mut p = Piece {
                heading,
                body,
                named: heading.and_then(named),
                main: heading.and_then(|h| heads.get(&h.id)).is_some_and(|h| !h.number.is_empty()),
                ..Piece::default()
            };
            let mut visible = body.iter().filter(|v| !quiet(v));
            if let Some(v) = visible.next()
                && visible.next().is_none()
                && let BlockKind::Directive(n) = &v.b.kind
                && matches!(n.as_ref(), "toc" | "index" | "glossary" | "bibliography")
            {
                p.list = n;
                p.index = v.attr("index").trim();
            }
            pieces.push(p);
        }
    }
    let has_main = pieces.iter().any(|p| p.main);
    for p in &mut pieces {
        if p.main || (!has_main && p.named.is_none() && p.list != "toc") {
            break;
        }
        p.front = true;
    }
    pieces
}
