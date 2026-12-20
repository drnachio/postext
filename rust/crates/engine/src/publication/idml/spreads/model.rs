//! Source pages, layers of objects, frame threads and media.
use super::super::{
    geometry::{Bounds, Path},
    resources::{Direction, Margins, Properties},
};
use crate::Transform;
use indexmap::IndexMap;
use serde::Serialize;

/// Page or inline object category.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "PascalCase")]
pub enum ItemKind {
    /// Threaded or independent text frame.
    #[default]
    TextFrame,
    /// Rectangle or graphic frame.
    Rectangle,
    /// Ellipse.
    Oval,
    /// Arbitrary path.
    Polygon,
    /// Line.
    GraphicLine,
    /// Nested group.
    Group,
    /// Interactive button.
    Button,
    /// Interactive object with multiple states.
    MultiStateObject,
    /// Form text box.
    TextBox,
    /// Form checkbox.
    CheckBox,
    /// Form radio button.
    RadioButton,
    /// Form combo box.
    ComboBox,
    /// Form list.
    ListBox,
    /// Signature field.
    SignatureField,
    /// EPS text.
    #[serde(rename = "EPSText")]
    EpsText,
    /// Embedded HTML.
    HtmlItem,
    /// Unknown page item.
    Other,
}
impl ItemKind {
    /// Classify a local XML element name.
    pub fn parse(tag: &str) -> Option<Self> {
        Some(match tag {
            "TextFrame" => Self::TextFrame,
            "Rectangle" => Self::Rectangle,
            "Oval" => Self::Oval,
            "Polygon" => Self::Polygon,
            "GraphicLine" => Self::GraphicLine,
            "Group" => Self::Group,
            "Button" => Self::Button,
            "MultiStateObject" => Self::MultiStateObject,
            "TextBox" => Self::TextBox,
            "CheckBox" => Self::CheckBox,
            "RadioButton" => Self::RadioButton,
            "ComboBox" => Self::ComboBox,
            "ListBox" => Self::ListBox,
            "SignatureField" => Self::SignatureField,
            "EPSText" => Self::EpsText,
            "HtmlItem" => Self::HtmlItem,
            "Other" => Self::Other,
            _ => return None,
        })
    }
}

/// Placed content type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "PascalCase")]
pub enum GraphicKind {
    /// Bitmap image.
    #[default]
    Image,
    /// PDF.
    #[serde(rename = "PDF")]
    Pdf,
    /// Encapsulated PostScript.
    #[serde(rename = "EPS")]
    Eps,
    /// SVG image.
    #[serde(rename = "SVG")]
    Svg,
    /// Windows metafile.
    #[serde(rename = "WMF")]
    Wmf,
    /// PICT image.
    #[serde(rename = "PICT")]
    Pict,
    /// Page imported from another document.
    ImportedPage,
    /// Video.
    Movie,
    /// Audio.
    Sound,
    /// Other artwork.
    Graphic,
}
impl GraphicKind {
    /// Classify a local XML element name.
    pub fn parse(tag: &str) -> Option<Self> {
        Some(match tag {
            "Image" => Self::Image,
            "PDF" => Self::Pdf,
            "EPS" => Self::Eps,
            "SVG" => Self::Svg,
            "WMF" => Self::Wmf,
            "PICT" => Self::Pict,
            "ImportedPage" => Self::ImportedPage,
            "Movie" => Self::Movie,
            "Sound" => Self::Sound,
            "Graphic" => Self::Graphic,
            _ => return None,
        })
    }
}

/// Page side relative to the spine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    /// No facing page.
    #[default]
    Single,
    /// Left-hand page.
    Left,
    /// Right-hand page.
    Right,
}

/// Placement of an object in its parent story.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "PascalCase")]
pub enum AnchorPosition {
    /// At the character position.
    #[default]
    InlinePosition,
    /// Above the line.
    AboveLine,
    /// At an authored offset.
    Anchored,
}

/// An authored page. Lengths are in points.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    /// Page identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Printed page name.
    pub name: String,
    /// Bounds in the inner frame.
    pub bounds: Bounds,
    /// Page to spread transform.
    pub transform: Transform,
    /// Applied master spread.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub applied_master: Option<String>,
    /// Transform applied to the master.
    pub master_page_transform: Transform,
    /// Layout grid and page margins.
    pub margins: Margins,
    /// Overridden source item identifiers.
    pub override_list: Vec<String>,
    /// Zero-based number across ordinary spreads, or negative one on a template.
    pub index: isize,
    /// Side relative to the spine.
    pub side: Side,
}

/// Frame settings as written, before merging the object style.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TextFrame {
    /// Parent story identifier.
    pub story: String,
    /// Previous frame in the thread.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous: Option<String>,
    /// Next frame in the thread.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    /// Text columns in the frame.
    pub columns: usize,
    /// Space between columns.
    pub gutter: f64,
    /// Top, left, bottom and right insets.
    pub inset: [f64; 4],
    /// First baseline rule.
    pub first_baseline: String,
    /// Minimum offset.
    pub min_first_baseline: f64,
    /// Vertical alignment.
    pub vertical_justification: String,
    /// Automatic resizing mode.
    pub auto_sizing: String,
    /// Ignore wraps of other objects.
    pub ignore_wrap: bool,
    /// Fixed column width when enabled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column_fixed_width: Option<f64>,
}

/// A reference to a linked file. Reading a link performs no I/O.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    /// Resource URI as written.
    pub uri: String,
    /// InDesign stored state.
    pub stored: String,
    /// Declared link format.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Decoded file name for display and catalog lookup.
    pub name: String,
}

/// An image or media object and its intrinsic geometry.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Graphic {
    /// Source type.
    #[serde(rename = "type")]
    pub kind: GraphicKind,
    /// Graphic identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Graphic to containing frame transform.
    pub transform: Transform,
    /// Bounds before the transform.
    pub bounds: Bounds,
    /// Linked resource.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<Link>,
    /// Embedded bytes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Vec<u8>>,
    /// Declared color space.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space: Option<String>,
    /// Intrinsic horizontal and vertical resolution.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actual_ppi: Option<[f64; 2]>,
    /// Resolution after placement.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effective_ppi: Option<[f64; 2]>,
    /// Page selected in a PDF.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_number: Option<f64>,
    /// Explicit clipping geometry.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clipping_path: Option<Vec<Path>>,
    /// Original properties.
    pub props: Properties,
}

/// An inline or positioned object.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Anchor {
    /// Placement mode.
    pub position: AnchorPosition,
    /// Authored anchoring attributes.
    pub props: IndexMap<String, String>,
}

/// A text exclusion applied by a frame.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Wrap {
    /// Wrapping rule.
    pub mode: String,
    /// Top, left, bottom and right offsets.
    pub offset: [f64; 4],
    /// Affected side.
    pub side: String,
    /// Use inverse region.
    pub inverse: bool,
    /// Explicit contours.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contour: Option<Vec<Path>>,
}

/// A story attached to an object's path.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TextPath {
    /// Story identifier.
    pub story: String,
    /// Path attributes.
    pub props: IndexMap<String, String>,
}

/// One state of a button or interactive object.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct State {
    /// Name given by the author.
    pub name: String,
    /// Selected state.
    pub active: bool,
    /// Contained artwork.
    pub items: Vec<Item>,
}

/// Page item with retained authoring values and nested artwork.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Original attributes and properties.
    #[serde(flatten)]
    pub props: Properties,
    /// Item category.
    pub kind: ItemKind,
    /// Local XML element name.
    pub element: String,
    /// Identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Item name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Object to parent transform.
    pub transform: Transform,
    /// Frame paths in local coordinates.
    pub paths: Vec<Path>,
    /// Owning layer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    /// Local visibility.
    pub visible: bool,
    /// Local editing lock.
    pub locked: bool,
    /// Exclude from print output.
    pub nonprinting: bool,
    /// Applied object style.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object_style: Option<String>,
    /// Frame content category.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    /// Master item replaced here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overrides: Option<String>,
    /// Text frame options.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_frame: Option<Box<TextFrame>>,
    /// First placed graphic.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub graphic: Option<Box<Graphic>>,
    /// Text following a path.
    pub text_paths: Vec<TextPath>,
    /// Ordinary group children.
    pub children: Vec<Item>,
    /// Placement rule in a story.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchored: Option<Box<Anchor>>,
    /// Text wrap settings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wrap: Option<Box<Wrap>>,
    /// Opacity percentage.
    pub opacity: f64,
    /// Non-default blending rule.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend_mode: Option<String>,
    /// Active effects in source rule order.
    pub effects: Vec<String>,
    /// Custom alternative text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alt_text: Option<String>,
    /// Alternative interactive states.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub states: Option<Vec<State>>,
}

/// A horizontal or vertical spread guide.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Guide {
    /// Guide direction.
    pub orientation: Direction,
    /// Ruler coordinate.
    pub location: f64,
}

/// One master or ordinary spread in design-map order.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Spread {
    /// Spread identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// A master spread.
    pub master: bool,
    /// Master name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Master prefix.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_prefix: Option<String>,
    /// Base name of the master.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_name: Option<String>,
    /// Parent master identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub based_on: Option<String>,
    /// Spread to pasteboard transform.
    pub transform: Transform,
    /// Contained pages in source order.
    pub pages: Vec<Page>,
    /// Items from back to front.
    pub items: Vec<Item>,
    /// Spread guides.
    pub guides: Vec<Guide>,
    /// Spread hidden from publication.
    pub hidden: bool,
    /// Include items from masters.
    pub show_master_items: bool,
    /// Number of pages before the binding.
    pub binding_location: usize,
    /// Original package member.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
}

/// Templates followed by ordinary spreads.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Spreads {
    /// Master spreads.
    pub master_spreads: Vec<Spread>,
    /// Ordinary spreads.
    pub spreads: Vec<Spread>,
}
