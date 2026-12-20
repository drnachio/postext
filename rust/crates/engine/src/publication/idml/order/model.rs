//! Borrowed story order in source and placed coordinate spaces.
use super::super::{
    geometry::Bounds,
    spreads::{Item, Page, Spread},
    story::Story,
};
use serde::Serialize;

/// Outermost context of an inline frame within the host paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Within {
    /// Body of the paragraph.
    #[default]
    Text,
    /// Footnote or endnote content.
    Footnote,
    /// Editorial annotation.
    Note,
    /// Text or graphic content of a cell.
    Table,
}

/// Aggregate placement flags in the authoring model.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StoryFlags {
    /// Every frame is outside a regular page.
    pub pasteboard: bool,
    /// Every frame is on a hidden layer.
    pub hidden_layer: bool,
    /// Every frame is hidden directly or by a group.
    pub hidden: bool,
    /// Every frame is nonprinting.
    pub nonprinting: bool,
    /// The first frame belongs to a master.
    pub master: bool,
    /// All frames follow paths.
    pub text_path: bool,
    /// No placed frame or reachable parent.
    pub unplaced: bool,
    /// Placed inside another story.
    pub anchored: bool,
    /// Dedicated endnote story.
    pub endnotes: bool,
}

/// Placement of a text frame or path, including inherited visibility.
#[derive(Clone, Copy, Debug)]
pub struct FramePlace<'a> {
    /// Placed object.
    pub item: &'a Item,
    /// Owning spread or master.
    pub spread: &'a Spread,
    /// Page chosen by overlap, if any.
    pub page: Option<&'a Page>,
    /// Document page, or negative one on a template or pasteboard.
    pub page_index: isize,
    /// Envelope in page coordinates.
    pub bounds: Option<Bounds>,
    /// Story follows a path.
    pub text_path: bool,
    /// Hidden by a local or containing object.
    pub hidden: bool,
    /// The first layer in the containing chain is hidden.
    pub hidden_layer: bool,
    /// A containing or local object is nonprinting.
    pub nonprinting: bool,
    /// Outside all pages.
    pub pasteboard: bool,
}
/// An embedded thread, referenced by identity without recursively owning it.
#[derive(Clone, Copy, Debug)]
pub struct Anchor<'a> {
    /// Anchored object.
    pub item: &'a Item,
    /// Host paragraph, zero based.
    pub paragraph: usize,
    /// Context of the inline.
    pub within: Within,
    /// ID of the embedded story for [super::ReadingOrder::get].
    pub story: &'a str,
}
/// An authored story and its resolved placements in thread order.
#[derive(Debug)]
pub struct OrderedStory<'a> {
    /// Original story.
    pub story: &'a Story,
    /// All its frames and paths.
    pub frames: Vec<FramePlace<'a>>,
    /// Category and visibility information.
    pub flags: StoryFlags,
    /// Embedded stories in their source traversal order.
    pub anchored: Vec<Anchor<'a>>,
}
impl<'a> OrderedStory<'a> {
    /// First regular placement or the first frame if none is on a page.
    pub fn first(&self) -> Option<&FramePlace<'a>> {
        self.frames.iter().find(|f| !f.pasteboard).or_else(|| self.frames.first())
    }
}
