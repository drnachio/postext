//! Borrow the native tree and project its physical placements directly.
//! No display serializer or intermediate document JSON is involved.
mod comic;
mod frames;
mod heading;
mod objects;
mod page;
mod text;
use super::conditions::{Place, Plan};
use super::{CancellationToken, ExportOptions, Layout, Result, input::*, sections::Target};
use crate::{
    BlockId, Color, Fragment, GlyphCache, Page, PlacedLine, Rect, Snapshot, Transform,
    publication::sheet_rect,
    vdt::{
        ComposedFrame, Decoration, DecorationSource, FramePanel, Layer, LineRole, Object, Role,
        passages::{Passage, passages, style_of},
    },
};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

pub(super) fn ink(c: Color) -> String {
    if c.a == 255 { c.hex() } else { format!("{}{:02x}", c.hex(), c.a) }
}

impl Layout {
    /// Retain the placements of one immutable Rust composition for IDML.
    pub fn from_snapshot(view: &Snapshot) -> Result<Self> {
        Self::from_snapshot_with(view, &ExportOptions::default(), &CancellationToken::new())
    }

    /// Retain an IDML layout with a cancellable projection and bounded
    /// equation drawing size. File and font data are shared with the input.
    pub fn from_snapshot_with(view: &Snapshot, options: &ExportOptions, cancel: &CancellationToken) -> Result<Self> {
        cancel.check()?;
        let mut layout = Self {
            config: view.styles().settings.clone(),
            design: Some(view.styles.clone()),
            binding: view.styles().page.right_binding.then(|| "right".into()),
            fonts: Some(view.fonts().clone()),
            title: options.metadata.resolve(view)?.title,
            pages: Vec::with_capacity(view.page_count()),
            resources: HashMap::new(),
            plan: Plan::read(view),
        };
        let mut projection = Projection {
            view,
            cancel,
            limit: options.max_bytes,
            assets: &mut layout.resources,
            glyphs: GlyphCache::new(view.fonts(), 64 * 1024),
            passages: passages(view),
            plan: layout.plan.as_ref(),
            place: None,
        };
        for page in view.pages() {
            cancel.check()?;
            layout.pages.push(projection.sheet(page)?);
        }
        Ok(layout)
    }
}
struct Projection<'a> {
    view: &'a Snapshot,
    cancel: &'a CancellationToken,
    limit: usize,
    assets: &'a mut HashMap<String, Arc<[u8]>>,
    glyphs: GlyphCache,
    passages: BTreeMap<BlockId, Passage<'a>>,
    plan: Option<&'a Plan>,
    /// The block that is projected, if its text has conditions.
    place: Option<Place<'a>>,
}
