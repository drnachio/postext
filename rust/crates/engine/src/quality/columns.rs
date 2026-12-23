//! Source checks for authored column groups and checks on their actual
//! placed width are intentionally independent of resource conversion.
use crate::{BlockId, BlockKind, CancellationToken, Result, Snapshot, SourceRange};
use std::sync::Arc;

/// Reason to inspect a Markdown column group.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ColumnConcern {
    /// An unsupported value of the flow attribute. The usual default applies.
    UnknownFlow {
        /// Value as parsed from the opening fence.
        value: Arc<str>,
    },
    /// A slot measures less than six times the body font size.
    TooNarrow {
        /// Number of slots after resolving the requested count.
        columns: usize,
        /// Available inline measure of each slot in layout pixels.
        width_px: f64,
    },
}

impl ColumnConcern {
    /// Warning kind in the 1.x interchange vocabulary.
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownFlow { .. } => "columnsFlowUnknown",
            Self::TooNarrow { .. } => "columnsTooNarrow",
        }
    }
}

/// A warning about an opening column fence or its first physical group.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnNotice {
    /// The condition that prompted the warning.
    pub concern: ColumnConcern,
    /// Source of the opening fence including its attributes.
    pub source: SourceRange,
    /// First affected page, absent for unplaced source at the end of a chapter.
    pub page: Option<usize>,
}

impl Snapshot {
    /// Inspect column fences in source order, then narrow slots in placement
    /// order. A group continued over many pages is checked once.
    pub fn column_notices(&self) -> Vec<ColumnNotice> {
        self.column_notices_with(&CancellationToken::new()).unwrap_or_default()
    }

    /// Cancellable form of [Self::column_notices]. No layout work is performed.
    pub fn column_notices_with(&self, cancel: &CancellationToken) -> Result<Vec<ColumnNotice>> {
        cancel.check()?;
        let mut notices = Vec::new();
        let mut groups = false;
        for (chapter, c) in self.chapters.iter().enumerate() {
            let mut placed = notices.len();
            for (index, block) in c.parsed.blocks().enumerate() {
                cancel.check()?;
                if matches!(&block.kind, BlockKind::Begin(name) if name.as_ref() == "columns") {
                    groups = true;
                    if let Some(value) = block.attrs.get("flow")
                        && !matches!(value.as_str(), "snake" | "parallel")
                        && let Some(source) = c.parsed.range(index)
                    {
                        let concern = ColumnConcern::UnknownFlow { value: value.as_str().into() };
                        notices.push(ColumnNotice { concern, source, page: None });
                    }
                }
                // A fence with no physical box borrows the first subsequent
                // placement. Source warnings survive the historical opt-out.
                if placed < notices.len()
                    && let Some(at) = self
                        .locations(BlockId { chapter, index })
                        .iter()
                        .find(|&&at| self.fragment(at).is_some_and(|f| !f.hidden))
                {
                    for notice in &mut notices[placed..] {
                        notice.page = Some(at.page);
                    }
                    placed = notices.len();
                }
            }
        }
        if groups {
            for page in self.pages() {
                cancel.check()?;
                for frame in page.fragments.iter().filter_map(|f| f.callout.as_ref()) {
                    for group in frame.groups.iter().filter(|g| g.narrow && !g.continued) {
                        cancel.check()?;
                        if let Some(source) = self.source(group.block) {
                            let columns = group.columns.len();
                            let width_px = self.styles().page.writing.measure(group.columns[0].bounds);
                            let concern = ColumnConcern::TooNarrow { columns, width_px };
                            notices.push(ColumnNotice { concern, source, page: Some(page.index) });
                        }
                    }
                }
            }
        }
        Ok(notices)
    }
}
