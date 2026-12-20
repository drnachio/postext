//! Authoring resources. Measurements are in points unless stated otherwise.
use crate::publication::idml::xml::Element;
use indexmap::IndexMap;
use serde::Serialize;

/// Direction of the column grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "PascalCase")]
pub enum Direction {
    /// Horizontal columns.
    #[default]
    Horizontal,
    /// Vertical columns.
    Vertical,
}

/// Native color components with their original scaling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "PascalCase")]
pub enum ColorSpace {
    /// Process ink percentages.
    #[default]
    #[serde(rename = "CMYK")]
    Cmyk,
    /// Red, green and blue on a scale from 0 to 255.
    #[serde(rename = "RGB")]
    Rgb,
    /// CIELAB.
    #[serde(rename = "LAB")]
    Lab,
    /// Hue, saturation and brightness.
    #[serde(rename = "HSB")]
    Hsb,
    /// Ink percentages without a process equivalent.
    MixedInk,
}

/// Printing model of an InDesign color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "PascalCase")]
pub enum ColorModel {
    /// Process color.
    #[default]
    Process,
    /// Dedicated ink.
    Spot,
    /// Printed on all plates.
    Registration,
    /// Combination of inks.
    MixedInkModel,
}

/// InDesign-reserved color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SpecialColor {
    /// Built-in black.
    #[default]
    Black,
    /// Unprinted stock.
    Paper,
    /// All plates.
    Registration,
    /// Hidden reserved ink.
    Reserved,
}

/// Direction of a gradient.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "PascalCase")]
pub enum GradientKind {
    /// Gradient along a line.
    #[default]
    Linear,
    /// Radial gradient.
    Radial,
}

/// Shape of a stroke style.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StrokeKind {
    /// Continuous stroke.
    #[default]
    Solid,
    /// Repeated dash and gap pattern.
    Dashed,
    /// Repeated dots.
    Dotted,
    /// Parallel stripes.
    Striped,
    /// A different InDesign stroke.
    Other,
}

/// Family used when resolving a style identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StyleKind {
    /// Paragraph style.
    #[default]
    Paragraph,
    /// Character style.
    Character,
    /// Object style.
    Object,
    /// Table style.
    Table,
    /// Table cell style.
    Cell,
}

/// Automatic character styling rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NestedKind {
    /// Delimited range.
    #[default]
    Nested,
    /// Line-count rule.
    Line,
    /// GREP expression.
    Grep,
}

/// Direct attributes and property subtrees of one IDML record.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Properties {
    /// Original attribute values.
    pub attrs: IndexMap<String, String>,
    /// Named properties retaining XML child order.
    pub properties: IndexMap<String, Element>,
}

/// Page margins and custom column positions.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Margins {
    /// Top inset.
    pub top: f64,
    /// Bottom inset.
    pub bottom: f64,
    /// Left inset.
    pub left: f64,
    /// Right inset.
    pub right: f64,
    /// Column count.
    pub column_count: usize,
    /// Distance between columns.
    pub column_gutter: f64,
    /// Pairs of positions from the left margin.
    pub columns_positions: Vec<f64>,
    /// Column direction.
    pub column_direction: Direction,
}

/// Distances outside a page.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Edges {
    /// Top distance.
    pub top: f64,
    /// Bottom distance.
    pub bottom: f64,
    /// Inside or left distance.
    pub inside: f64,
    /// Outside or right distance.
    pub outside: f64,
}

/// Baseline grid preferences.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Grid {
    /// Distance to the first line.
    pub start: f64,
    /// Distance between lines.
    pub division: f64,
    /// Start coordinate reference.
    pub relative_to: String,
    /// Authoring grid is visible.
    pub shown: bool,
}

/// Document page, margin and grid defaults.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    /// Default page width.
    pub page_width: f64,
    /// Default page height.
    pub page_height: f64,
    /// Pages face one another.
    pub facing_pages: bool,
    /// Right-bound publication.
    pub right_to_left: bool,
    /// Bleed distances.
    pub bleed: Edges,
    /// Slug distances.
    pub slug: Edges,
    /// Document intent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intent: Option<String>,
    /// Number assigned to the first page.
    pub start_page_number: f64,
    /// Default column direction.
    pub column_direction: Direction,
    /// Baseline grid definition.
    pub baseline_grid: Grid,
    /// Default page margins.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub margins: Option<Margins>,
    /// Raw preferences in the package, if present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub all: Option<IndexMap<String, Properties>>,
}

/// An authoring font reference, independent of installed fonts.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Font {
    /// Font family.
    pub family: String,
    /// Font style.
    pub style: String,
    /// PostScript identifier of this face.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub post_script_name: Option<String>,
    /// Full font name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_name: Option<String>,
    /// InDesign font type.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub font_type: Option<String>,
    /// Availability recorded in the document.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

/// Alternate ink definition.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Alternate {
    /// Color space.
    pub space: ColorSpace,
    /// Original component values.
    pub value: Vec<f64>,
}

/// A named process or spot color.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Color {
    /// Printing model.
    pub model: ColorModel,
    /// Native color space.
    pub space: ColorSpace,
    /// Original component values.
    pub value: Vec<f64>,
    /// Visible in the author's palette.
    pub visible: bool,
    /// Built-in color identity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub special: Option<SpecialColor>,
    /// Alternate representation of this ink.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alternate: Option<Alternate>,
    /// Script label, including print finish metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<IndexMap<String, String>>,
}

/// A percentage of a base swatch.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Tint {
    /// Base swatch reference.
    pub base: String,
    /// Percentage.
    pub tint: f64,
}

/// Gradient stop.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Stop {
    /// Swatch reference.
    pub color: String,
    /// Position along the gradient.
    pub location: f64,
    /// Transition midpoint.
    pub midpoint: f64,
}

/// A vector gradient.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Gradient {
    /// Linear or radial construction.
    #[serde(rename = "type")]
    pub kind: GradientKind,
    /// Stops in source order.
    pub stops: Vec<Stop>,
}

/// Ink names, shares and original process equivalent.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MixedInk {
    /// Ink identifiers.
    pub inks: Vec<String>,
    /// Shares in percent.
    pub values: Vec<f64>,
    /// Color space of the process equivalent.
    pub space: ColorSpace,
    /// Components of the process equivalent.
    pub value: Vec<f64>,
}

/// Swatch with its own authoring identifier.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Swatch {
    /// Swatch identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Displayed name.
    pub name: String,
    /// Paint definition.
    #[serde(flatten)]
    pub paint: Paint,
}

/// A named or custom stroke.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StrokeStyle {
    /// Stroke identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Displayed name.
    pub name: String,
    /// Stroke construction.
    pub kind: StrokeKind,
    /// Custom dash and gap sequence.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dash_array: Option<Vec<f64>>,
}

/// A nested, line or GREP style applied by the authoring application.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NestedStyle {
    /// Rule type.
    pub kind: NestedKind,
    /// Character style applied to the range.
    pub character_style: String,
    /// GREP expression.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
    /// Nested style delimiter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delimiter: Option<String>,
    /// Number of repetitions or lines.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repetition: Option<f64>,
    /// Apply the style through the delimiter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inclusive: Option<bool>,
}

/// An authoring style with its direct property values.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Style {
    /// Style family.
    pub kind: StyleKind,
    /// Style identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Local name without group prefixes.
    pub name: String,
    /// Containing group names, outermost first.
    pub groups: Vec<String>,
    /// Resolved parent style identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub based_on: Option<String>,
    /// Built-in root style of the family.
    pub root: bool,
    /// Automatic styling rules.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nested: Option<Vec<NestedStyle>>,
    /// Unmerged attributes and property values.
    #[serde(flatten)]
    pub props: Properties,
}

/// All five style families, in package order.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Styles {
    /// Paragraph styles.
    #[serde(with = "indexmap::map::serde_seq")]
    pub paragraph: IndexMap<String, Style>,
    /// Character styles.
    #[serde(with = "indexmap::map::serde_seq")]
    pub character: IndexMap<String, Style>,
    /// Object styles.
    #[serde(with = "indexmap::map::serde_seq")]
    pub object: IndexMap<String, Style>,
    /// Table styles.
    #[serde(with = "indexmap::map::serde_seq")]
    pub table: IndexMap<String, Style>,
    /// Table cell styles.
    #[serde(with = "indexmap::map::serde_seq")]
    pub cell: IndexMap<String, Style>,
}

/// Typed resources shared across spreads and stories.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Resources {
    /// Page and grid preferences.
    pub preferences: Preferences,
    /// Swatches keyed by ID.
    #[serde(with = "indexmap::map::serde_seq")]
    pub swatches: IndexMap<String, Swatch>,
    /// Stroke definitions keyed by ID.
    #[serde(with = "indexmap::map::serde_seq")]
    pub stroke_styles: IndexMap<String, StrokeStyle>,
    /// Referenced font faces.
    pub fonts: Vec<Font>,
    /// Named styles and groups.
    pub styles: Styles,
}

/// A swatch does not necessarily reduce to a color or single plate.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Paint {
    /// Plain process or spot color.
    Color(Color),
    /// Percentage tint.
    Tint(Tint),
    /// Vector gradient with stop references.
    Gradient(Gradient),
    /// Combination of multiple inks.
    MixedInk(MixedInk),
    /// Explicit unpainted swatch.
    #[default]
    None,
}
