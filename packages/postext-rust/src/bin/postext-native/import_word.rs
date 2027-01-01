//! Ordinary conversion creates a new project. Applying a review requires
//! naming the original project and never falls through to conversion.
mod diff;
mod review;
use crate::{
    Args, Report, Result,
    input::{self, Book},
    output, settings, terminal,
};
use postext::engine::{
    CancellationToken, Limits, Severity,
    publication::word::{
        BookReview, ChapterMode, ImportOptions, WordDocument,
        inspection::{QualityReport, StyleTracking},
    },
};
use serde_json::json;
use std::{path::Path, time::Instant};

fn describe(quality: &QualityReport, report: &Report) {
    report.info(&format!(
        "{}: {} — {}/{} paragraphs styled, {} pictures, {} tables, {} notes",
        terminal::bold("Quality"),
        quality.verdict.as_str(),
        quality.styled,
        quality.paragraphs,
        quality.pictures,
        quality.tables,
        quality.footnotes
    ));
    for f in &quality.findings {
        let severity = match f.severity {
            Severity::Warning => terminal::yellow("warn"),
            _ => terminal::cyan("info"),
        };
        let sample = f.examples.first().map_or_else(String::new, |s| terminal::dim(&format!("  \"{s}\"")));
        report.info(&format!("  {severity} {} ×{}{sample}", f.id, f.count));
    }
}

fn describe_styles(items: &[StyleTracking]) -> Vec<String> {
    items.iter().map(|t| format!("{} {} em", t.style, t.em)).collect()
}

pub fn run(args: &Args, report: &mut Report) -> Result<()> {
    let path = Path::new(&args.inputs[0]);
    let start = Instant::now();
    let data = input::bytes(path, Limits::default().archive_bytes)?;
    if args.inputs.len() == 2 {
        let mut word = BookReview::open(data, &CancellationToken::new())?;
        report.time("read", start);
        return review::apply(&mut word, args, report);
    }
    let word = WordDocument::open(data)?;
    report.time("read", start);
    let start = Instant::now();
    let options = ImportOptions {
        config: settings::read(args)?,
        template: args.get("template").map(input::json_file).transpose()?,
        chapters: if args.get("split") == Some("false") { ChapterMode::Single } else { ChapterMode::Split },
        ..Default::default()
    };
    let seen = word.inspect(&options)?;
    if word.export_id().is_some() || word.map_lost() {
        let file = path.display();
        report.info(&terminal::dim(&format!(
            "{file} was exported by postext: name its book (postext import-docx {file} book/) to apply the edits made in Word; converting it into a new book instead"
        )));
    }
    if args.flag("report") && !args.flag("json") {
        describe(&seen.report, report);
    }
    if args.flag("json") || args.flag("report") {
        report.data["report"] = seen.report.to_value();
    }
    let tracking = seen.tracking;
    if !tracking.applied.is_empty() || !tracking.skipped.is_empty() {
        let applied = describe_styles(&tracking.applied);
        let skipped = describe_styles(&tracking.skipped);
        if !applied.is_empty() {
            report.info(&format!("character spacing from Word styles: {}", applied.join(", ")));
        }
        if !skipped.is_empty() {
            report.info(&format!(
                "character spacing left out (the book sets its own, or has no such style): {}",
                skipped.join(", ")
            ));
        }
        report.data["styleTracking"] = json!({"applied":applied,"skipped":skipped});
    }
    let result = word.import(&options)?;
    for item in &result.skipped_pictures {
        report.warn(json!({"kind":"unsupportedPicture","severity":"warning","message":format!("{item}: EMF, WMF and TIFF pictures are left out")}));
    }
    if result.dropped_heading_notes > 0 {
        report.warn(json!({"kind":"headingNote","severity":"warning","message":format!("{} footnote(s) on headings were dropped",result.dropped_heading_notes)}));
    }
    let base =
        path.file_stem().and_then(|v| v.to_str()).filter(|v| !matches!(*v, "" | "-" | "." | "..")).unwrap_or("book");
    let name = args.get("name").or_else(|| word.title().map(str::trim).filter(|s| !s.is_empty())).unwrap_or(base);
    let doc = result.into_project(name, args.get("locale").unwrap_or("en"), tracking.config)?;
    report.time("convert", start);
    let count = doc.chapter_count();
    report.data["chapters"] = count.into();
    let book = Book { doc, base: base.into(), kind: "folder", chapters: None, sources: Vec::new() };
    let out = Path::new(args.get("out").unwrap_or(base));
    if out == Path::new("-") || input::ext(out) == "postext" {
        output::pack(&book, args, report)?;
    } else {
        output::unpack(&book, args, report)?;
    }
    report.info(&format!("{}, {} resources", terminal::count(count, "chapter"), book.doc.resources().len()));
    Ok(())
}
