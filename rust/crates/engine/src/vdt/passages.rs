//! The paragraph styles that `:::paragraphs` fences give to their text.
//! A fence prints nothing, so a paragraph on the pages does not name it.
use crate::{Block, BlockId, BlockKind, Snapshot};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub(crate) struct Passage<'a> {
    /// The style it names, or that of the passage around it.
    pub style: Option<&'a str>,
    /// Its own alignment and indents.
    pub fence: &'a Block,
}

/// The innermost passage of each paragraph that stands in one.
pub(crate) fn passages(view: &Snapshot) -> BTreeMap<BlockId, Passage<'_>> {
    let named = &view.styles().named;
    let mut out = BTreeMap::new();
    let mut open: Vec<Option<Passage<'_>>> = vec![];
    for (chapter, c) in view.chapters.iter().enumerate() {
        open.clear();
        for (index, b) in c.parsed.blocks().enumerate() {
            match &b.kind {
                BlockKind::Begin(name) => {
                    let around = open.last().copied().flatten();
                    let own = || {
                        if name.as_ref() != "paragraphs" {
                            return None;
                        }
                        let style = match b.attrs.get("style") {
                            Some(id) => Some(named.get_key_value(id)?.0.as_str()),
                            None if ["align", "indent", "endIndent"].iter().any(|k| b.attrs.contains_key(*k)) => {
                                around.and_then(|p| p.style)
                            }
                            None => return None,
                        };
                        Some(Passage { style, fence: b })
                    };
                    open.push(own().or(around));
                }
                BlockKind::End(_) => _ = open.pop(),
                BlockKind::Paragraph => {
                    if let Some(p) = open.last().copied().flatten() {
                        out.insert(BlockId { chapter, index }, p);
                    }
                }
                _ => (),
            }
        }
    }
    out
}

/// The style that a block names itself or takes from the passage around it.
pub(crate) fn style_of<'a>(b: &'a Block, passage: Option<&Passage<'a>>) -> Option<&'a str> {
    b.attrs.get("style").or_else(|| b.attrs.get("class")).map(String::as_str).or_else(|| passage?.style)
}
