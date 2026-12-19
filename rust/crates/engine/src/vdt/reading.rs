use super::{Fragment, Location, Snapshot};
use crate::{Block, BlockId, markup::Text};

/// One item of the accessible logical document. Pages and continuations
/// are available through the location index. Physical floats follow the
/// paragraph that introduced them, even if they paint above that paragraph.
#[derive(Clone, Copy, Debug)]
pub struct ReadingItem<'a> {
    /// Address of the source block. An automatic float shares the
    /// address of the block that introduced it.
    pub id: BlockId,
    /// Original block, with authored attributes and inline annotations.
    pub block: &'a Block,
    /// First physical fragment of this logical object.
    pub first: &'a Fragment,
    /// Location of the first physical fragment.
    pub location: Location,
    /// Text before line breaking and after label resolution. Notes retain
    /// their authored content. Images and tables expose a caption instead.
    pub text: Option<&'a Text>,
}
impl Snapshot {
    /// Effective paragraph style used for measurement, including overlays.
    /// Generated objects with their own layout need not have a paragraph.
    pub fn paragraph_style(&self, id: BlockId) -> Option<&crate::ParagraphStyle> {
        self.entry(id)?.measured.as_ref().map(|m| m.style.as_ref())
    }
    /// Text used by the paragraph composer, including generated labels.
    /// No string allocation or reconstruction from physical lines.
    pub fn resolved_text(&self, id: BlockId) -> Option<&Text> {
        self.entry(id)?.measured.as_ref().map(|m| &m.text)
    }
    /// Iterate over published content in document order. Hidden and
    /// nonprinting directives have no entry. A paragraph crossing pages
    /// yields one item. Tables and images are separate from prose.
    pub fn reading_order(&self) -> impl Iterator<Item = ReadingItem<'_>> {
        self.chapters.iter().enumerate().flat_map(move |(chapter, c)| {
            c.entries.iter().enumerate().flat_map(move |(index, entry)| {
                let id = BlockId { chapter, index };
                let block = c.parsed.block(index);
                [false, true].into_iter().flat_map(move |objects| {
                    entry.locations.iter().filter_map(move |&location| {
                        let first = self.fragment(location)?;
                        if first.object.is_some() != objects || first.first_line != 0 {
                            return None;
                        }
                        let block = block?;
                        let text =
                            if objects { None } else { Some(entry.measured.as_ref().map_or(&block.text, |v| &v.text)) };
                        Some(ReadingItem { id, block, location, first, text })
                    })
                })
            })
        })
    }
}
