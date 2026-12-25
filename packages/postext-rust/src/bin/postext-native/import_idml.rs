//! The command selects a document and authorizes local directories.
//! The Rust reader resolves styles, packages, links and fonts in memory.
mod files;
use crate::{Args, Failure, Report, Result, input, output, terminal};
use postext::engine::{
    CancellationToken, Limits,
    publication::idml::{
        self, Archive, Document,
        import::{Assets, Book, Companions, Conditions, Layout, LinkSource, Options, Severity},
    },
};
use serde_json::json;
use std::{cell::Cell, path::Path, time::Instant};

fn no_package(file: &str) -> Failure {
    Failure::usage(format!("--document names an IDML inside a zipped InDesign package; {file} is no such package"))
}

fn select<'a>(archive: &'a Archive<'_>, file: &str, wanted: Option<&str>) -> Result<&'a str> {
    let documents = archive.documents();
    if documents.first().is_some_and(String::is_empty) {
        if wanted.is_some() {
            return Err(no_package(file));
        }
        return Ok("");
    }
    if documents.is_empty() {
        let detail =
            if archive.indd().is_empty() { String::new() } else { format!(" (only {})", archive.indd().join(", ")) };
        return Err(Failure::new(format!(
            "{file} holds no IDML document{detail}: in InDesign, tick Include IDML in File › Package, or save the document as IDML (File › Export)"
        )));
    }
    if let Some(name) = wanted {
        if let Some(found) = documents.iter().find(|p| p.as_str() == name) {
            return Ok(found);
        }
        return Err(Failure::usage(format!(
            "{file} has no IDML document \"{name}\"; it holds:\n  {}",
            documents.join("\n  ")
        )));
    }
    if documents.len() != 1 {
        return Err(Failure::usage(format!(
            "{file} holds {} IDML documents; name the one to import with --document:\n  {}",
            documents.len(),
            documents.join("\n  ")
        )));
    }
    Ok(&documents[0])
}

fn settings(args: &Args) -> Result<Options> {
    let hidden = args.flag("hidden");
    Ok(Options {
        layout: match args.get("layout") {
            None | Some("auto") => None,
            Some("pages") => Some(Layout::Pages),
            Some("flow") => Some(Layout::Flow),
            _ => return Err(Failure::usage("Expected --layout auto, pages or flow")),
        },
        name: args.get("name").map(String::from),
        locale: args.get("locale").map(String::from),
        hidden_layers: hidden,
        hidden_objects: hidden,
        pasteboard: args.flag("pasteboard"),
        non_printing: args.flag("non-printing"),
        conditions: match args.get("conditions") {
            None | Some("when") => Conditions::When,
            Some("visible") => Conditions::Visible,
            Some("all") => Conditions::All,
            _ => return Err(Failure::usage("Expected --conditions when, visible or all")),
        },
        reject_changes: match args.get("changes") {
            None | Some("accept") => false,
            Some("reject") => true,
            _ => return Err(Failure::usage("Expected --changes accept or reject")),
        },
        master_items: args.get("masters") != Some("false"),
    })
}

fn describe(report: &mut Report, book: &Book, args: &Args) {
    report.data["layout"] = json!(book.layout);
    report.data["reason"] = json!(book.reason);
    report.data["report"] = json!(book.report);
    report.data["fonts"] = json!(book.fonts);
    report.data["missingLinks"] = json!(book.missing_links);
    report.data["chapters"] = json!(book.chapters.len());
    for link in &book.missing_links {
        report.warn(json!({"kind":"idml.link.missing","severity":"warning","message":
            format!("{}: linked picture not found (used {}×); give its folder with --links",link.name,link.uses)}));
    }
    if args.flag("json") {
        return;
    }
    let c = &book.report.counts;
    let layout = if book.layout == Layout::Pages { "composed pages" } else { "a flowing book" };
    let verdict = json!(book.report.verdict);
    let verdict = verdict.as_str().unwrap_or_default();
    report.info(&format!("{}: {verdict}, as {layout} ({})", terminal::bold("Import"), book.reason));
    report.info(&format!(
        "  {} pages, {} stories, {} paragraphs, {} pictures, {} tables, {} notes, {} links",
        c.pages, c.stories, c.paragraphs, c.pictures, c.tables, c.footnotes, c.hyperlinks
    ));
    report.info(&format!("  {} lost, {} approximated, {} noted", c.losses, c.warnings, c.info));
    for f in &book.report.findings {
        if f.severity != Severity::Info || args.flag("report") {
            let sample = f.examples.first().map_or_else(String::new, |s| terminal::dim(&format!("  \"{s}\"")));
            let name = json!(f.severity);
            let name = format!("{:<7}", name.as_str().unwrap_or_default());
            let name = match f.severity {
                Severity::Info => terminal::cyan(&name),
                Severity::Loss => terminal::red(&name),
                _ => terminal::yellow(&name),
            };
            report.info(&format!("  {name} {} ×{}: {}{sample}", f.id, f.count, f.message));
        }
    }
    if args.flag("report") {
        for s in &book.report.styles {
            let reason = terminal::dim(&format!("({})", s.reason));
            report.info(&format!(
                "  {}   {} ×{} → {} {reason}",
                terminal::dim("style"),
                s.style,
                s.paragraphs,
                s.target
            ));
        }
    }
    let mut fonts = vec![];
    for f in &book.fonts {
        let styles: Vec<_> = f.styles.iter().map(|s| s.name.as_str()).collect();
        fonts.push(format!("{} ({})", f.family, styles.join(", ")));
    }
    if !fonts.is_empty() {
        report.info(&format!("  fonts the book needs: {}", fonts.join("; ")));
    }
}

pub(super) fn run(args: &Args, report: &mut Report) -> Result<()> {
    let file = args.inputs[0].as_str();
    let path = Path::new(file);
    let cancel = CancellationToken::new();
    let start = Instant::now();
    if file != "-" && !path.exists() {
        return Err(Failure::new(format!("No such file: {file}")));
    }
    let data = input::bytes(path, Limits::default().archive_bytes)?;
    // The choice is made before a document is read.
    if args.get("document").is_some() && !data.starts_with(b"PK") {
        return Err(no_package(file));
    }
    let fail = |e: idml::Error| Failure::new(format!("{file}: {e}"));
    let archive = Archive::open(&data).map_err(fail)?;
    let member = select(&archive, file, args.get("document"))?;
    let options = settings(args)?;
    let remaining = Cell::new(Limits::default().total_bytes);
    let given = files::Pictures::from_args(args, &remaining)?;
    let nearby = files::Pictures::beside(path, &remaining);
    report.time("read", start);
    let start = Instant::now();
    let book = if member.is_empty() {
        let resolve = |name: &str, uri: &str| match given.get(name, uri)? {
            None => nearby.get(name, uri),
            item => Ok(item),
        };
        let doc = Document::read(&data).map_err(fail)?;
        doc.import_with(&options, Assets { links: Some(&resolve), fonts: &[] }, &cancel).map_err(fail)?
    } else {
        let fonts = files::catalogue(args, &remaining)?;
        let companions =
            Companions { preferred: Assets { links: Some(&given), fonts: &fonts }, fallback_links: Some(&nearby) };
        let result = archive
            .import_document_with(member, &options, idml::Limits::default(), companions, &cancel)
            .map_err(fail)?;
        let names = result
            .book
            .config
            .get("customFonts")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|f| f["name"].as_str())
            .collect::<Vec<_>>();
        report.data["package"] = json!({"document":member,"documents":archive.documents(),"fonts":archive.fonts().len(),
            "links":result.package_links,"carriedFonts":names});
        if !args.flag("json") {
            report.info(&format!(
                "{}: {member}, {} and {} in it",
                terminal::bold("Package"),
                terminal::count(result.package_links.len(), "linked picture"),
                terminal::count(archive.fonts().len(), "font file")
            ));
        }
        result.book
    };
    describe(report, &book, args);
    let doc = book.into_project()?;
    report.time("convert", start);
    let base =
        path.file_stem().and_then(|p| p.to_str()).filter(|p| !matches!(*p, "" | "-" | "." | "..")).unwrap_or("book");
    let book = input::Book { doc, kind: "folder", base: base.into(), chapters: None, sources: Vec::new() };
    if args.get("out").is_some_and(|p| input::ext(Path::new(p)) == "postext") {
        output::pack(&book, args, report)?;
    } else {
        output::unpack(&book, args, report)?;
    }
    let resources = book.doc.resources().len();
    report.info(&format!("{}, {resources} resources", terminal::count(book.doc.chapter_count(), "chapter")));
    Ok(())
}
