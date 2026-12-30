//! First mentions and the space left by an inline object have different
//! owners. Resolve both against this revision, even on a retained page.
use super::{ContentChange, ContentNotice};
use crate::{
    BlockId, BlockKind, CancellationToken, Inline, Result, Snapshot, SourceRange,
    media::video,
    vdt::{Fragment, Page, reference},
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
mod print_size;

/// One author-facing fact about a referenced or placed resource.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub enum MediaChange {
    /// An explicit quarter-turn has no effect in a vertical flow.
    RotateIgnoredVertical,
    /// The video has no still image for the page.
    VideoWithoutPoster,
    /// A self-hosted movie has no publishable web address.
    VideoWithoutUrl,
    /// The address is unrecognized or names a different service.
    VideoUrlInvalid {
        /// Original spelling, empty for an absent address.
        url: Arc<str>,
    },
    /// A column holds less than half the specified print width and the
    /// text area of a wider page offers more room.
    PictureBelowPrintSize {
        /// Proportion of the intended size rounded to a thousandth.
        scale: f64,
        /// Width at the authored resolution before crop and fit.
        print_width_px: usize,
        /// Placed picture width, rounded to layout pixels.
        width_px: usize,
        /// Full text width across columns in layout pixels.
        page_width_px: usize,
    },
    /// A numbered caption consists only of its label.
    EmptyCaption {
        /// The actual printed label, with normalized spaces.
        label: String,
    },
    /// An inline object moved, leaving at least two lines of room behind.
    ResourceMoved {
        /// Remaining depth of the source column in rounded layout pixels.
        empty_px: usize,
        /// Same space in millimetres rounded to the nearest tenth.
        empty_mm: f64,
    },
}

impl MediaChange {
    /// Machine-readable content warning kind, as used by the 1.x builder.
    pub fn code(&self) -> &'static str {
        match self {
            Self::RotateIgnoredVertical => "rotateIgnoredVertical",
            Self::VideoWithoutPoster => "videoWithoutPoster",
            Self::VideoWithoutUrl => "videoWithoutUrl",
            Self::VideoUrlInvalid { .. } => "videoUrlInvalid",
            Self::EmptyCaption { .. } => "emptyCaption",
            Self::PictureBelowPrintSize { .. } => "pictureBelowPrintSize",
            Self::ResourceMoved { .. } => "resourceMoved",
        }
    }
}

/// A resource review with source offsets for the current snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaNotice {
    /// Which action or declaration to review.
    pub change: MediaChange,
    /// Resolved catalog key.
    pub resource: Arc<str>,
    /// First mention, caption owner, or the embed that moved.
    pub source: SourceRange,
    /// Zero-based physical page of the mention, caption or vacated column.
    /// An unplaced source at the end of a chapter can have no page.
    pub page: Option<usize>,
}

/// Non-overlapping findings for clients that display both Markdown
/// conversions and media notices. An empty caption appears once in media.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResourceReview {
    /// Table and image conversions in source chapter order.
    pub conversions: Vec<ContentNotice>,
    /// First uses, caption checks and moves in review order.
    pub media: Vec<MediaNotice>,
}

impl Snapshot {
    /// Review pictures, videos and tables in source and placement order.
    /// Includes the empty captions also returned by [Snapshot::content_notices].
    /// The call reads metadata and the retained layout without opening media.
    pub fn media_notices(&self) -> Vec<MediaNotice> {
        self.media_notices_with(&CancellationToken::new()).unwrap_or_default()
    }

    /// Cancellable form of [Snapshot::media_notices].
    pub fn media_notices_with(&self, cancel: &CancellationToken) -> Result<Vec<MediaNotice>> {
        Ok(self.resource_review_with(cancel)?.media)
    }

    /// Review conversions and media together without repeating the
    /// caption scan. This query does not load image or movie bytes.
    pub fn resource_review_with(&self, cancel: &CancellationToken) -> Result<ResourceReview> {
        cancel.check()?;
        let mut out = vec![];
        let mut conversions = vec![];
        self.media_sources(cancel, &mut out, false)?;
        self.print_sizes(cancel, &mut out)?;
        for notice in self.content_notices_with(cancel)? {
            if let ContentChange::EmptyCaption { label } = notice.change {
                out.push(MediaNotice {
                    change: MediaChange::EmptyCaption { label },
                    resource: notice.resource,
                    source: notice.source,
                    page: Some(notice.page),
                });
            } else {
                conversions.push(notice);
            }
        }
        self.media_moves(cancel, &mut out)?;
        out.sort_by_key(|notice| notice.source.chapter);
        Ok(ResourceReview { media: out, conversions })
    }

    // Only the two historical layout codes live in diagnostics. Their
    // slot and resource key are retained by the final pagination pass.
    // Reuse the same source and placement rules as the public review.
    pub(crate) fn locate_media_reports(
        &self,
        records: &mut [crate::Diagnostic],
        media: &[(usize, Arc<str>)],
        cancel: &CancellationToken,
    ) -> Result<()> {
        let mut notices = Vec::new();
        if media.iter().any(|&(i, _)| records[i].code == "rotateIgnoredVertical") {
            self.media_sources(cancel, &mut notices, true)?;
        }
        if media.iter().any(|&(i, _)| records[i].code == "resourceMoved") {
            self.media_moves(cancel, &mut notices)?;
        }
        // A resource can have several inline embeds, each with its own
        // origin. A turn is reported only at the first mention.
        let key =
            |code: &str, source: SourceRange| (source.chapter, (code == "resourceMoved").then_some(source.start.utf8));
        let locations: BTreeMap<_, _> =
            notices.iter().map(|n| ((n.resource.as_ref(), key(n.change.code(), n.source)), n)).collect();
        for (i, id) in media {
            let record = &mut records[*i];
            if let Some(source) = record.source
                && let Some(n) = locations.get(&(id.as_ref(), key(record.code, source)))
            {
                record.source = Some(n.source);
                record.page = n.page;
            }
        }
        Ok(())
    }

    fn media_sources(&self, cancel: &CancellationToken, out: &mut Vec<MediaNotice>, turns_only: bool) -> Result<()> {
        if self.document().resources().is_empty() {
            return Ok(());
        }
        let doc = self.document();
        let vertical = self.styles().page.writing.vertical();
        let mut seen = BTreeSet::new();
        for (chapter, c) in self.chapters.iter().enumerate() {
            seen.clear();
            let mut placed = out.len();
            for (index, b) in c.parsed.blocks().enumerate() {
                cancel.check()?;
                let id = BlockId { chapter, index };
                let mut first = |key: &Arc<str>, span: Option<&crate::markup::Span>| {
                    let resource = doc.resource(key).or_else(|| doc.resource(reference::unprefixed(key)?));
                    let Some(resource) = resource else { return };
                    let spec = resource.metadata();
                    let placement = &spec["placement"];
                    // A section can have a writing direction of its own.
                    let vertical = |id| {
                        let page = self.page_with(id, 0).and_then(|page| self.page(page));
                        page.map_or(vertical, |p| p.writing.vertical())
                    };
                    let ignored = placement["rotate"].is_string()
                        && vertical(id)
                        && placement["rotate"].as_str().is_some_and(|s| !s.is_empty())
                        && !matches!(placement["position"].as_str(), Some("here" | "paragraph"));
                    let movie = if turns_only { None } else { resource.video_declaration() };
                    if !ignored && movie.is_none() || !seen.insert(resource.id()) {
                        return;
                    }
                    let range = match span {
                        None => self.source(id),
                        Some(span) => span
                            .replacement
                            .clone()
                            .or_else(|| b.text.original_range(span.range.clone()))
                            .and_then(|units| self.source_units(id, units)),
                    };
                    let Some(source) = range else { return };
                    let key = if resource.id() == key.as_ref() { key.clone() } else { resource.id().into() };
                    let mut add = |change| out.push(MediaNotice { change, resource: key.clone(), source, page: None });
                    if ignored {
                        add(MediaChange::RotateIgnoredVertical);
                    }
                    if let Some(v) = movie {
                        if !resource.has_video_poster() {
                            add(MediaChange::VideoWithoutPoster);
                        }
                        let url = v["url"].as_str().unwrap_or_default();
                        let service = v["source"].as_str().unwrap_or("file");
                        if service == "file" {
                            if video::file_url(url).is_none() {
                                add(MediaChange::VideoWithoutUrl)
                            }
                        } else if video::parse(url).is_none_or(|a| a.provider != service) {
                            add(MediaChange::VideoUrlInvalid { url: url.into() })
                        }
                    }
                };
                if let BlockKind::Resource(key) = &b.kind {
                    first(key, None);
                }
                for span in b.text.spans.iter() {
                    if let Inline::Reference(key) = &span.role {
                        first(key, Some(span));
                    }
                }
                // A floating destination can lie on a different sheet from
                // its mention. Assign pending ranges to the next body text
                // only once. An unmatched tail stays without a page.
                if placed < out.len()
                    && let Some(loc) = self
                        .locations(id)
                        .iter()
                        .find(|&&loc| self.fragment(loc).is_some_and(|f| !f.floating && !f.hidden))
                {
                    for finding in &mut out[placed..] {
                        finding.page = Some(loc.page);
                    }
                    placed = out.len();
                }
            }
        }
        Ok(())
    }

    /// Whether only boxes set beside the text or floated stand between two
    /// blocks of it. Text runs on from a wrapped box, so one in a later column
    /// took the room that the first block left. A box of the side column or a
    /// floated one takes none.
    fn follows(&self, (page, last): (usize, &Fragment), next: BlockId) -> bool {
        // After a box, the first blocks are those that it holds.
        let boxed = self.block(last.block).is_some_and(|b| matches!(b.kind, BlockKind::Begin(_)));
        let mut depth = i32::from(boxed);
        // A part without a page of its own prints nothing.
        let silent = self.styles().settings["parts"]["page"] == false;
        (last.block.index + 1..next.index).all(|index| {
            let id = BlockId { index, ..next };
            let Some(block) = self.block(id) else { return depth > 0 };
            match &block.kind {
                BlockKind::Begin(name) => {
                    depth += 1;
                    let wrapped = block.attrs.contains_key("wrap");
                    depth > 1
                        || silent && name.as_ref() == "part"
                        || self.locations(id).iter().any(|l| {
                            self.fragment(*l).is_some_and(|f| {
                                let aside = || {
                                    let column = self.page(l.page).and_then(|p| p.columns.get(f.column));
                                    column.is_some_and(|c| c.reserved_for_floats)
                                };
                                let stays = !wrapped || l.page == page && f.column == last.column || aside();
                                f.floating && f.callout.is_some() && stays
                            })
                        })
                }
                BlockKind::End(_) => {
                    depth -= 1;
                    depth >= 0
                }
                // The words of a note are printed at the foot or at the end.
                _ => depth > 0 || block.footnote.is_some(),
            }
        })
    }

    /// Whether the text runs beside an object of the text.
    fn wrapped(&self, f: &Fragment, column: f64) -> bool {
        let doc = self.document();
        let Some(resource) = f.anchor.as_ref().and_then(|id| doc.resource(id)) else { return false };
        let asked = crate::layout::Request::resource(resource.metadata(), resource.placement_in(doc), self.styles());
        asked.is_some_and(|a| a.granted(column, (a.room(column, self.styles()), f.bounds.height), false).is_ok())
    }

    fn crosses(&self, id: &str) -> bool {
        let doc = self.document();
        doc.resource(id).is_some_and(|r| r.placement_in(doc).get("span") == "page")
    }

    fn media_moves(&self, cancel: &CancellationToken, out: &mut Vec<MediaNotice>) -> Result<()> {
        let mut previous: Option<(&Page, &Fragment)> = None;
        for page in self.pages() {
            cancel.check()?;
            if page.composed.is_some() {
                previous = None;
                continue;
            }
            for f in page.fragments.iter().filter(|f| !f.floating && !f.hidden && f.parent.is_none()) {
                let Some((origin, last)) = previous.replace((page, f)) else { continue };
                if f.object.is_none()
                    || f.first_line != 0
                    || origin.index == page.index && last.column == f.column
                    || last.block.chapter != f.block.chapter
                {
                    continue;
                }
                let Some(resource) = &f.anchor else { continue };
                if matches!(f.object.as_deref(), Some(crate::vdt::Object::Table(t)) if t.part.is_some()) {
                    // A table that divides fills its columns as it can.
                    continue;
                }
                if self.crosses(resource) {
                    // One set across the page is a box of the page.
                    continue;
                }
                let Some(source) = self.fragment_source(f) else { continue };
                // A zero-width placement immediately follows its
                // paragraph or box and has no separate source index.
                if source.start != source.end
                    && (!self.follows((origin.index, last), f.block)
                        || !self.block(f.block).is_some_and(|b| matches!(b.kind, BlockKind::Resource(_))))
                {
                    continue;
                }
                let Some(column) = origin.columns.get(last.column) else { continue };
                if column.spanning {
                    continue;
                }
                let style = self.styles();
                let room = origin.writing.depth(column.flow_bounds) - column.used;
                if room < 2. * style.body.text.leading - 0.01 {
                    continue;
                }
                if self.wrapped(f, origin.writing.measure(column.flow_bounds)) {
                    // It moved on to have text beside it, which is told apart.
                    continue;
                }
                let empty_px = room.round() as usize;
                let empty_mm = (room * 254. / style.page.dpi).round() / 10.;
                out.push(MediaNotice {
                    change: MediaChange::ResourceMoved { empty_px, empty_mm },
                    resource: resource.clone(),
                    source,
                    page: Some(origin.index),
                });
            }
        }
        Ok(())
    }
}
