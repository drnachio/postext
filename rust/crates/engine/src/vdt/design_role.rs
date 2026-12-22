//! Classify running matter using the same physical sheet and styles
//! for streamed pages, immutable views and fixed-layout publications.
use super::{Page, PageRole, Snapshot};
use crate::{
    Block, BlockId, BlockKind, Styles,
    composed::{Side, Template},
    style::PageBreak,
};

/// Editorial role used by the `pages` filter on header and footer elements.
///
/// A [PageRole] identifies a physical page in the book. Several kinds of
/// editorial page, including empty ones, can share [PageRole::Body].
/// A composed page reports its template's resolved role, including any
/// nonstandard name borrowed directly from the template.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum DesignRole<'a> {
    /// Ordinary flow or a sheet with floating content.
    Body,
    /// The first block is a page-spanning or breaking heading.
    Opener,
    /// Empty leaf, mandatory separator or parity adjustment.
    Blank,
    /// Part divider.
    Part,
    /// A template with no role override.
    Composed,
    /// A page designated for comic panels.
    Comic,
    /// A plate covering the page to the trim or bleed edge.
    Plate,
    /// Other template role, preserved exactly for matching and interchange.
    Named(&'a str),
}

impl Page {
    pub(crate) fn template<'a>(&self, styles: &'a Styles) -> Option<&'a Template> {
        let info = self.composed.as_ref()?;
        let side = if info.half.is_some() {
            Side::Base
        } else if self.index.is_multiple_of(2) {
            Side::Recto
        } else {
            Side::Verso
        };
        styles.templates().resolve(&info.template, side)
    }
}

impl<'a> DesignRole<'a> {
    /// The case-sensitive label used by the design and session contracts.
    pub fn as_str(self) -> &'a str {
        match self {
            Self::Body => "body",
            Self::Opener => "opener",
            Self::Blank => "blank",
            Self::Part => "part",
            Self::Composed => "composed",
            Self::Comic => "comic",
            Self::Plate => "plate",
            Self::Named(name) => name,
        }
    }

    /// Whether a decoration with this `pages` filter belongs on the sheet.
    /// Absent filters and `all` apply everywhere except on edge plates,
    /// which require explicit opt-in. Parity is checked independently.
    pub fn accepts(self, filter: Option<&str>) -> bool {
        let role = self.as_str();
        filter == Some(role) || role != "plate" && matches!(filter, None | Some("all"))
    }

    fn from_label(name: &'a str) -> Self {
        match name {
            "body" => Self::Body,
            "opener" => Self::Opener,
            "blank" => Self::Blank,
            "part" => Self::Part,
            "composed" => Self::Composed,
            "comic" => Self::Comic,
            "plate" => Self::Plate,
            other => Self::Named(other),
        }
    }

    pub(crate) fn classify<'b>(
        page: &Page,
        doc: &crate::Document,
        styles: &'a Styles,
        source: impl FnOnce(BlockId) -> Option<&'b Block>,
    ) -> Self {
        if page.role == PageRole::Blank {
            return Self::Blank;
        }
        if page.comic().is_some() {
            return Self::Comic;
        }
        if page.part_band.is_some() {
            return Self::Part;
        }
        if page.composed.is_some() {
            return page
                .template(styles)
                .and_then(|template| template.settings()["role"].as_str())
                .map_or(Self::Composed, Self::from_label);
        }
        if page.role == PageRole::Cover {
            return Self::Named("cover");
        }
        if page.plate_entry(doc, styles).is_some_and(|(area, ..)| area != super::PlateArea::Content) {
            return Self::Plate;
        }
        if page.fragments.is_empty() {
            return Self::Blank;
        }
        // Use the logical column order even on a mirrored sheet. A hidden
        // heading retains the opening policy of its authored level.
        let first = page
            .columns
            .iter()
            .flat_map(|column| column.fragments.iter())
            .filter_map(|&id| page.fragments.get(id))
            .find(|f| !f.floating && f.parent.is_none());
        first
            .filter(|f| matches!(f.role, super::Role::Heading(_)))
            .and_then(|f| source(f.block))
            .map_or(Self::Body, |block| Self::leading(block, styles))
    }

    /// The editable Word representation also has the leading source
    /// block of a section, even before its reader has chosen page breaks.
    pub(crate) fn leading(block: &Block, styles: &Styles) -> Self {
        if matches!(&block.kind,BlockKind::Begin(name) if name.as_ref()=="part") {
            return Self::Part;
        }
        if let BlockKind::Heading(n) = block.kind
            && let Some(level) =
                styles.named_heading(block, n).or_else(|| styles.headings.get(n.saturating_sub(1) as usize))
            && (level.span || level.break_before != PageBreak::Auto)
        {
            return Self::Opener;
        }
        Self::Body
    }
}

impl Snapshot {
    /// Resolve a page's effective design role by zero-based physical index.
    /// Returns `None` outside the snapshot. No page or text is copied.
    pub fn design_role(&self, index: usize) -> Option<DesignRole<'_>> {
        Some(DesignRole::classify(self.page(index)?, self.document(), self.styles(), |id| self.block(id)))
    }
}
