//! Scholarly interchange from authored text. An article or book can be
//! checked, inspected, archived or saved with separate assets in memory.
//! No identifier is deposited with any service.
mod bits;
mod checks;
mod contrib;
mod crossref;
pub use crossref::{Deposit, crossref_deposit};
mod document;
mod figures;
mod flow;
mod front;
mod inline;
mod metadata;
mod package;
mod prepared;
pub use prepared::Prepared;
mod references;
mod settings;
mod xml;
use crate::{CancellationToken, Companion, Error, Format, Result};
pub use checks::check;
pub use metadata::article_metadata;
pub(crate) use metadata::read as read_article;
use serde_json::Value;

fn validate_path(path: &str) -> Result<()> {
    if path.len() > 65535
        || path.contains(['\\', ':'])
        || path.contains(char::is_control)
        || path.split('/').any(|p| matches!(p, "" | "." | ".."))
    {
        return Err(Error::InvalidPath(path.to_owned()));
    }
    Ok(())
}
/// NLM journal tag set.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum TagSet {
    /// Journal Publishing.
    #[default]
    Publishing,
    /// Journal Archiving and Interchange.
    Archiving,
    /// Article Authoring. Formula markup uses MathML only.
    Authoring,
}
/// Journal interchange grammar.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum JatsVersion {
    /// JATS 1.4 with MathML 3.
    #[default]
    V14,
    /// JATS 1.3 with MathML 3.
    V13,
}
impl JatsVersion {
    /// Literal dtd-version value.
    pub fn version(self) -> &'static str {
        self.key()
    }
}
/// Book interchange grammar.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum BitsVersion {
    /// BITS 2.2, based on JATS 1.4.
    #[default]
    V22,
    /// BITS 2.1, based on JATS 1.3.
    V21,
}
impl BitsVersion {
    /// Literal dtd-version value.
    pub fn version(self) -> &'static str {
        self.key()
    }
}
/// Additional profile-specific editorial conventions.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum Profile {
    /// Shared structural checks.
    #[default]
    General,
    /// PubMed Central checks and full TeX documents.
    Pmc,
    /// SciELO PS affiliations and references.
    Scielo,
}
/// Publication representation of a formula.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum MathMode {
    /// Provide alternatives.
    #[default]
    Both,
    /// Keep the TeX source.
    Tex,
    /// Provide MathML annotated with the TeX.
    MathMl,
}
/// The citation policy is independent of the selected XML representation.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum ReferenceStyle {
    /// Sequence in first-use order, preserving the original native wire contract.
    #[default]
    Numbered,
    /// Apply the edition's CSL configuration, including a custom style.
    Configured,
}
/// Structured and formatted bibliographic reference forms.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum References {
    /// Write both forms when possible.
    #[default]
    Both,
    /// Prefer structured CSL fields.
    Element,
    /// Prefer human-readable citations.
    Mixed,
}
/// Image encoding for companion files.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum FigureFormat {
    /// Preserve original file bytes.
    #[default]
    Original,
    /// Request a PNG image.
    Png,
    /// Request a TIFF image.
    Tiff,
}
/// Delivery archive layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Package {
    /// Article or book XML and all companion files.
    Zip,
    /// Flat PubMed Central package.
    Pmc,
    /// NISO MECA 1.0 package with a manifest.
    Meca,
}
/// Options for one article or book.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Journal vocabulary.
    pub tag_set: TagSet,
    /// Version used by JATS articles.
    pub jats_version: JatsVersion,
    /// Version used by BITS books.
    pub bits_version: BitsVersion,
    /// Additional journal rules.
    pub profile: Profile,
    /// Requested math encoding.
    pub math: MathMode,
    /// Citation encoding.
    pub references: References,
    /// Citation formatting and bibliography order.
    pub reference_style: ReferenceStyle,
    /// Desired image encoding. Unsupported conversions retain the original
    /// and generate a diagnostic.
    pub figure_format: FigureFormat,
    /// The project name is a temporary identifier, not a title supplied by the author.
    pub omit_implicit_title: bool,
    /// Language of the output XML, leaving the authored metadata intact.
    pub language: Option<String>,
    /// Relative folder for companion files, empty for flat output.
    pub asset_dir: String,
}
impl Options {
    /// External public identifier and system URL, with no external reads.
    pub fn doctype(&self, format: Format) -> Result<String> {
        match format {
            Format::Jats => Ok(xml::jats_doctype(self.tag_set, self.jats_version)),
            Format::Bits => Ok(xml::bits_doctype(self.bits_version)),
            _ => Err(Error::Unsupported("expected JATS or BITS".into())),
        }
    }
}

/// A scholarly finding. The path is an XML element path, resource ID or
/// metadata key when available.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Finding {
    /// Stable warning category.
    pub code: &'static str,
    /// Human-readable explanation.
    pub message: String,
    /// Location of the finding.
    pub path: Option<String>,
}

/// A complete submission in memory. Keep the structured metadata when
/// preparing additional deposits or inspecting publication warnings.
#[derive(Debug)]
pub struct Record {
    /// JATS or BITS.
    pub format: Format,
    /// Document with a declaration and document type.
    pub xml: String,
    /// Image and media files named in the document.
    pub assets: Vec<Companion>,
    /// Original resource identifiers in the same order as the assets.
    pub asset_ids: Vec<String>,
    /// Editorial and profile findings.
    pub findings: Vec<Finding>,
    /// Resolved article or book front matter.
    pub metadata: Value,
    /// References in bibliography order as CSL records.
    pub references: Vec<Value>,
    /// Plain paragraphs of the main abstract.
    pub abstract_text: Vec<String>,
}
impl Record {
    /// Move the original XML and sidecars into the general publication API.
    /// The structured record retains more information than the flattened findings.
    pub fn into_publication(self) -> crate::Publication {
        let diagnostics = self
            .findings
            .into_iter()
            .map(|finding| {
                let message = if let Some(path) = finding.path {
                    format!("{} ({path})", finding.message)
                } else {
                    finding.message
                };
                let mut issue = crate::Diagnostic::warning(finding.code, message);
                if finding.code == "xmlInvalid" {
                    issue.severity = crate::Severity::Error;
                }
                issue
            })
            .collect();
        crate::Publication {
            format: self.format,
            bytes: self.xml.into_bytes(),
            files: self.assets,
            diagnostics,
            weight: None,
            names: Default::default(),
        }
    }
    /// Produce one deterministic delivery package. A supplied PDF is
    /// included verbatim. No temporary files are created.
    pub fn package(
        &self,
        kind: Package,
        name: &str,
        pdf: Option<&[u8]>,
        max_bytes: usize,
        cancel: &CancellationToken,
    ) -> Result<Vec<u8>> {
        package::write(self, kind, name, pdf, max_bytes, cancel)
    }
}
