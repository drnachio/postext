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
        let Some(cap) = self.initial() else { return "" };
        if cap.word_rest != cap.exchange_plain.start {
            return "";
        }
        let Some(rest) = self.text.and_then(|t| t.value.strip_prefix(&*cap.word)) else { return "" };
        &rest[..rest.len() - rest.trim_start().len()]
    }

    /// Resolve a line against its own text run index. Plain cells and
    /// markers carry no inline markup, even when a caption has links.
    pub fn line_text(self, role: super::LineRole) -> Option<&'a Text> {
        line_text(self.first, role, || self.text)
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
        LineRole::Marker => None,
        _ => body(),
    }
}

impl crate::ParsedChapter {
    // Enumerate the unmodified source and flag the blocks which 1.x
    // encloses in synthetic callouts. An existing box owns its embeds.
    pub(crate) fn exchange_blocks<'a>(
        &'a self,
        doc: &'a crate::Document,
    ) -> impl Iterator<Item = (usize, &'a Block, bool)> {
        use crate::BlockKind;
        let mut depth = 0usize;
        self.blocks().enumerate().map(move |(i, b)| {
            let wrapped = match &b.kind {
                BlockKind::Begin(k) if k.as_ref() == "callout" => {
                    depth += 1;
                    false
                }
                BlockKind::End(k) if k.as_ref() == "callout" => {
                    depth = depth.saturating_sub(1);
                    false
                }
                BlockKind::Code(_) => true,
                BlockKind::Resource(key) if depth == 0 => doc.resource(key).is_some_and(|r| {
                    let p = r.placement_in(doc);
                    p.inline() && p.get("span") == "page"
                }),
                _ => false,
            };
            (i, b, wrapped)
        })
    }
}

impl Snapshot {
    /// Content ordinal for the 1.x exchange format after expanding lists,
    /// fenced listings and inline resources that span a page.
    /// The stable source address is always [Fragment::block].
    pub fn interchange_index(&self, fragment: &Fragment) -> usize {
        let id = fragment.block;
        let wrapped = self.chapters.get(id.chapter).map_or(&[][..], |c| &c.wrapped[..]);
        let before = wrapped.partition_point(|i| *i < id.index);
        let inner = usize::from(
            wrapped.get(before) == Some(&id.index)
                && (matches!(fragment.role, crate::vdt::Role::Code) || fragment.object.is_some()),
        );
        #[cfg(feature = "csl")]
        {
            if let Some(g) = &fragment.generated
                && fragment.contents_entry().is_none()
                && let Some(i) = self.legacy.lists.get(&g.ordinal)
            {
                return *i;
            }
            if let Some(i) = self.legacy.authored.get(&fragment.block) {
                return *i + inner;
            }
        }
        id.index + 2 * before + inner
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
                        if rank != part || first.first_line != 0 {
                            return None;
                        }
                        let block = block?;
                        // Synthetic listing frames decorate a single logical
                        // code block. Listing titles live on that block.
                        if first.callout.is_some() && matches!(block.kind, crate::BlockKind::Code(_)) {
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
