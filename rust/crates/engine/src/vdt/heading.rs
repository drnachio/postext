//! Designed titles are still headings in reading order. Their visible
//! lines and images are addressable without walking a second document.
use super::{BoxPaint, Image, Page, PlacedLine};
use crate::{
    Color, Rect, TextStyle,
    paint::{Effect, Shape},
};
use std::ops::Range;
use std::sync::Arc;

/// The words of a design that did not fit in the width of their element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutText {
    /// All of them, as they were written.
    pub text: Arc<str>,
    /// What prints instead.
    pub mode: TextCut,
}

/// How a line of a design loses the words that do not fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextCut {
    /// An ellipsis stands for the first ones.
    Start,
    /// For the ones in the middle.
    Middle,
    /// For the last ones.
    End,
    /// The line prints up to the edge of its box.
    Clip,
}

impl TextCut {
    /// Its name in the settings of an element.
    pub fn code(self) -> &'static str {
        match self {
            Self::Start => "ellipsis-start",
            Self::Middle => "ellipsis-middle",
            Self::End => "ellipsis-end",
            Self::Clip => "clip",
        }
    }
    /// Lines that wrap lose nothing.
    pub(crate) fn read(overflow: &str) -> Option<Self> {
        Some(match overflow {
            "wrap" => return None,
            "clip" => Self::Clip,
            "ellipsis-start" => Self::Start,
            "ellipsis-middle" => Self::Middle,
            _ => Self::End,
        })
    }
}

/// One placed heading design. The owning fragment retains its block,
/// level, destination and column. Its lines contain the visible text.
/// All rectangles use the same physical coordinates as the fragment.
#[derive(Clone, Debug, PartialEq)]
pub struct HeadingBand {
    /// Index in [Page::fragments].
    pub fragment: usize,
    /// Full design area, which can span the adjacent columns.
    pub bounds: Rect,
    /// True for the page opener. Later or in-column designs are overlays.
    pub opener: bool,
    /// True when an authored slot replaces the default title.
    pub advanced: bool,
    /// Resolved named heading style, if any.
    pub style: Option<Arc<str>>,
    /// Underlying title at its ordinary measure, before the design is
    /// substituted. Kept for editing and interchange. Never painted twice.
    pub ordinary: Arc<[PlacedLine]>,
    /// The element of a design in a column that takes more than its title,
    /// or none when the least height of the design does.
    pub(crate) claim: Option<Option<Arc<str>>>,
    /// Whether its level opens a page across the columns.
    pub(crate) starts_page: bool,
    /// Placed primitives in paint order, independent of anchor dependencies.
    pub elements: Arc<[HeadingElement]>,
}

/// A printable part of a heading design.
#[derive(Clone, Debug, PartialEq)]
pub struct HeadingElement {
    /// Identifier within this design.
    pub id: Arc<str>,
    /// Physical ink or text frame.
    pub bounds: Rect,
    /// Authored UTF-16 interval relative to the owning block. An attribute
    /// may follow the end of the plain title in the same source line.
    pub source: Option<Range<usize>>,
    /// A single front matter field. Resolve its chapter and offsets
    /// through [crate::Snapshot::heading_element_source].
    pub metadata: Option<&'static str>,
    /// Destination after template expansion and image-resource inheritance.
    /// Relative targets require a base. Validate against the consumer's
    /// navigation policy before following any destination.
    pub href: Option<Arc<str>>,
    /// Resolved color spelling for interchange, when present.
    pub ink: Option<Arc<str>>,
    /// Text range, panel, rule, drawing or media.
    pub content: HeadingContent,
    /// Opacity, mixing, turn, clip and mask, if any.
    pub effect: Option<Arc<Effect>>,
    /// The look of a text without words, or with words of several looks.
    pub(crate) base: Option<Arc<TextStyle>>,
}

/// Source of a printed design label. This classification is independent
/// of the case, shaping, truncation and direction of the visible glyphs.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum HeadingText {
    /// The heading title, possibly surrounded by other text.
    Title,
    /// A single authored heading attribute, named without the `attr.` prefix.
    Attribute {
        /// Name of the attribute.
        key: Arc<str>,
        /// The value contains inline emphasis interpreted during layout.
        marked: bool,
    },
    /// A label combining other text with at least one populated attribute.
    Composite,
    /// Furniture, front matter or another generated label.
    Generated,
    /// The letter set apart at the head of the next element's text.
    Initial,
}

/// Graphic content of a [HeadingElement].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum HeadingContent {
    /// Range of lines in the heading fragment. Indices remain valid
    /// through a change in the absolute source offset of the whole block.
    Text {
        /// Classification of the template used for this element.
        origin: HeadingText,
        /// Lines of the visible element in layout order.
        lines: Range<usize>,
        /// The whole label, when it did not fit.
        cut: Option<Arc<CutText>>,
        /// Whether the text is cut at the bounds of the element.
        clip: bool,
        /// Optional background and border behind the padded content.
        panel: Option<Arc<BoxPaint>>,
    },
    /// A filled or outlined panel.
    Box(Arc<BoxPaint>),
    /// Solid horizontal or vertical rule.
    Rule(Color),
    /// Resolved placement and crop. Pixel decoding is deferred.
    Image(Arc<Image>),
    /// Paths and connectors, painted in order.
    Drawing(Arc<[Shape]>),
}

impl Page {
    /// Locate the design belonging to a fragment in logarithmic time.
    pub fn heading_band(&self, fragment: usize) -> Option<&HeadingBand> {
        let i = self.heading_bands.binary_search_by_key(&fragment, |item| item.fragment).ok()?;
        self.heading_bands.get(i)
    }
}

impl HeadingBand {
    /// Union of the design frame and all elements, including artwork
    /// that reaches into a margin or the bleed.
    pub fn paint_bounds(&self) -> Rect {
        self.elements.iter().fold(self.bounds, |r, e| r.union(e.bounds))
    }
}

impl crate::Snapshot {
    /// Resolve a title, number or attribute element to its current
    /// chapter interval. Literal decoration has no document interval.
    pub fn heading_element_source(&self, at: super::Location, element: usize) -> Option<crate::SourceRange> {
        let page = self.page(at.page)?;
        let piece = page.fragments.get(at.fragment)?;
        let e = page.heading_band(at.fragment)?.elements.get(element)?;
        if let Some(name) = e.metadata {
            return self.chapter(0)?.front.fields.get(name).copied();
        }
        self.heading_source_units(piece.block, e.source.clone()?)
    }

    // The parser deliberately ends a title before its Markdown
    // attributes. Bind a cursor in a placed value to that same title.
    pub(super) fn heading_at(&self, at: crate::Position, unit: usize) -> Option<crate::BlockId> {
        let c = self.chapter(at.chapter)?;
        let byte = at.byte.checked_sub(c.leading.utf8)?;
        let (index, _, block) = c.blocks.locate(|_, end| byte < end.utf8)?;
        if !matches!(block.kind, crate::BlockKind::Heading(_)) {
            return None;
        }
        let id = crate::BlockId { chapter: at.chapter, index };
        let local = unit.checked_sub(c.range(index)?.start.utf16)?;
        for loc in self.locations(id) {
            let Some(band) = self.page(loc.page)?.heading_band(loc.fragment) else { continue };
            if band.elements.iter().any(|e| e.source.as_ref().is_some_and(|s| (s.start..=s.end).contains(&local))) {
                return Some(id);
            }
        }
        None
    }

    pub(super) fn heading_source_units(&self, id: crate::BlockId, range: Range<usize>) -> Option<crate::SourceRange> {
        let mut line = self.source(id)?;
        let chapter = self.chapter(id.chapter)?;
        let source = &self.document.chapter(id.chapter)?.source;
        line.end = chapter.range(id.index + 1).map_or_else(|| source.len(), |r| r.start);
        line.units(&self.document, range)
    }

    pub(crate) fn body_source_units(
        &self,
        fragment: &super::Fragment,
        range: Range<usize>,
    ) -> Option<crate::SourceRange> {
        let id = fragment.block;
        let ordinary = self.source_units(id, range.clone());
        if ordinary.is_some() || !matches!(fragment.role, super::Role::Heading(_)) {
            return ordinary;
        }
        // The title ends before the attribute blob. Extend the lookup
        // only for a range explicitly owned by one of its visible labels.
        for at in self.locations(id) {
            let Some(band) = self.page(at.page)?.heading_band(at.fragment) else { continue };
            if band
                .elements
                .iter()
                .any(|e| e.source.as_ref().is_some_and(|s| range.start >= s.start && range.end <= s.end))
            {
                return self.heading_source_units(id, range);
            }
        }
        None
    }
}

/// A placed heading link under a point on a physical sheet. The address
/// is borrowed from the snapshot. Its source may belong to a facing page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadingLink<'a> {
    /// Owner of the title in the VDT.
    pub location: super::Location,
    /// Ordinal in [HeadingBand::elements].
    pub element: usize,
    /// Bounding rectangle on the page passed to the query.
    pub bounds: Rect,
    /// Expanded destination. Apply the application's navigation policy
    /// before following it. Local references can be looked up through
    /// [crate::Snapshot::reference_location].
    pub href: &'a str,
}

/// A running head, a folio or an ornament of the page that opens an address.
#[derive(Clone, Copy, Debug)]
pub struct RunningLink<'a> {
    /// Index in [super::Page::running].
    pub element: usize,
    /// Bounding rectangle on the page.
    pub bounds: Rect,
    /// Expanded destination, under the same rules as [HeadingLink::href].
    pub href: &'a str,
}

impl crate::Snapshot {
    /// Find the foremost linked running element at a point of the page.
    /// Body text and titles are painted over it: ask for them first.
    pub fn running_link_at(&self, page: usize, point: crate::Point) -> Option<RunningLink<'_>> {
        self.page(page)?.running.iter().enumerate().rev().find_map(|(element, el)| {
            let href = el.href.as_deref()?;
            el.bounds.contains(point).then_some(RunningLink { element, bounds: el.bounds, href })
        })
    }
    /// Find the foremost linked title element at a physical page point.
    /// This uses the whole element area, including padding between lines.
    /// It does not navigate, open resources or change text hit testing.
    pub fn heading_link_at(&self, page: usize, point: crate::Point) -> Option<HeadingLink<'_>> {
        let p = self.page(page)?;
        if p.composed.is_none() && p.heading_bands.is_empty() {
            return None;
        }
        self.projected_fragments(page)?.rev().find_map(|placed| {
            let at = placed.location;
            let band = self.page(at.page)?.heading_band(at.fragment)?;
            let transform = placed.fragment.transform;
            let local = transform.inverse()?.apply(point - placed.offset);
            band.elements.iter().enumerate().rev().find_map(|(element, el)| {
                let href = el.href.as_deref()?;
                if el.bounds.width <= 0. || el.bounds.height <= 0. || !el.bounds.contains(local) {
                    return None;
                }
                let bounds = transform.bounds(el.bounds).translate(placed.offset);
                Some(HeadingLink { location: at, element, bounds, href })
            })
        })
    }
}
