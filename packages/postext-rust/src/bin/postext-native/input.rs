mod system_fonts;

use crate::{Args, Failure, Report, Result, args, loose};
use postext::engine::{CancellationToken, Document, Engine, FontDescriptor, Limits, OpenOptions, Session, Snapshot};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

pub type Files = BTreeMap<String, Arc<[u8]>>;

pub struct Book {
    pub doc: Document,
    pub kind: &'static str,
    pub base: String,
    pub chapters: Option<Vec<usize>>,
    pub sources: Vec<String>,
}

pub fn bytes(path: &Path, max: usize) -> Result<Arc<[u8]>> {
    let mut buffer = Vec::new();
    if path == Path::new("-") {
        io::stdin().lock().take(max as u64 + 1).read_to_end(&mut buffer)?;
    } else {
        let file = fs::File::open(path).map_err(|e| Failure::new(format!("{} ({e})", path.display())))?;
        let meta = file.metadata()?;
        if !meta.is_file() || meta.len() > max as u64 {
            return Err(Failure::new(format!("Not a bounded file {}", path.display())));
        }
        file.take(max as u64 + 1).read_to_end(&mut buffer)?;
    }
    if buffer.len() > max {
        return Err(Failure::new(format!("{} exceeds input limit", path.display())));
    }
    Ok(buffer.into())
}

pub fn json_file(path: &str) -> Result<Value> {
    let data = bytes(Path::new(path), Limits::default().manifest_bytes)?;
    serde_json::from_slice(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data))
        .map_err(|e| Failure::new(format!("Invalid JSON in {path} ({e})")))
}

pub fn ext(path: &Path) -> String {
    path.extension().and_then(|s| s.to_str()).unwrap_or_default().to_ascii_lowercase()
}

fn project_only(path: &str) -> bool {
    path.starts_with("source/")
        || path.ends_with(".py")
        || matches!(path, "resources.json" | "chapters.json" | "report.md" | "roles.json")
        || (!path.contains('/') && path.starts_with("layouts.") && path.ends_with(".json"))
}

pub fn tree(root: &Path, project: bool) -> Result<BTreeMap<String, PathBuf>> {
    let mut pending = vec![root.to_path_buf()];
    let mut paths = BTreeMap::new();
    let mut visited = 0;
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).map_err(|e| Failure::new(format!("{} ({e})", dir.display())))? {
            let item = entry?;
            let path = item.path();
            let name = item.file_name().into_string().map_err(|_| Failure::new("Invalid UTF-8 filename"))?;
            if name.starts_with('.') || matches!(name.as_str(), "node_modules" | "__pycache__") {
                continue;
            }
            if name.contains(['\\', ':']) {
                return Err(Failure::new(format!("Invalid project filename {name:?}")));
            }
            let relative = path.strip_prefix(root).unwrap().to_str().unwrap().replace(std::path::MAIN_SEPARATOR, "/");
            if project && (relative == "source" || project_only(&relative)) {
                continue;
            }
            visited += 1;
            if visited > Limits::default().files {
                return Err(Failure::new("Input file count limit exceeded"));
            }
            let ty = item.file_type()?;
            if ty.is_dir() {
                pending.push(path);
            } else if ty.is_file() {
                paths.insert(relative, path);
            } else {
                return Err(Failure::new(format!("Unsupported link or special file {}", path.display())));
            }
        }
    }
    Ok(paths)
}

pub fn insert(files: &mut Files, name: String, data: Arc<[u8]>, remaining: &mut usize) -> Result<()> {
    let limits = Limits::default();
    if data.len() > limits.file_bytes || data.len() > *remaining || files.len() >= limits.files {
        return Err(Failure::new("Project exceeds input budget"));
    }
    *remaining -= data.len();
    if files.insert(name.clone(), data).is_some() {
        return Err(Failure::new(format!("Duplicate file {name}")));
    }
    Ok(())
}

pub fn fonts(dir: &str, mut add: impl FnMut(&str, FontDescriptor, Arc<[u8]>) -> Result<()>) -> Result<()> {
    let mut budget = Limits::default().total_bytes;
    for (name, path) in tree(Path::new(dir), false)? {
        if matches!(ext(&path).as_str(), "ttf" | "otf" | "woff2") {
            let bytes = bytes(&path, budget.min(128 << 20))?;
            budget -= bytes.len();
            let descriptor =
                FontDescriptor::inspect(bytes.clone(), 0).map_err(|e| Failure::new(format!("{name} ({e})")))?;
            add(&name, descriptor, bytes)?;
        }
    }
    Ok(())
}

/// A face from a folder outside the book. A publication can carry it when the
/// file names an open licence and the book does not keep the family to itself.
fn outside(doc: &Document, face: FontDescriptor, data: &Arc<[u8]>) -> FontDescriptor {
    let mut fonts = doc.config()["customFonts"].as_array().into_iter().flatten();
    let own = |name: &str| name.trim().eq_ignore_ascii_case(&face.family);
    let closed = fonts.any(|font| font["redistributable"] == false && font["name"].as_str().is_some_and(own));
    if closed { face } else { face.with_stated_licence(data.clone()) }
}

/// The engine of a run, with the fonts that `doc` can ask for.
pub fn engine(args: &Args, doc: &Document) -> Result<Engine> {
    let mut library = postext::engine::FontLibrary::new();
    library.set_matching(postext::engine::FontMatching::Css);
    for dir in args.list("font-dir") {
        fonts(dir, |_, desc, data| {
            library.register(outside(doc, desc, &data), data)?;
            Ok(())
        })?;
    }
    if args.flag("system-fonts") {
        system_fonts::add(&mut library, doc);
    }
    crate::fonts::add(args, doc, &mut library)?;
    library.add_fallbacks(&postext::engine::FontLibrary::bundled()?);
    postext::engine::set_worker_limit(match args.get("threads") {
        // Several versions at once already use the machine.
        None if args.command != "images" && args.number("jobs", 1usize, 256, 1)? > 1 => 1,
        None | Some("auto") => 0,
        Some(_) => args.number("threads", 1usize, 256, 1)?,
    });
    Ok(Engine::with_fonts(library))
}

/// The pages of a composition with the notes of its scores. A score that
/// cannot be drawn stays a blank room, with a warning.
pub fn music(session: &mut Session, view: Snapshot, report: &mut Report) -> Result<Snapshot> {
    if view.score_requests().is_empty() {
        return Ok(view);
    }
    let start = Instant::now();
    let done = postext::music::engrave(session, view, &CancellationToken::new(), |_| {})?;
    report.time("music", start);
    for failure in &done.failures {
        let message = format!("A score did not engrave ({}): its room is left blank", failure.reason);
        report.warn(json!({"kind":"scoreError","severity":"warning","message":message}));
    }
    Ok(done.snapshot)
}

/// Composes a document of its own, with its music.
pub fn composed(args: &Args, doc: Document, report: &mut Report) -> Result<Snapshot> {
    let mut session = engine(args, &doc)?.session(doc)?;
    let view = session.compose()?;
    music(&mut session, view, report)
}

/// The document with its scores drawn, or none where it has no scores.
pub fn engraved(args: &Args, doc: &Document, report: &mut Report) -> Result<Option<Document>> {
    has_scores(doc).then(|| composed(args, doc.clone(), report).map(|view| view.document().clone())).transpose()
}

/// Whether a chapter may have a score in it, or a resource is one. A fence
/// marked as a listing counts too, which costs a composition.
fn has_scores(doc: &Document) -> bool {
    let notation = |line: &str| {
        let line = line.trim_start();
        let info = line.trim_start_matches(['`', '~']).trim_start();
        let word = info.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default().to_ascii_lowercase();
        (line.starts_with("```") || line.starts_with("~~~"))
            && matches!(word.as_str(), "abc" | "musicxml" | "mei" | "humdrum" | "kern")
    };
    doc.chapters().any(|chapter| chapter.source.text().lines().any(notation))
        || doc.resources().iter().any(|resource| resource.metadata()["kind"] == "score")
}

pub fn open(args: &Args) -> Result<Book> {
    Ok(open_original(args, None)?.0)
}

/// Retain the exact source archive for an optimistic in-place review.
pub fn open_original(args: &Args, review: Option<&mut crate::Report>) -> Result<(Book, Option<Arc<[u8]>>)> {
    let options = OpenOptions { locale: args.get("locale").map(str::to_string), ..OpenOptions::default() };
    let pack = args.command == "pack";
    let unpack = args.command == "unpack";
    let first = Path::new(&args.inputs[0]);
    let single = args.inputs.len() == 1;
    let mut sources = Vec::new();
    let mut cached = None;
    let folder = single && first.is_dir() && first.join("preset.json").is_file();
    if single && !first.is_dir() {
        cached = Some(bytes(first, options.limits.archive_bytes)?);
    }
    let archive = cached
        .as_ref()
        .is_some_and(|b| b.starts_with(b"PK\x03\x04") || matches!(ext(first).as_str(), "postext" | "zip"));
    if unpack && !archive {
        return Err(Failure::usage("Give one .postext archive to unpack"));
    }
    if pack && archive {
        return Err(Failure::usage("The input is already a packed project"));
    }
    if (archive || folder)
        && (args.loose_fonts().is_some()
            || ["resources", "name", "id", "thumbnail"].iter().any(|k| args.get(k).is_some()))
    {
        return Err(Failure::usage("Specify loose inputs to override the source manifest or add files"));
    }
    let original = if archive { cached.clone() } else { None };
    let (kind, mut doc) = if archive {
        ("bundle", options.open(cached.unwrap())?)
    } else if folder {
        if pack {
            if args.get("config").is_some() || args.get("description").is_some() || args.get("identifier").is_some() {
                return Err(Failure::usage("Folder packing preserves the original preset"));
            }
            let mut files = Files::new();
            let mut budget = options.limits.total_bytes;
            for (name, path) in tree(first, true)? {
                insert(&mut files, name, bytes(&path, budget.min(options.limits.file_bytes))?, &mut budget)?;
            }
            ("folder", options.from_provider(Arc::new(files))?)
        } else {
            ("folder", options.from_directory(first)?)
        }
    } else {
        ("markdown", loose::build(args, &options, cached, &mut sources, review)?)
    };
    if (archive || folder) && !pack && !unpack {
        doc = doc.resolve_bundle_media().map_err(|error| {
            if let postext::engine::Error::Resource(name) = error {
                let reason = if archive {
                    format!("Missing bundle file \"{name}\"")
                } else {
                    format!("Missing file \"{name}\" (named in preset.json)")
                };
                Failure::new(format!("{}: {reason}", first.display()))
            } else {
                Failure::from(error)
            }
        })?;
    }
    // The Word command measures offsets after consuming a UTF-8 BOM.
    // Keep the original file bytes available for save and dry-run diffs.
    if args.command == "docx" {
        for i in 0..doc.chapter_count() {
            if doc.chapter(i).is_some_and(|c| c.source.slice(0..3).is_ok_and(|s| s == "\u{feff}")) {
                doc = doc.replace(i, 0..3, "")?;
            }
        }
    }
    if doc.chapter_count() == 0 && !pack && !unpack {
        return Err(Failure::new("The book has no chapters"));
    }
    let base = if single && first != Path::new("-") {
        first.file_stem().and_then(|s| s.to_str()).unwrap_or("book").to_owned()
    } else {
        postext::engine::Chapter::slug(doc.name())
    };
    let base = if base.is_empty() || matches!(base.as_str(), "." | "..") { "book".into() } else { base };
    let chapters = args.get("chapters").map(|s| args::chapters(s, doc.chapter_count())).transpose()?;
    Ok((Book { doc, kind, base, chapters, sources }, original))
}
