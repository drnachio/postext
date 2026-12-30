pub mod cover;
pub mod pdf;
pub mod scholarly;
mod validate;
pub mod word;
use crate::{
    Args, Failure, Report, Result,
    input::{self, Book},
    selection,
};
use postext::engine::{
    CancellationToken, ExportOptions, Format, Limits, Metadata, OpenOptions, Snapshot,
    publication::{
        HtmlVersion, Rasterizer,
        braille::{Code, Grade, MathCode},
        course::{CourseLayout, ScormVersion},
    },
};
use serde_json::json;
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

fn parent(path: &Path) -> &Path {
    path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."))
}

// Never follow an output through a symlink. Persist only finished files.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    if path == Path::new("-") {
        io::stdout().lock().write_all(bytes)?;
        return Ok(());
    }
    let dir = parent(path);
    fs::create_dir_all(dir)?;
    if let Ok(meta) = fs::symlink_metadata(path)
        && !meta.is_file()
    {
        return Err(Failure::new(format!("Refusing to overwrite {}", path.display())));
    }
    let mut tmp = tempfile::Builder::new().prefix(".postext-").tempfile_in(dir)?;
    tmp.write_all(bytes)?;
    tmp.flush()?;
    tmp.persist(path).map_err(|e| Failure::new(format!("Cannot write {} ({})", path.display(), e.error)))?;
    Ok(())
}

/// Write an output, unless it is one of the inputs.
fn store(args: &Args, path: &Path, bytes: &[u8]) -> Result<()> {
    if let Ok(target) = path.canonicalize()
        && args.inputs.iter().any(|src| Path::new(src).canonicalize().ok().as_ref() == Some(&target))
    {
        return Err(Failure::new("Refusing to overwrite a source file"));
    }
    write(path, bytes)
}

/// The colours of a print are those of its pixels.
fn preview(format: Format, options: &ExportOptions) -> Result<()> {
    if options.print_preview && format == Format::Svg {
        return Err(Failure::usage("--print-preview needs a png, jpeg or webp picture"));
    }
    Ok(())
}

pub(crate) fn file(
    args: &Args,
    report: &mut Report,
    path: &Path,
    kind: &str,
    bytes: &[u8],
    pages: Option<usize>,
) -> Result<()> {
    store(args, path, bytes)?;
    let mut record = json!({"kind":kind,"path":path,"bytes":bytes.len()});
    if kind == "docx" {
        record["variant"] = args.word_design().into();
    }
    if let Some(count) = pages {
        record["pages"] = count.into();
    }
    report.output(record);
    Ok(())
}

pub(crate) fn child(root: &Path, relative: &str) -> Result<PathBuf> {
    let mut path = root.to_path_buf();
    for piece in relative.split('/') {
        if matches!(piece, "" | "." | "..")
            || piece.contains(['\\', ':', '\0'])
            || piece.ends_with([' ', '.'])
            || piece.chars().any(|c| c.is_control())
        {
            return Err(Failure::new(format!("Invalid extraction path {relative:?}")));
        }
        path.push(piece);
        if fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_symlink()) {
            return Err(Failure::new(format!("Linked output {}", path.display())));
        }
    }
    Ok(path)
}

pub fn unpack(book: &Book, args: &Args, report: &mut Report) -> Result<()> {
    let dir = Path::new(args.get("out").unwrap_or(&book.base));
    if fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_symlink() || !meta.is_dir()) {
        return Err(Failure::new(format!("Not a project directory {}", dir.display())));
    }
    if dir.exists() && fs::read_dir(dir)?.next().is_some() && !args.flag("force") {
        return Err(Failure::new("Output directory is not empty. Use --force to replace files."));
    }
    let files = book.doc.files()?;
    let mut names = BTreeSet::new();
    for name in files.keys() {
        child(dir, name)?;
        if !names.insert(name.to_lowercase()) {
            return Err(Failure::new(format!("Conflicting portable file name {name}")));
        }
    }
    for (name, data) in &files {
        let path = child(dir, name)?;
        if !args.flag("force") && path.exists() {
            return Err(Failure::new(format!("Duplicate file {name}")));
        }
        write(&path, data)?;
    }
    report.data["files"] = files.len().into();
    report.output(json!({"kind":"folder","path":dir}));
    report.detail(&format!("  {} files", files.len()));
    Ok(())
}

fn thumbnail(book: &Book, args: &Args) -> Result<Vec<u8>> {
    let first = book.doc.select_chapters(&[0])?;
    let view = input::composed(args, first, &mut Report::new(&args.command))?;
    let first = view.page(0).ok_or_else(|| Failure::new("No first page"))?;
    let dpi = 1024. * view.styles().page.dpi / first.bounds.width.max(first.bounds.height);
    let options = ExportOptions { dpi, quality: 85, ..Default::default() };
    Ok(view.export_with(Format::Jpeg, &options, &CancellationToken::new(), |_| {})?.bytes)
}

pub fn pack(book: &Book, args: &Args, report: &mut Report) -> Result<()> {
    let mut doc = book.doc.clone();
    if args.get("auto-thumbnail") != Some("false")
        && doc.chapter_count() > 0
        && !doc.manifest()["thumbnail"].as_str().is_some_and(|s| doc.file(s).is_ok())
        && !doc.file_names()?.contains("thumbnail.jpg")
    {
        let start = Instant::now();
        match thumbnail(book, args) {
            Ok(cover) => {
                let mut files = doc.files()?;
                let mut manifest = doc.manifest().clone();
                manifest["thumbnail"] = "thumbnail.jpg".into();
                files.insert("thumbnail.jpg".into(), cover.into());
                files.insert("preset.json".into(), serde_json::to_vec_pretty(&manifest)?.into());
                doc = OpenOptions::default().from_provider(Arc::new(files))?;
            }
            Err(e) => report.warn(json!({"kind":"cover","message":e.message,"severity":"info"})),
        }
        report.time("cover", start);
    }
    let name = format!("{}.postext", book.base);
    let path = Path::new(args.get("out").unwrap_or(&name));
    file(args, report, path, "postext", &doc.to_bundle()?, None)
}

pub(crate) fn settings(args: &Args) -> Result<ExportOptions> {
    let text = |k| args.get(k).unwrap_or_default().to_owned();
    let mut options = ExportOptions {
        metadata: Metadata {
            title: text("title"),
            identifier: text("identifier"),
            creators: args.list("author").map(str::to_string).collect(),
            language: text("language"),
            date: text("date"),
            publisher: text("publisher"),
            rights: text("rights"),
            description: text("description"),
            ..Default::default()
        },
        cover: args.get("cover").map(|f| input::bytes(Path::new(f), Limits::default().file_bytes)).transpose()?,
        embed_fonts: args.get("embed-fonts") != Some("false"),
        dpi: args.number("dpi", 1., 2400., 150.)?,
        quality: args.number("quality", 1, 100, 90)?,
        print_preview: args.flag("print-preview"),
        ..Default::default()
    };
    if args.command == "idml" {
        use postext::engine::publication::idml::{LineBreaks, Spreads, TextMode};
        options.embed_fonts = args.flag("fonts");
        options.idml.originals = true;
        options.idml.link_images = match args.get("images") {
            None | Some("embed") => false,
            Some("link") => true,
            _ => return Err(Failure::usage("--images takes embed or link")),
        };
        options.idml.line_breaks = match args.get("lines") {
            None | Some("keep") => LineBreaks::Keep,
            Some("reflow") => LineBreaks::Reflow,
            _ => return Err(Failure::usage("--lines takes keep or reflow")),
        };
        options.idml.text = match args.get("text") {
            None | Some("thread") => TextMode::Thread,
            Some("frames") => TextMode::Frames,
            _ => return Err(Failure::usage("--text takes thread or frames")),
        };
        options.idml.spreads = match args.get("spreads") {
            None => Spreads::Auto,
            Some("single") => Spreads::Single,
            Some("facing") => Spreads::Facing,
            _ => return Err(Failure::usage("--spreads takes single or facing")),
        };
        crate::settings::every_version(args)?;
    }
    if args.command == "html" {
        options.side_by_side = match args.get("mode") {
            None | Some("multi") => true,
            Some("single") => false,
            _ => return Err(Failure::usage("--mode takes single or multi")),
        };
    }
    if matches!(args.command.as_str(), "brf" | "pef") {
        options.braille.code = match args.get("code") {
            None => None,
            Some("ueb") => Some(Code::Ueb),
            Some("es") => Some(Code::Spanish),
            Some("fr") => Some(Code::French),
            _ => return Err(Failure::usage("--code takes ueb, es or fr")),
        };
        options.braille.grade = match args.get("grade") {
            None => None,
            Some("1") => Some(Grade::Uncontracted),
            Some("2") => Some(Grade::Contracted),
            _ => return Err(Failure::usage("--grade takes 1 or 2")),
        };
        options.braille.math_code = match args.get("math-code") {
            None => None,
            Some("nemeth") => Some(MathCode::Nemeth),
            Some("latex") => Some(MathCode::Latex),
            _ => return Err(Failure::usage("--math-code takes nemeth or latex")),
        };
        let dimension =
            |k| args.get(k).map(|_| args.number(k, f64::MIN, f64::MAX, 0.).map(|n| n.round() as usize)).transpose();
        options.braille.cells_per_line = dimension("cells")?;
        options.braille.lines_per_page = dimension("lines")?;
        options.braille.duplex = args.flag("duplex");
    }
    if args.command == "scorm" {
        options.course.version = match args.get("scorm-version").unwrap_or("2004") {
            "1.2" => ScormVersion::V12,
            "2004" => ScormVersion::V2004,
            _ => return Err(Failure::usage("--scorm-version takes 1.2 or 2004")),
        };
        if args.get("passing-score").is_some() {
            options.course.passing_score = Some(args.number("passing-score", 0., 100., 0.)?);
        }
        if args.get("layout") == Some("fixed") {
            options.course.layout = CourseLayout::Fixed;
        }
    }
    Ok(options)
}

pub fn logical(book: &Book, doc: &postext::engine::Document, args: &Args, report: &mut Report) -> Result<()> {
    let mut options = settings(args)?;
    let pef = args.command == "pef" || args.get("out").is_some_and(|s| input::ext(Path::new(s)) == "pef");
    let ext = args.get("format").unwrap_or(if pef { "pef" } else { "brf" });
    if !matches!(ext, "brf" | "pef") {
        return Err(Failure::usage("--format takes brf or pef"));
    }
    if ext == "brf" && options.braille.duplex {
        return Err(Failure::usage("--duplex needs PEF output"));
    }
    let name = format!("{}.{ext}", book.base);
    let path = Path::new(args.get("out").unwrap_or(&name));
    // PEF is dated the day it is made, unless a date is given.
    if ext == "pef" && options.metadata.date.is_empty() {
        options.metadata.date = pdf::made()?[..10].into();
    }
    let edition = doc.manuscript()?.braille(&options)?;
    report.diagnostics(doc.diagnostics());
    report.diagnostics(&edition.diagnostics);
    let s = edition.settings;
    report.data["book"] = json!({"name":doc.name(),"locale":doc.locale(),"chapters":doc.chapter_count()});
    report.data["braille"] = json!({"code":s.code.key(),"grade":if s.grade==Grade::Contracted {2}else{1},
        "cellsPerLine":s.cells_per_line,"linesPerPage":s.lines_per_page,"mathCode":if s.math_code==MathCode::Nemeth{"nemeth"}else{"latex"}});
    let bytes = if ext == "brf" { edition.to_brf()? } else { edition.to_pef(&options)?.into_bytes() };
    file(args, report, path, ext, &bytes, Some(edition.pages.len()))
}

/// The versions of a book in one page, and the one that it opens with.
pub struct Versions<'a> {
    pub all: &'a [HtmlVersion<'a>],
    pub initial: Option<&'a str>,
}

pub fn publish(book: &Book, view: &Snapshot, args: &Args, report: &mut Report) -> Result<()> {
    written(book, view, None, args, report)
}

pub fn written(
    book: &Book,
    view: &Snapshot,
    versions: Option<Versions<'_>>,
    args: &Args,
    report: &mut Report,
) -> Result<()> {
    let mut options = settings(args)?;
    if args.command == "pdf" {
        pdf::configure(&mut options, args)?;
    }
    if matches!(args.command.as_str(), "image" | "images") {
        return images(book, view, None, args, report, options);
    }
    if args.command == "cover" {
        return cover::publish(book, view, args, report);
    }
    if args.command == "epub" {
        options.metadata.modified = pdf::made()?;
    }
    if args.command == "epub" && options.cover.is_none() {
        options.cover = cover::front(book, view, args, report).map(Into::into);
    }
    let fixed = match args.get("layout") {
        Some("fixed") => true,
        Some("reflowable") => false,
        None => args.command != "scorm",
        _ => return Err(Failure::usage("--layout takes fixed or reflowable")),
    };
    let (format, ext) = match args.command.as_str() {
        "pdf" => (Format::Pdf, "pdf"),
        "idml" => (Format::Idml, "idml"),
        "html" => (if fixed { Format::Html } else { Format::HtmlReflowable }, "html"),
        "epub" => (if fixed { Format::EpubFixed } else { Format::Epub }, "epub"),
        "scorm" => (Format::Scorm, "zip"),
        _ => return Err(Failure::usage("Unsupported publication format")),
    };
    let name = format!("{}.{ext}", book.base);
    let out = Path::new(args.get("out").unwrap_or(&name));
    // An HTML page goes to the file that `-o` names, or to a folder.
    let single = args.command != "html" || out == Path::new("-") || matches!(input::ext(out).as_str(), "html" | "htm");
    let index = out.join("index.html");
    let path = if single { out } else { &index };
    let folder = match args.get("assets") {
        None => !single,
        Some("embed") => false,
        Some("folder") => true,
        _ => return Err(Failure::usage("--assets takes embed or folder")),
    };
    if folder && path == Path::new("-") {
        return Err(Failure::usage("--assets folder needs an output folder, not stdout"));
    }
    let cancel = CancellationToken::new();
    let mut publication = match versions {
        Some(v) => HtmlVersion::publish(v.all, v.initial, format, &options, &cancel, |_| {})?,
        None => view.export_with(format, &options, &cancel, |_| {})?,
    };
    if folder {
        publication.detach("assets")?;
    }
    report.diagnostics(&publication.diagnostics);
    if !publication.files.is_empty() && path == Path::new("-") {
        return Err(Failure::usage("An export with sidecars needs an output filename"));
    }
    for sidecar in publication.files {
        let dest = child(parent(path), &sidecar.name)?;
        if dest == path {
            return Err(Failure::new("Conflicting publication filenames"));
        }
        file(args, report, &dest, "asset", &sidecar.bytes, None)?;
    }
    file(args, report, path, &args.command, &publication.bytes, Some(view.page_count()))?;
    if args.command == "pdf" && args.flag("validate") {
        validate::pdf(&publication.bytes, &options.pdf.resolved_conformance(view)?, report)?;
    }
    if let Some(weight) = &publication.weight {
        report.weight(weight);
    }
    if let Some(key) = args.get("answer-key") {
        let text = format!("{}\n", serde_json::to_string_pretty(&view.answer_key())?);
        file(args, report, Path::new(key), "answer-key", text.as_bytes(), None)?;
    }
    Ok(())
}

/// Paints the pages that are not as they were in `previous`, whose images
/// are there.
pub fn repaint(book: &Book, view: &Snapshot, previous: &Snapshot, args: &Args, report: &mut Report) -> Result<()> {
    images(book, view, Some(previous), args, report, settings(args)?)
}

fn images(
    book: &Book,
    view: &Snapshot,
    previous: Option<&Snapshot>,
    args: &Args,
    report: &mut Report,
    options: ExportOptions,
) -> Result<()> {
    let single = args.command == "image";
    let spec = if single {
        Some(args.get("page").ok_or_else(|| Failure::usage("Choose a page with --page LABEL or --page '#1'"))?)
    } else {
        args.get("pages")
    };
    let mut pages = selection::select(view, spec)?;
    if single {
        if spec.is_some_and(|s| s.contains([',', '-'])) {
            return Err(Failure::usage("Choose one page or use images --pages"));
        }
        pages.truncate(1);
    }
    let inferred =
        args.get("out").filter(|p| single && *p != "-").map(|v| input::ext(Path::new(v))).unwrap_or_default();
    let (format, extension) = match args.get("format").unwrap_or(&inferred).to_ascii_lowercase().as_str() {
        "" | "png" => (Format::Png, "png"),
        "svg" => (Format::Svg, "svg"),
        "jpg" | "jpeg" => (Format::Jpeg, "jpg"),
        "webp" => (Format::WebP, "webp"),
        _ => return Err(Failure::usage("Choose png, jpeg, webp or svg")),
    };
    let dir = Path::new(args.get("out").unwrap_or("pages"));
    let mut paths = Vec::new();
    let mut seen = BTreeSet::new();
    for page in &pages {
        let path = if single {
            let suffix = selection::file_name("p{label}", page, extension)?;
            report.data["page"] = json!({"position":page.position,"chapter":page.chapter,"label":page.label});
            args.get("out").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(format!("{}-{suffix}", book.base)))
        } else {
            let name = selection::file_name(args.get("pattern").unwrap_or("page-{n:03}"), page, extension)?;
            if !seen.insert(name.to_lowercase()) {
                return Err(Failure::usage("Page pattern names the same file twice"));
            }
            child(dir, &name)?
        };
        paths.push(path);
    }
    let before = previous.map(selection::pages).unwrap_or_default();
    let mut kept = 0;
    if let Some(previous) = previous {
        let stands = |page: &selection::PageRef<'_>, path: &Path| {
            let at = page.position - 1;
            before.get(at).is_some_and(|b| b.label == page.label && b.chapter == page.chapter)
                && previous.page(at) == view.page(at)
                && path.is_file()
        };
        let changed: Vec<bool> = pages.iter().zip(&paths).map(|(page, path)| !stands(page, path)).collect();
        let mut keep = changed.iter();
        pages.retain(|_| *keep.next().unwrap());
        let mut keep = changed.iter();
        paths.retain(|_| *keep.next().unwrap());
        kept = changed.iter().filter(|changed| !**changed).count();
    }
    preview(format, &options)?;
    // A decoded picture is kept for the pages of one painter.
    let jobs = if args.get("jobs").is_some() {
        args.number("jobs", 1usize, 256, 1)?
    } else {
        std::thread::available_parallelism().map_or(1, |n| n.get())
    };
    let next = AtomicUsize::new(0);
    let done: Vec<Mutex<Option<Result<usize>>>> = pages.iter().map(|_| Mutex::new(None)).collect();
    let paint = || -> Option<()> {
        let mut renderer = Rasterizer::new(view);
        let cancel = CancellationToken::new();
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let page = pages.get(at)?;
            let options = ExportOptions { page: page.position - 1, ..options.clone() };
            let run = |renderer: &mut Rasterizer<'_>| {
                let bytes = if format == Format::Svg {
                    view.export_with(format, &options, &cancel, |_| {})?.bytes
                } else {
                    renderer.render(&options, &cancel)?.encode(format, options.quality)?
                };
                if bytes.len() > options.max_bytes {
                    return Err(Failure::new("Image exceeds output budget"));
                }
                store(args, &paths[at], &bytes)?;
                Ok(bytes.len())
            };
            let result = run(&mut renderer);
            if result.is_err() {
                // No other page starts after a failure.
                next.store(pages.len(), Ordering::Relaxed);
            }
            *done[at].lock().ok()? = Some(result);
        }
    };
    std::thread::scope(|scope| {
        for _ in 1..jobs.min(pages.len()) {
            scope.spawn(paint);
        }
        paint();
    });
    report.diagnostics(&view.missing_pictures(pages.iter().map(|p| p.position - 1))?);
    let mut total = 0;
    for (path, result) in paths.iter().zip(done) {
        match result.into_inner().ok().flatten() {
            Some(Ok(bytes)) => {
                let record = json!({"kind":"image","path":path,"bytes":bytes});
                total += bytes as u64;
                if single { report.output(record) } else { report.record(record) }
            }
            Some(Err(failure)) => return Err(failure),
            None => (),
        }
    }
    if !single {
        let name = if extension == "jpg" { "JPEG".into() } else { extension.to_uppercase() };
        let size = crate::terminal::size(total);
        let unchanged = if kept > 0 { format!(", {kept} unchanged") } else { String::new() };
        report.info(&format!("wrote {} {name} images to {} ({size}){unchanged}", paths.len(), dir.display()));
    }
    Ok(())
}
