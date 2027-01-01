//! The same editable story drives a DOCX and the reconstruction of a
//! review map discarded by an external editor. Host ids are opaque.
use super::{Writer, flow};
use crate::publication::{ExportOptions, Format, Manuscript, Publication};
use crate::{CancellationToken, Diagnostic, Error, Result, runtime::Job};

/// Chapter key and optional display title as held by the editor.
#[derive(Clone, Debug)]
pub struct ChapterIdentity {
    /// Opaque bookmark origin. This is never interpreted as a file name.
    pub id: String,
    /// Absent and explicitly empty titles remain distinguishable.
    pub title: Option<String>,
}

/// A font choice already made by an editor, including faces that will
/// be supplied by the recipient instead of travelling with the document.
#[derive(Clone, Debug)]
pub struct FontBinding {
    /// Family requested by the publication style.
    pub family: String,
    /// Requested CSS weight.
    pub weight: u16,
    /// Requested slant.
    pub italic: bool,
    /// Family name in Word.
    pub word_family: String,
    /// Use the bold slot of the Word family.
    pub word_bold: bool,
    /// Use the italic slot of the Word family.
    pub word_italic: bool,
}

/// Bind a sequence of in-memory chapters to an editable Word export.
#[derive(Default)]
pub struct Editor {
    /// One identity per input chapter, in source order.
    pub chapters: Vec<ChapterIdentity>,
    /// Optional UTC timestamp including fractional seconds for the trace.
    /// Its date and time must match the publication metadata.
    pub created_at: Option<String>,
    /// Preselected Word families. Empty means to keep the style names.
    pub bindings: Vec<FontBinding>,
    /// Static, named and licensed TrueType faces prepared for Word.
    /// The face descriptor specifies the output family and style slot.
    pub faces: Vec<crate::FontFace>,
    /// Map opaque picture and poster handles to files supplied by the
    /// host. Review data keeps the original handles unchanged.
    pub files: std::collections::BTreeMap<String, std::sync::Arc<str>>,
}

/// Uncompressed review data for rebuilding a missing map without making
/// a ZIP. Includes the original manuscript. Keep it private.
pub struct ReviewParts {
    /// Versioned export map including the source snapshots.
    pub map: serde_json::Value,
    /// Number of pictures used in the review fingerprint.
    pub media: usize,
    /// First fragment ordinal at the start of each chapter.
    pub first_fragments: Vec<usize>,
    /// Contents of the document body, without the body element.
    pub body: String,
    /// Individual footnote elements in reading order.
    pub footnotes: Vec<String>,
    /// Contents of the styles part.
    pub styles: String,
    /// Findings made while writing the story.
    pub diagnostics: Vec<Diagnostic>,
}

impl Editor {
    /// Export the editable book design or a plain review document.
    pub fn export(
        &self,
        source: &Manuscript<'_>,
        format: Format,
        options: &ExportOptions,
        cancel: &CancellationToken,
    ) -> Result<Publication> {
        let mut job = Job { cancel, report: &mut |_| {}, pass: 1 };
        let output = file(source, format, options, &mut job, Some(self))?;
        output.check_size(options.max_bytes)?;
        Ok(output)
    }

    /// Compose an editable story once and let a host paint its vector
    /// previews asynchronously before the archive is closed.
    pub fn prepare(
        &self,
        source: &Manuscript<'_>,
        format: Format,
        options: &ExportOptions,
        cancel: &CancellationToken,
    ) -> Result<super::PreparedDocument> {
        let mut job = Job { cancel, report: &mut |_| {}, pass: 1 };
        let mut writer = editable(source, format, options, &mut job, Some(self))?;
        let mut draft = writer.prepare_package(&source.document().chapters().collect::<Vec<_>>(), &job)?;
        draft.diagnostics = writer.warnings;
        Ok(draft)
    }

    /// Recompute the review parts from the same source and export settings.
    pub fn review(
        &self,
        source: &Manuscript<'_>,
        format: Format,
        options: &ExportOptions,
        cancel: &CancellationToken,
    ) -> Result<ReviewParts> {
        let mut job = Job { cancel, report: &mut |_| {}, pass: 1 };
        let mut writer = editable(source, format, options, &mut job, Some(self))?;
        let styles = writer.settle()?;
        let Some(record) = writer.map_data(&source.document().chapters().collect::<Vec<_>>(), &job)? else {
            return Err(Error::Configuration("a review map requires includeSource".into()));
        };
        let mut body = writer.body;
        if body.starts_with("<w:body>") {
            body.drain(.."<w:body>".len());
        }
        let footnotes = writer.notes.split_inclusive("</w:footnote>").map(str::to_owned).collect();
        Ok(ReviewParts {
            map: record.map,
            first_fragments: record.first,
            media: writer.picture_ids.len(),
            body,
            styles,
            footnotes,
            diagnostics: writer.warnings,
        })
    }

    fn set_identity(&self, writer: &mut Writer<'_>, source: &Manuscript<'_>) -> Result<()> {
        // An empty draft travels as one blank file because the project
        // reader requires at least one source. Never drop actual content.
        let empty = self.chapters.is_empty()
            && source.chapters.len() == 1
            && source.document().chapters().next().is_some_and(|c| c.source.text().is_empty());
        if !empty && self.chapters.len() != source.chapters.len() {
            return Err(Error::Configuration("one Word identity is required per chapter".into()));
        }
        // The temporary project needs a name and a locale. Only publish
        // metadata the editor actually supplied, including intentional blanks.
        writer.meta.title.clone_from(&writer.options.metadata.title);
        writer.meta.creators.clone_from(&writer.options.metadata.creators);
        writer.meta.language.clone_from(&writer.options.metadata.language);
        if let Some(stamp) = &self.created_at {
            let time = writer.meta.modified.trim_end_matches('Z');
            if stamp != &writer.meta.modified
                && !stamp
                    .strip_prefix(time)
                    .and_then(|s| s.strip_prefix('.'))
                    .and_then(|s| s.strip_suffix('Z'))
                    .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            {
                return Err(Error::Configuration("invalid Word creation timestamp".into()));
            }
        }
        Ok(())
    }
}

pub(super) fn editable<'a>(
    source: &Manuscript<'_>,
    format: Format,
    options: &'a ExportOptions,
    job: &mut Job<'_>,
    editor: Option<&'a Editor>,
) -> Result<Writer<'a>> {
    if !matches!(format, Format::Docx | Format::DocxSemantic) {
        return Err(Error::Configuration("expected an editable Word format".into()));
    }
    job.cancel.check()?;
    let cited = source.printed(job.cancel)?;
    let source = cited.as_ref().unwrap_or(source);
    let mut writer = Writer::new(source.document(), source.chapter(0), format, options, editor)?;
    if let Some(editor) = editor {
        editor.set_identity(&mut writer, source)?;
        if editor.chapters.is_empty() {
            return Ok(writer);
        }
    }
    let own = writer.plan_dresses(source)?;
    if let Some(editor) = editor {
        if !writer.plain {
            writer.fonts = super::fonts::Plan::prepared(editor, options, job.cancel)?;
        }
    } else {
        writer.plan_fonts(source.document(), source.fonts, job.cancel)?;
    }
    writer.faces = source.fonts.cloned();
    writer.drawings = flow::local::drawings(source, &mut writer.warnings, job.cancel)?;
    writer.flow(source, &own, job)?;
    Ok(writer)
}

pub(super) fn file(
    source: &Manuscript<'_>,
    format: Format,
    options: &ExportOptions,
    job: &mut Job<'_>,
    editor: Option<&Editor>,
) -> Result<Publication> {
    let mut writer = editable(source, format, options, job, editor)?;
    let bytes = writer.pack(&source.document().chapters().collect::<Vec<_>>(), job)?;
    Ok(Publication {
        format,
        bytes,
        files: vec![],
        diagnostics: writer.warnings,
        weight: None,
        names: Default::default(),
    })
}
