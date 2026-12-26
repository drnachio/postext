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
    /// Source address of the immediate enclosing frame, if any.
    pub parent: Option<BlockId>,
    /// Original block, with authored attributes and inline annotations.
    pub block: &'a Block,
    /// First physical fragment of this logical object.
    pub first: &'a Fragment,
    /// Location of the first physical fragment.
    pub location: Location,
    /// Text before line breaking and after label resolution. Footnotes
    /// include the resolved number and gap, including generated citations.
    /// For an authored note without its label use the original block.
    /// Images and tables expose their own captions through the fragment.
    pub text: Option<&'a Text>,
}
impl<'a> ReadingItem<'a> {
    /// Detached opening of this logical paragraph, if one was placed.
    pub fn initial(self) -> Option<&'a crate::Initial> {
        self.first.opening.as_deref()?.initial.as_ref()
    }

    /// Whitespace consumed by the first indent after a one-word initial.
    /// No separator is invented at an ideographic word boundary.
    pub fn initial_separator(self) -> &'a str {
        self.initial().map_or("", |cap| cap.separator(self.text))
    }

    /// Resolve a line against its own text run index. Plain cells and
    /// markers carry no inline markup, even when a caption has links.
    pub fn line_text(self, role: super::LineRole) -> Option<&'a Text> {
        line_text(self.first, role, || self.text)
    }
}

impl crate::Initial {
    /// The white space of the paragraph that its first line lost to an
    /// initial that is a word of its own.
    pub(crate) fn separator<'a>(&self, text: Option<&'a Text>) -> &'a str {
        if self.word_rest != self.exchange_plain.start {
            return "";
        }
        let Some(rest) = text.and_then(|t| t.value.strip_prefix(&*self.word)) else { return "" };
        &rest[..rest.len() - rest.trim_start().len()]
    }
}

fn line_text<'a>(
    fragment: &'a Fragment,
    role: super::LineRole,
    body: impl FnOnce() -> Option<&'a Text>,
) -> Option<&'a Text> {
    use super::LineRole;
    match role {
        LineRole::Cell(..) | LineRole::Caption | LineRole::ResourceNote => fragment.resource_text(role),
        LineRole::CalloutLabel => Some(fragment.callout.as_ref()?.label.as_ref()?.text.as_ref()),
        LineRole::Marker => None,
        _ => body(),
    }
}

impl Snapshot {
    /// Ordinal after inserting paragraph pictures, expanding wrappers
    /// and lists and separating note definitions in the 1.x stream.
    /// The stable source address is always [Fragment::block].
    pub fn interchange_index(&self, fragment: &Fragment) -> usize {
        let id = fragment.block;
        self.chapters.get(id.chapter).and_then(|c| c.exchange.as_ref()).map_or(id.index, |x| x.ordinal(fragment))
    }
    /// Ordinal in the 1.x stream of a block that need not print anything.
    pub(crate) fn interchange_place(&self, id: BlockId) -> usize {
        self.chapters.get(id.chapter).and_then(|c| c.exchange.as_ref()).map_or(id.index, |x| x.place(id.index))
    }
    /// The block that a fragment counts with in the 1.x stream.
    pub(crate) fn interchange_home(&self, fragment: &Fragment) -> BlockId {
        let id = fragment.block;
        let exchange = self.chapters.get(id.chapter).and_then(|c| c.exchange.as_ref());
        BlockId { index: exchange.map_or(id.index, |x| x.home(fragment)), ..id }
    }
    /// Block type in the 1.x interchange format. The native role remains
    /// available for clients that distinguish notes and generated content.
    pub fn interchange_kind(&self, fragment: &Fragment) -> &str {
        if fragment.generated.is_some() {
            "paragraph"
        } else if fragment.callout.is_some() {
            "callout"
        } else if fragment.object.is_some() {
            "resource"
        } else {
            self.block(fragment.block).map_or("paragraph", |b| b.kind.name())
        }
    }

    /// Effective paragraph style used for measurement, including overlays.
    /// Generated objects with their own layout need not have a paragraph.
    pub fn paragraph_style(&self, id: BlockId) -> Option<&crate::ParagraphStyle> {
        self.entry(id)?.measured.as_ref().map(|m| m.style.as_ref())
    }
    /// Text used by the paragraph composer, including generated labels.
    /// No string allocation or reconstruction from physical lines.
    pub fn resolved_text(&self, id: BlockId) -> Option<&Text> {
        let entry = self.entry(id)?;
        entry.measured.as_ref().map(|m| &m.text).or_else(|| {
            let at = entry.locations.first()?;
            let band = self.page(at.page)?.part_band.as_ref()?;
            (band.fragment == at.fragment).then_some(&band.text)
        })
    }
    /// Text owning run and hyperlink indices for one line of a fragment
    /// in this snapshot. Includes resolved labels, generated paragraphs,
    /// callout titles and a resource's own rich text. No scan of preceding pages.
    pub fn line_text<'a>(&'a self, fragment: &'a Fragment, role: super::LineRole) -> Option<&'a Text> {
        line_text(fragment, role, || {
            if let Some(g) = fragment.generated.as_deref() {
                Some(&g.text)
            } else if fragment.object.is_some() {
                None
            } else if let Some(frame) = &fragment.callout {
                Some(frame.title.as_ref())
            } else {
                self.resolved_text(fragment.block).or_else(|| self.block(fragment.block).map(|b| &b.text))
            }
        })
    }

    /// Iterate over published content in document order. Hidden and
    /// nonprinting directives have no entry. A paragraph crossing pages
    /// yields one item. Tables and images are separate from prose.
    pub fn reading_order(&self) -> impl Iterator<Item = ReadingItem<'_>> {
        self.chapters.iter().enumerate().flat_map(move |(chapter, c)| {
            c.entries.iter().enumerate().flat_map(move |(index, entry)| {
                let id = BlockId { chapter, index };
                let block = c.parsed.block(index);
                // Lists before the next heading, then the authored text,
                // its anchored objects, lists at the end and generated notes.
                (0..5).flat_map(move |part| {
                    entry.locations.iter().filter_map(move |&location| {
                        let first = self.fragment(location)?;
                        let rank = match first.generated.as_deref() {
                            Some(g) if g.before => 0,
                            Some(g) if matches!(g.kind, super::GeneratedKind::CitationNote(_)) => 4,
                            Some(_) => 3,
                            None if first.object.is_some() => 2,
                            _ => 1,
                        };
                        let again = first.contents_entry().is_some_and(|e| e.continued);
                        if rank != part || first.first_line != 0 || again {
                            return None;
                        }
                        let block = block?;
                        // A frame around a listing or the word bank of an
                        // exercise decorates a single logical block. The
                        // title of a listing lives on that block.
                        if first.column_group().is_some()
                            || (first.callout.is_some() && !matches!(block.kind, crate::BlockKind::Begin(_)))
                        {
                            return None;
                        }
                        let text = if let Some(g) = first.generated.as_deref() {
                            Some(&g.text)
                        } else if matches!(block.kind, crate::BlockKind::Begin(_))
                            && let Some(band) = self.page(location.page)?.part_band.as_ref()
                            && band.fragment == location.fragment
                        {
                            Some(&band.text)
                        } else if first.object.is_some() {
                            None
                        } else if let Some(frame) = &first.callout {
                            Some(frame.title.as_ref())
                        } else {
                            Some(entry.measured.as_ref().map_or(&block.text, |v| &v.text))
                        };
                        let parent = first
                            .parent
                            .and_then(|fragment| self.fragment(Location { fragment, ..location }))
                            .and_then(|f| {
                                if f.block == id {
                                    self.fragment(Location { fragment: f.parent?, ..location })
                                } else {
                                    Some(f)
                                }
                            })
                            .map(|f| f.block);
                        Some(ReadingItem { id, parent, block, location, first, text })
                    })
                })
            })
        })
    }
}
