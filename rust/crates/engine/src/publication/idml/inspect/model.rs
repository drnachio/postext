//! Authoring inventory and features that need review on import.
use indexmap::IndexMap;
use serde::Serialize;

/// Document binding side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Binding {
    /// Left binding.
    #[default]
    Left,
    /// Right binding.
    Right,
}

/// A feature or dependency to review when converting an authoring document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AttentionCode {
    /// Nested style rules.
    #[default]
    NestedStyles,
    /// Pattern-based style rules.
    GrepStyles,
    /// Line style rules.
    LineStyles,
    /// Stories composed on paths.
    TextOnPath,
    /// Active visual effects.
    Effects,
    /// Runs with conditions.
    Conditions,
    /// Tracked changes.
    TrackedChanges,
    /// Dynamic variables.
    TextVariables,
    /// Distinct cross-reference sources.
    CrossReferences,
    /// Vertical text.
    VerticalText,
    /// Right-to-left stories.
    RightToLeft,
    /// Linked graphics missing from the package.
    MissingLinks,
    /// Font status other than installed.
    MissingFonts,
    /// Hidden frames and runs.
    HiddenContent,
    /// Stories on the pasteboard.
    PasteboardContent,
    /// Gradient resources.
    Gradients,
    /// Spot ink definitions.
    SpotColours,
    /// Interactive objects.
    Interactive,
    /// Tagged ranges.
    XmlTags,
}

/// A category with at least one occurrence.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Attention {
    /// Feature or dependency.
    pub code: AttentionCode,
    /// Number of occurrences.
    pub count: usize,
}

/// Story counters using the host's UTF-16 convention.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StoryCount {
    /// UTF-16 units of literal strings and variable values.
    pub characters: usize,
    /// Top-level paragraphs.
    pub paragraphs: usize,
    /// Tables, including nested tables.
    pub tables: usize,
    /// Footnotes.
    pub footnotes: usize,
    /// Endnote references.
    pub endnotes: usize,
    /// Editorial notes.
    pub notes: usize,
    /// Index entries.
    pub index_marks: usize,
    /// Inline objects.
    pub anchored: usize,
    /// Variable instances.
    pub variables: usize,
}

/// A distinct page size rounded to a thousandth of a point.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PageSize {
    /// Width in points.
    pub width: f64,
    /// Height in points.
    pub height: f64,
    /// Number of pages.
    pub pages: usize,
}

/// Master spread and its direct uses.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Master {
    /// Master name or ID.
    pub name: String,
    /// Parent name or ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub based_on: Option<String>,
    /// Template pages.
    pub pages: usize,
    /// Top-level objects.
    pub items: usize,
    /// Ordinary pages using this template.
    pub applied_to: usize,
}

/// Layer visibility and usage.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Layer {
    /// Author's name.
    pub name: String,
    /// Visible on the canvas.
    pub visible: bool,
    /// Included in print output.
    pub printable: bool,
    /// Top-level placed items.
    pub items: usize,
}

/// Largest readable story in the document.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MainStory {
    /// Story ID.
    #[serde(rename = "self")]
    pub id: String,
    /// UTF-16 units in its text.
    pub characters: usize,
    /// Top-level paragraphs.
    pub paragraphs: usize,
    /// Placed frames or text paths.
    pub frames: usize,
    /// Distinct ordinary page indexes in ascending order.
    pub pages: Vec<isize>,
}

/// Authored font usage, including a stored status if available.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FontUse {
    /// Declared family.
    pub family: String,
    /// Declared style.
    pub style: String,
    /// UTF-16 units using this face.
    pub characters: usize,
    /// Status recorded by InDesign.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

/// Use of a paragraph style.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ParagraphUse {
    /// Style identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Qualified style name.
    pub path: String,
    /// Paragraphs using it.
    pub paragraphs: usize,
}

/// Use of a character style.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CharacterUse {
    /// Style identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Qualified style name.
    pub path: String,
    /// Runs using it.
    pub runs: usize,
}

/// Use of an object style.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ObjectUse {
    /// Style identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Qualified style name.
    pub path: String,
    /// Placed or inline objects using it.
    pub items: usize,
}

/// Counts of non-reserved swatches.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Swatches {
    /// Process colors.
    pub process: usize,
    /// Named spot colors.
    pub spot: usize,
    /// Tints.
    pub tint: usize,
    /// Named gradients.
    pub gradient: usize,
    /// Mixed inks.
    pub mixed_ink: usize,
}

/// Artwork in the source document.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Pictures {
    /// Number of placed graphics.
    pub total: usize,
    /// Graphics without embedded data.
    pub linked: usize,
    /// Graphics with embedded bytes.
    pub embedded: usize,
    /// Linked graphics with no matching name in the package.
    pub missing: usize,
    /// Format counts, keyed by source name.
    pub formats: IndexMap<String, usize>,
}

/// Authoring inventory and review counts for one document.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// XMP title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// XMP creator.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Numeric version of the writing application.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    /// Ordinary pages.
    pub pages: usize,
    /// Ordinary spreads.
    pub spreads: usize,
    /// Dimensions by frequency.
    pub page_sizes: Vec<PageSize>,
    /// Document uses facing pages.
    pub facing_pages: bool,
    /// Binding side.
    pub binding: Binding,
    /// Page names in order.
    pub page_names: Vec<String>,
    /// Master usage.
    pub masters: Vec<Master>,
    /// Layer usage.
    pub layers: Vec<Layer>,
    /// All stories.
    pub stories: usize,
    /// Visible top-level stories on ordinary pages.
    pub readable_stories: usize,
    /// Longest readable story.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_story: Option<MainStory>,
    /// UTF-16 units of counted text.
    pub characters: usize,
    /// Fonts by use.
    pub fonts: Vec<FontUse>,
    /// Paragraph style usage.
    pub paragraph_styles: Vec<ParagraphUse>,
    /// Character style usage.
    pub character_styles: Vec<CharacterUse>,
    /// Object style usage.
    pub object_styles: Vec<ObjectUse>,
    /// Swatch counts.
    pub swatches: Swatches,
    /// Artwork and links.
    pub pictures: Pictures,
    /// Tables.
    pub tables: usize,
    /// Footnotes.
    pub footnotes: usize,
    /// Endnote references.
    pub endnotes: usize,
    /// Hyperlink definitions.
    pub hyperlinks: usize,
    /// Distinct cross-reference sources.
    pub cross_references: usize,
    /// Bookmarks including descendants.
    pub bookmarks: usize,
    /// Index entries.
    pub index_marks: usize,
    /// Declared index topics.
    pub index_topics: usize,
    /// Anchored objects.
    pub anchored_objects: usize,
    /// Languages in descending text coverage.
    pub languages: Vec<String>,
    /// Authoring features requiring review.
    pub attention: Vec<Attention>,
    /// Reader warnings.
    pub warnings: usize,
}
