//! Public values returned after an authoring document has been converted.
use super::{Finding, Layout, Map, Result, Serialize, StyleMapping, Value};
use indexmap::IndexMap;
use std::sync::Arc;

/// Optional caller-controlled lookup for a placed file. Neither argument
/// authorizes filesystem or network access. A missing link is recoverable.
pub trait LinkSource {
    /// Look up the original name and URI, returning caller-owned bytes.
    /// Use `Ok(None)` when no file was supplied. `Code::MissingPart`
    /// also records a host failure in the report. Other errors abort the
    /// transaction, including limits, rejected paths and cancellation.
    fn get(&self, name: &str, uri: &str) -> Result<Option<Arc<[u8]>>>;
}
impl<F> LinkSource for F
where
    F: Fn(&str, &str) -> Result<Option<Arc<[u8]>>>,
{
    fn get(&self, name: &str, uri: &str) -> Result<Option<Arc<[u8]>>> {
        self(name, uri)
    }
}
/// An explicitly supplied font file. Its name is metadata, never a path
/// the converter opens.
#[derive(Clone, Debug)]
pub struct FontFile {
    /// File name including any extension.
    pub name: String,
    /// Original font or collection.
    pub bytes: Arc<[u8]>,
}
/// Resources the application makes available for a conversion.
#[derive(Default, Clone, Copy)]
pub struct Assets<'a> {
    /// Resolver for external links. Embedded images are read from the model.
    pub links: Option<&'a dyn LinkSource>,
    /// Additional font files supplied with the publication.
    pub fonts: &'a [FontFile],
}
/// Summary of the differences detected by the converter.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    /// No warning or loss was recorded.
    Faithful,
    /// At least one approximation needs review.
    Approximate,
    /// At least one element cannot be represented.
    Lossy,
}
/// Converted material and distinct finding counts.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    /// Original publication pages.
    pub pages: usize,
    /// Stories contributing text.
    pub stories: usize,
    /// Converted paragraphs.
    pub paragraphs: usize,
    /// UTF-16 units of the counted text, for 1.x interchange.
    pub characters: usize,
    /// Placed pictures.
    pub pictures: usize,
    /// Placed tables.
    pub tables: usize,
    /// Notes of both kinds.
    pub footnotes: usize,
    /// Source hyperlinks encountered.
    pub hyperlinks: usize,
    /// Index entries included.
    pub index_marks: usize,
    /// Generated page designs.
    pub templates: usize,
    /// Distinct informational findings.
    pub info: usize,
    /// Distinct warnings.
    pub warnings: usize,
    /// Distinct losses.
    pub losses: usize,
}

/// Conversion findings, mappings and content totals.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// Findings sorted by severity and reason.
    pub findings: Vec<Finding>,
    /// Highest severity.
    pub verdict: Verdict,
    /// Paragraph mappings.
    pub styles: Vec<StyleMapping>,
    /// Number of elements and findings.
    pub counts: Counts,
}

/// Use of a face in the imported content.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Face {
    /// Style name.
    pub name: String,
    /// CSS numeric weight.
    pub weight: u16,
    /// Slanted design.
    pub italic: bool,
    /// Count of non-edge UTF-16 units.
    pub characters: usize,
    /// Bundled file, if available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// Font family and the styles used in the document.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Font {
    /// Original family name.
    pub family: String,
    /// Faces in descending character count.
    pub styles: Vec<Face>,
}

/// An unresolved linked picture.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MissingLink {
    /// Display name.
    pub name: String,
    /// Original URI.
    pub uri: String,
    /// Number of uses.
    pub uses: usize,
}

/// Editable chapter in the target format.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    /// Chapter label.
    pub title: String,
    /// Enriched Markdown.
    pub markdown: String,
}

/// Editable book before assigning project paths and applying edition defaults.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    /// Display title.
    pub name: String,
    /// Selected locale.
    pub locale: String,
    /// Selected layout strategy.
    pub layout: Layout,
    /// Layout decision.
    pub reason: String,
    /// Extensible Postext configuration.
    pub config: Map<String, Value>,
    /// Reading order of the book.
    pub chapters: Vec<Chapter>,
    /// Project resource definitions.
    pub resources: Vec<Value>,
    /// Owned binary payloads, keyed by project path.
    #[serde(with = "indexmap::map::serde_seq")]
    pub files: IndexMap<String, Arc<[u8]>>,
    /// Typeface inventory.
    pub fonts: Vec<Font>,
    /// Unresolved image links.
    pub missing_links: Vec<MissingLink>,
    /// Fidelity and loss report.
    pub report: Report,
}
