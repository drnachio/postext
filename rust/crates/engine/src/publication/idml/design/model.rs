//! IDML document resources in design-map order.
use indexmap::IndexMap;
use serde::Serialize;

/// Member names declared by the design map.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Parts {
    /// Swatches, inks and stroke definitions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub graphic: Option<String>,
    /// Font families and faces.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fonts: Option<String>,
    /// Named styles of all five kinds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub styles: Option<String>,
    /// Document, grid and default page preferences.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preferences: Option<String>,
    /// XML tagging vocabulary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<String>,
    /// Backing story for tagged content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backing_story: Option<String>,
    /// Master spreads in design-map order.
    pub master_spreads: Vec<String>,
    /// Document spreads in design-map order.
    pub spreads: Vec<String>,
    /// Story XML member names.
    pub stories: Vec<String>,
}

/// An InDesign dictionary language.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Language {
    /// Dictionary name without the built-in string marker.
    pub name: String,
    /// Corresponding language tag, if recognized.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
}

/// Layer containing spread items.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Layer {
    /// Layer identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Layer name.
    pub name: String,
    /// Content is visible.
    pub visible: bool,
    /// Content is locked.
    pub locked: bool,
    /// Content is printable.
    pub printable: bool,
    /// Ignore wraps from hidden content.
    pub ignore_wrap: bool,
}

/// A numbering section.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    /// Section identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Identifier of the first page.
    pub page_start: String,
    /// Number of pages.
    pub length: usize,
    /// Continue from the previous section.
    pub continue_numbering: bool,
    /// Explicit starting number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_number_start: Option<f64>,
    /// Numbering style as written.
    pub page_number_style: String,
    /// Section prefix.
    pub prefix: String,
    /// Include the prefix in displayed labels.
    pub include_prefix: bool,
    /// Running section marker.
    pub marker: String,
}

/// A reference from an authoring source to a named destination.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Hyperlink {
    /// Hyperlink identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Displayed name.
    pub name: String,
    /// Source identifier.
    pub source: String,
    /// Destination identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
    /// Whether the link is hidden.
    pub hidden: bool,
}

/// A document or story destination.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Destination {
    /// Destination identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Displayed name.
    pub name: String,
    /// Type of destination.
    pub kind: DestinationKind,
    /// External URL, never fetched by the reader.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Referenced internal page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    /// Containing story for a text destination.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub story: Option<String>,
    /// External document path as metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_path: Option<String>,
    /// External page index as recorded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_index: Option<f64>,
}

/// A bookmark in a nested document outline.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    /// Displayed label.
    pub name: String,
    /// Destination identifier.
    pub destination: String,
    /// Child items in source order.
    pub children: Vec<Bookmark>,
}

/// A topic cross-reference.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct IndexReference {
    /// Reference type as written.
    #[serde(rename = "type")]
    pub kind: String,
    /// Target topic identifier.
    pub topic: String,
    /// Optional custom reference text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_text: Option<String>,
}

/// A topic in a hierarchical index.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Topic {
    /// Topic identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Heading for the topic.
    pub name: String,
    /// Sort key.
    pub sort_order: String,
    /// Ancestor names, starting with the root.
    pub path: Vec<String>,
    /// References from the topic.
    pub cross_references: Vec<IndexReference>,
}

/// A named condition on content.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Condition {
    /// Condition identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Condition name.
    pub name: String,
    /// The condition is shown.
    pub visible: bool,
    /// Custom script labels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<IndexMap<String, String>>,
}

/// A saved collection of visibility switches.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ConditionSet {
    /// Condition set identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Condition set name.
    pub name: String,
    /// Visibility by condition ID.
    #[serde(with = "indexmap::map::serde_seq")]
    pub visibility: IndexMap<String, bool>,
}

/// A named text variable.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Variable {
    /// Variable name.
    pub name: String,
    /// Variable type as written.
    #[serde(rename = "type")]
    pub kind: String,
    /// Custom text contents, if specified.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contents: Option<String>,
}

/// One component of a generated cross-reference.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BuildingBlock {
    /// InDesign building block type.
    #[serde(rename = "type")]
    pub kind: String,
    /// Custom text to interpolate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// A named cross-reference format.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceFormat {
    /// Format name.
    pub name: String,
    /// Components in display order.
    pub blocks: Vec<BuildingBlock>,
}

/// Counter policy for a numbered list.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NumberingList {
    /// List identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Displayed name.
    pub name: String,
    /// Continue numbering between stories.
    pub continue_across_stories: bool,
    /// Continue numbering between documents.
    pub continue_across_documents: bool,
}

/// Publication-wide definitions and references from designmap.xml.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DesignMap {
    /// IDML DOM version.
    pub dom_version: String,
    /// Exporter product version from the aid processing instruction.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    /// Original document name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Authoring CMYK profile name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cmyk_profile: Option<String>,
    /// Authoring RGB profile name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rgb_profile: Option<String>,
    /// Language records by ID.
    #[serde(with = "indexmap::map::serde_seq")]
    pub languages: IndexMap<String, Language>,
    /// Layers in source order.
    pub layers: Vec<Layer>,
    /// Page numbering sections.
    pub sections: Vec<Section>,
    /// Hyperlink definitions.
    pub hyperlinks: Vec<Hyperlink>,
    /// Named link destinations.
    #[serde(with = "indexmap::map::serde_seq")]
    pub destinations: IndexMap<String, Destination>,
    /// Document outline.
    pub bookmarks: Vec<Bookmark>,
    /// Index topics by ID.
    #[serde(with = "indexmap::map::serde_seq")]
    pub topics: IndexMap<String, Topic>,
    /// Conditional content definitions.
    #[serde(with = "indexmap::map::serde_seq")]
    pub conditions: IndexMap<String, Condition>,
    /// Saved condition sets.
    pub condition_sets: Vec<ConditionSet>,
    /// Selected condition set ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_condition_set: Option<String>,
    /// Named text variables by ID.
    #[serde(with = "indexmap::map::serde_seq")]
    pub text_variables: IndexMap<String, Variable>,
    /// Cross-reference formats by ID.
    #[serde(with = "indexmap::map::serde_seq")]
    pub cross_reference_formats: IndexMap<String, ReferenceFormat>,
    /// Named numbering policies.
    #[serde(with = "indexmap::map::serde_seq")]
    pub numbering_lists: IndexMap<String, NumberingList>,
    /// Story identifiers in the document attribute.
    pub story_list: Vec<String>,
    /// Member names in the packaging namespace.
    pub parts: Parts,
}

/// Destination family for a hyperlink or bookmark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DestinationKind {
    /// A URL held as text.
    Url,
    /// An internal page.
    Page,
    /// A location inside a story.
    Text,
    /// A paragraph anchor.
    Paragraph,
    /// A page of a different document.
    External,
}
