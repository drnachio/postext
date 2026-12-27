//! Word design selection and output only. The engine owns OOXML and review data.
use super::{file, settings};
use crate::{Args, Failure, Report, Result, input::Book};
use postext::engine::{CancellationToken, Document, Format, Snapshot};
use std::path::Path;

pub fn publish(book: &Book, doc: &Document, view: Option<&Snapshot>, args: &Args, report: &mut Report) -> Result<()> {
    let mut options = settings(args)?;
    options.word.include_source = args.get("include-source") != Some("false");
    options.metadata.modified = super::pdf::made()?;
    let cancel = CancellationToken::new();
    let result = match (args.word_design(), view) {
        ("facsimile", Some(view)) => view.export_with(Format::DocxFacsimile, &options, &cancel, |_| {})?,
        (variant @ ("semantic" | "formatted"), None) => {
            let format = if variant == "semantic" { Format::DocxSemantic } else { Format::Docx };
            // The widths of the scores come from the pages.
            let engraved = crate::input::engraved(args, doc, report)?;
            let doc = engraved.as_ref().unwrap_or(doc);
            let manuscript = doc.manuscript()?;
            let faces = format == Format::Docx && options.embed_fonts || manuscript.has_lettered_pictures();
            if faces {
                let edition = crate::input::engine(args, doc)?.session(doc.clone())?;
                manuscript.with_fonts(edition.fonts()).export_with(format, &options, &cancel, |_| {})?
            } else {
                manuscript.export_with(format, &options, &cancel, |_| {})?
            }
        }
        _ => return Err(Failure::usage("Invalid Word design or missing composed pages")),
    };
    report.diagnostics(&result.diagnostics);
    let name = format!("{}.docx", book.base);
    let path = Path::new(args.get("out").unwrap_or(&name));
    file(args, report, path, "docx", &result.bytes, view.map(Snapshot::page_count))
}
