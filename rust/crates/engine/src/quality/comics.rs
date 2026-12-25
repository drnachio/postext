//! What a comic says that its pages cannot show as written: grids that do
//! not add up, names that lead nowhere and balloons without room.
use crate::{
    BlockId, Snapshot, SourceRange,
    comics::{
        Artwork, Picture, Script,
        lettering::{Catalogue, placement, sheet::ArtNotes},
    },
};
use serde_json::Value;
use std::{collections::BTreeSet, ops::Range, sync::Arc};

/// What is wrong in a comic page, spread or strip. Panels are counted from
/// zero.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ComicConcern {
    /// Part of the `split` that cannot be read.
    SplitSyntax {
        /// What cannot be read.
        message: Arc<str>,
    },
    /// The sizes of a list of the `split` add up to more than the whole.
    SplitOverflow {
        /// Their sum, in percent.
        total: f64,
    },
    /// The `split` has more or fewer cells than there are panels.
    PanelCount {
        /// Panels in the script, without the insets.
        panels: usize,
        /// Cells of the `split`.
        cells: usize,
    },
    /// A line outside the panels or without a speaker.
    StrayText {
        /// The words of the line.
        text: Arc<str>,
    },
    /// A balloon style that the book does not define.
    UnknownBalloonStyle {
        /// Its name.
        style: Arc<str>,
    },
    /// A panel names a picture that is not among the resources.
    UnknownArt {
        /// The name.
        resource: Arc<str>,
    },
    /// The mouth of a speaker is in a part of the picture that may be cut.
    AnchorOutsideSafeArea {
        /// The picture.
        resource: Arc<str>,
        /// The speaker marked on it.
        anchor: Arc<str>,
    },
    /// No picture of the comic marks this speaker.
    UnknownSpeaker {
        /// The name in the script.
        speaker: Arc<str>,
    },
    /// A panel names a box style that the book does not define.
    UnknownBox {
        /// The panel in the script.
        panel: usize,
        /// The name.
        style: Arc<str>,
    },
    /// The Markdown of a text panel is taller than its frame.
    TextOverflow {
        /// The panel in the script.
        panel: usize,
        /// The part without room, in tenths of a millimetre.
        tenths: u32,
    },
    /// The picture does not cover its panel without losing its safe area.
    Letterbox {
        /// The picture.
        resource: Arc<str>,
        /// The panel on the page.
        panel: usize,
    },
    /// A balloon has no place in its panel without a conflict.
    BalloonOverflow {
        /// The panel on the page.
        panel: usize,
        /// What the balloon meets.
        reasons: Vec<&'static str>,
        /// What was tried to make room for it.
        fallbacks: Vec<&'static str>,
    },
}

impl ComicConcern {
    /// The name of the finding in the 1.x report.
    pub fn code(&self) -> &'static str {
        match self {
            Self::SplitSyntax { .. } => "comicSplitSyntax",
            Self::SplitOverflow { .. } => "comicSplitOverflow",
            Self::PanelCount { .. } => "comicPanelCount",
            Self::StrayText { .. } => "comicStrayText",
            Self::UnknownBalloonStyle { .. } => "comicUnknownBalloonStyle",
            Self::UnknownArt { .. } => "comicUnknownArt",
            Self::AnchorOutsideSafeArea { .. } => "comicAnchorOutsideSafeArea",
            Self::UnknownSpeaker { .. } => "comicUnknownSpeaker",
            Self::UnknownBox { .. } | Self::TextOverflow { .. } => "comicPanelFrame",
            Self::Letterbox { .. } => "comicPanelLetterbox",
            Self::BalloonOverflow { .. } => "comicBalloonOverflow",
        }
    }
}

/// One thing to look at in a comic.
#[derive(Clone, Debug, PartialEq)]
pub struct ComicNotice {
    /// What is wrong.
    pub concern: ComicConcern,
    /// The words that ask for it.
    pub source: SourceRange,
    /// Zero-based physical page.
    pub page: Option<usize>,
}

fn ids(list: &Value) -> BTreeSet<&str> {
    list.as_array().into_iter().flatten().filter_map(|v| v["id"].as_str()).filter(|s| !s.is_empty()).collect()
}

/// The names that a script can use.
struct Known<'a> {
    book: &'a Snapshot,
    styles: BTreeSet<&'a str>,
    cast: BTreeSet<&'a str>,
    boxes: BTreeSet<&'a str>,
}

impl Known<'_> {
    fn anchors(&self, id: &str) -> impl Iterator<Item = (Arc<str>, crate::Point)> + use<> {
        // A picture with unreadable marks has already been reported.
        let notes = ArtNotes::lookup(self.book.document(), id).unwrap_or_default();
        notes.anchors.into_iter().map(|a| (a.id, a.mouth))
    }

    /// The findings of the script, in its own offsets.
    fn read(&self, script: &Script, mut tell: impl FnMut(ComicConcern, Range<usize>)) {
        use ComicConcern::*;
        if script.properties.values.contains_key("split") {
            for issue in &script.split.issues {
                let concern = match issue.total {
                    None => SplitSyntax { message: issue.message.as_str().into() },
                    Some(total) => SplitOverflow { total },
                };
                tell(concern, script.split_units(&issue.source));
            }
            let inset = |p: &&crate::comics::Panel| p.properties.values.get("inset").is_some_and(|s| !s.is_empty());
            let panels = script.panels.iter().filter(|p| !inset(p)).count();
            let cells = script.split.tree.panels();
            if panels > 0
                && panels != cells
                && let Some(range) = &script.properties.range
            {
                tell(PanelCount { panels, cells }, 0..range.end + 1);
            }
        }
        let mut outside = BTreeSet::new();
        for panel in &script.panels {
            for item in &panel.items {
                if item.stray {
                    tell(StrayText { text: item.text.value.clone() }, item.source());
                }
                let own = item.style();
                let others = item.styles.iter().map(String::as_str).filter(|s| Some(*s) != own);
                for style in own.into_iter().chain(others).filter(|s| !self.styles.contains(s)) {
                    let end = item.properties.range.as_ref().map_or(item.label.end, |r| r.end);
                    tell(UnknownBalloonStyle { style: style.into() }, item.label.start..end);
                }
            }
            for key in ["art", "pop"] {
                let Some(id) = panel.properties.get(key).filter(|s| !s.is_empty()) else { continue };
                let place = || panel.properties.sources.get(key).unwrap_or(&panel.header).clone();
                let Some(picture) = Picture::lookup(self.book.document(), id) else {
                    tell(UnknownArt { resource: id.into() }, place());
                    continue;
                };
                let art = Artwork { safe_area: picture.safe_area, ..Default::default() };
                for (anchor, _) in self.anchors(id).filter(|a| key == "art" && art.anchor_outside(a.1)) {
                    if outside.insert((picture.id.clone(), anchor.clone())) {
                        tell(AnchorOutsideSafeArea { resource: id.into(), anchor }, place());
                    }
                }
            }
        }
        let named = script.panels.iter().flat_map(|p| ["art", "pop"].map(|k| p.properties.get(k)));
        let marked: BTreeSet<_> =
            named.flatten().filter(|s| !s.is_empty()).flat_map(|id| self.anchors(id)).map(|a| a.0).collect();
        let mut told = BTreeSet::new();
        for item in script.panels.iter().flat_map(|p| &p.items).filter(|_| !marked.is_empty()) {
            if let Some(speaker) = item.speaker()
                && !marked.contains(speaker)
                && !self.cast.contains(speaker)
                && told.insert(speaker)
            {
                tell(UnknownSpeaker { speaker: speaker.into() }, item.label.clone());
            }
        }
        for (i, panel) in script.panels.iter().enumerate() {
            if let Some(style) = panel.properties.get("box").filter(|s| !s.is_empty() && !self.boxes.contains(s)) {
                let place = panel.properties.sources.get("box").unwrap_or(&panel.header).clone();
                tell(UnknownBox { panel: i, style: style.into() }, place);
            }
        }
    }
}

impl Snapshot {
    /// What the comics of a book say that cannot be shown as written: first
    /// the scripts, in their order, then the pages.
    pub fn comic_notices(&self) -> Vec<ComicNotice> {
        let mut out = vec![];
        if self.chapters.iter().all(|c| c.parsed.comics().len() == 0) {
            return out;
        }
        let settings = &self.styles().settings;
        let mut styles = ids(&settings["comics"]["balloonStyles"]);
        styles.extend(Catalogue::BUILT_IN);
        let known = Known {
            book: self,
            styles,
            cast: ids(&settings["comics"]["cast"]),
            boxes: ids(&settings["calloutStyles"]),
        };
        for (chapter, c) in self.chapters.iter().enumerate() {
            for (index, script) in c.parsed.comics() {
                let id = BlockId { chapter, index };
                let page = c.parsed.range(index).and_then(|r| self.page_around(id, r.start));
                known.read(script, |concern, units| {
                    out.extend(self.source_units(id, units).map(|source| ComicNotice { concern, source, page }));
                });
            }
        }
        for page in self.pages() {
            for f in page.fragments.iter() {
                let Some(comic) = f.comic() else { continue };
                let mut tell = |concern, units: Range<usize>| {
                    let source = self.source_units(f.block, units);
                    out.extend(source.map(|source| ComicNotice { concern, source, page: Some(page.index) }));
                };
                for w in &comic.sheet().warnings {
                    let concern = ComicConcern::Letterbox { resource: w.resource.clone(), panel: w.panel };
                    tell(concern, w.source.clone());
                }
                let frames = comic.panel_text().into_iter().flat_map(|t| t.frames.iter());
                for frame in frames.filter(|frame| frame.overflow > 0.5) {
                    let script = self.chapters.get(f.block.chapter).and_then(|c| c.parsed.comic(f.block.index));
                    let panel = comic.sheet().panels.iter().find(|p| p.frame_id == frame.id).and_then(|p| p.panel);
                    let text = panel.zip(script).and_then(|(i, script)| script.panels.get(i)?.text.clone());
                    if let (Some(panel), Some(text)) = (panel, text) {
                        let tenths = (frame.overflow / self.styles().page.dpi * 254.).round() as u32;
                        tell(ComicConcern::TextOverflow { panel, tenths }, text);
                    }
                }
                for (panel, i, conflict) in comic.lettering().conflicts() {
                    let Some(units) = panel.conflict_range(i) else { continue };
                    let concern = ComicConcern::BalloonOverflow {
                        panel: panel.index(),
                        reasons: conflict.detail.reasons.iter().copied().map(placement::Reason::name).collect(),
                        fallbacks: conflict.detail.fallbacks.iter().copied().map(placement::Fallback::name).collect(),
                    };
                    tell(concern, units);
                }
            }
        }
        out
    }
}
