use super::{ContrastOptions, ContrastReport, ReadingOrderIssue, ReferenceIssue};
use crate::{
    CancellationToken, PreflightOptions, PreflightReport, Result, Snapshot, color::OutputTransform, preflight::Check,
};

/// Overrides for a combined accessibility and production review.
#[derive(Clone, Copy, Default)]
pub struct ReviewOptions<'a> {
    /// Request the full configured preflight even for a digital edition.
    pub preflight: bool,
    /// Host-supplied output profile shared by preflight and contrast.
    pub transform: Option<&'a OutputTransform>,
}

/// Findings against one immutable revision of the book.
#[derive(Clone, Debug, PartialEq)]
pub struct Review {
    /// Revision number of the inspected document.
    pub revision: u64,
    /// Press checks, or only office margins for a desktop printer.
    pub preflight: Option<PreflightReport>,
    /// Contrast inventory with approved exceptions.
    pub contrast: ContrastReport,
    /// Author-supplied references that disagree with the book.
    pub references: Vec<ReferenceIssue>,
    /// Possible discontinuities in the accessible reading sequence.
    pub reading_order: Vec<ReadingOrderIssue>,
}
impl Snapshot {
    /// Apply this edition's quality policies without exporting a file.
    pub fn review(&self) -> Result<Review> {
        self.review_with(&ReviewOptions::default(), &CancellationToken::new())
    }

    /// Check a retained revision, using at most one press transform.
    /// No partial report is returned on cancellation or resource failure.
    pub fn review_with(&self, options: &ReviewOptions<'_>, cancel: &CancellationToken) -> Result<Review> {
        cancel.check()?;
        let cfg = &self.styles().settings;
        let print = self.styles().print();
        let press = &cfg["print"]["preflight"];
        let pdf = &cfg["pdfGeneration"];
        let cmyk = print.standard != "none"
            || pdf["forceColorSpace"] == true && pdf["colorSpace"].as_str().unwrap_or("cmyk") == "cmyk";
        let full = options.preflight || cmyk || cfg["page"]["cutLines"]["enabled"] == true;
        let enabled = press["enabled"] != false;
        let needs_profile =
            enabled && full || cfg["contrast"]["enabled"] != false && self.contrast_media(options.preflight).print();
        let owned =
            if needs_profile && options.transform.is_none() { Some(print.transform(self.document())?) } else { None };
        let transform = options.transform.or(owned.as_ref());
        let preflight = if enabled && (full || press["minOfficeMargin"].is_object()) {
            let mut out = self.preflight_with(
                &PreflightOptions { transform, cmyk: Some(cmyk), read_files: full, ..Default::default() },
                cancel,
                |_| {},
            )?;
            if !full {
                out.issues.retain(|i| matches!(i.check, Check::OfficeMargin { .. }));
                out.diagnostics.clear();
            }
            Some(out)
        } else {
            None
        };
        let contrast = self.contrast_with(
            &ContrastOptions { transform, preflight: options.preflight, ..Default::default() },
            cancel,
        )?;
        let references = self.reference_issues_with(cancel)?;
        let reading_order = self.reading_order_issues_with(cancel)?;
        cancel.check()?;
        Ok(Review { revision: self.revision(), preflight, contrast, references, reading_order })
    }
}
