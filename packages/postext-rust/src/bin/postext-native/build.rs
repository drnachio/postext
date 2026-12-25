//! One composition and several publications of it.
use crate::{
    Args, Failure, Report, Result,
    args::TARGETS,
    input::{self, Book},
    output, settings,
};
use postext::engine::{CancellationToken, Snapshot, publication::idml::every_version};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// Whether a target is written from the pages, not from the text.
fn paged(target: &Args) -> bool {
    match target.command.as_str() {
        "docx" => target.word_design() == "facsimile",
        "jats" | "bits" => target.flag("with-pdf"),
        "brf" => false,
        _ => true,
    }
}

pub fn once(args: &Args, report: &mut Report) -> Result<()> {
    let targets: Vec<Args> = TARGETS.iter().filter_map(|target| args.target(target)).collect();
    if targets.is_empty() {
        return Err(Failure::usage(format!("Say what to write: --{}", TARGETS.join(", --"))));
    }
    let start = Instant::now();
    let book = input::open(args)?;
    report.time("read", start);
    let document = settings::apply(&book, args, report)?;
    let view = if targets.iter().any(paged) {
        let start = Instant::now();
        let mut session = input::engine(args, &document)?.session(document.clone())?;
        report.time("fonts", start);
        report.describe(&book, args, &session)?;
        let start = Instant::now();
        let view = session.compose_with(&CancellationToken::new(), |_| {})?;
        report.time("layout", start);
        report.layout(&view, &book, args)?;
        Some(view)
    } else {
        None
    };
    for target in &targets {
        let start = Instant::now();
        // An InDesign document with every version has pages of its own.
        let mut config = document.config().clone();
        let own = target.command == "idml" && settings::every_version(target)? && every_version(&mut config);
        let versions = own.then(|| document.with_config(config)).transpose()?;
        let versions =
            versions.map(|doc| input::engine(args, &doc)?.compose(&doc).map_err(Failure::from)).transpose()?;
        let view = versions.as_ref().or(view.as_ref()).filter(|_| paged(target));
        write(&book, &document, view, target, report)?;
        report.time(&target.command, start);
    }
    Ok(())
}

fn write(
    book: &Book,
    document: &postext::Document,
    view: Option<&Snapshot>,
    args: &Args,
    report: &mut Report,
) -> Result<()> {
    match (args.command.as_str(), view) {
        ("docx", view) => output::word::publish(book, document, view, args, report),
        ("jats" | "bits", view) => output::scholarly::publish(book, document, view, args, report),
        ("brf", _) => output::logical(book, document, args, report),
        (_, Some(view)) => output::publish(book, view, args, report),
        _ => Err(Failure::new("No pages to write")),
    }
}

type Stamps = BTreeSet<(PathBuf, u64, Option<SystemTime>)>;

/// The files of the inputs, without what the build itself writes.
fn stamps(args: &Args) -> Stamps {
    let own: Vec<PathBuf> = TARGETS
        .iter()
        .copied()
        .chain((args.command == "diagram").then_some("out"))
        .filter_map(|target| args.get(target))
        .filter_map(|path| std::path::absolute(path).ok())
        .collect();
    let inputs = args.inputs.iter().map(String::as_str);
    let extra = ["config", "design", "resources", "fonts", "font-dir", "hyphenation-exceptions"];
    let extra = extra.iter().flat_map(|key| args.list(key));
    let mut out = Stamps::new();
    for path in inputs.chain(extra).map(Path::new) {
        let files = if path.is_dir() {
            input::tree(path, true).map(|files| files.into_values().collect()).unwrap_or_default()
        } else {
            vec![path.to_path_buf()]
        };
        for file in files {
            let full = std::path::absolute(&file).unwrap_or_else(|_| file.clone());
            if !own.iter().any(|own| full.starts_with(own))
                && let Ok(meta) = file.metadata()
            {
                out.insert((full, meta.len(), meta.modified().ok()));
            }
        }
    }
    out
}

pub fn run(args: &Args, report: &mut Report) -> Result<()> {
    if args.flag("watch") && args.flag("json") {
        return Err(Failure::usage("--watch does not combine with --json"));
    }
    watch(args, report, "build", once)
}

/// Run once, and with `--watch` again after each change of the inputs. With
/// `--json` each round is a line of output.
pub fn watch(
    args: &Args,
    report: &mut Report,
    command: &str,
    once: fn(&Args, &mut Report) -> Result<()>,
) -> Result<()> {
    if !args.flag("watch") {
        return once(args, report);
    }
    if args.inputs.iter().any(|input| input == "-") {
        return Err(Failure::usage("--watch reads files, not stdin"));
    }
    let mut seen = stamps(args);
    once(args, report)?;
    let json = args.flag("json");
    let line = |report: &mut Report| {
        let code = report.finish(args);
        report.data["ok"] = (code == 0).into();
        report.data["exitCode"] = code.into();
        println!("{}", report.data);
    };
    if json {
        line(report);
    }
    eprintln!("watching {}; Ctrl+C to stop", args.inputs.join(", "));
    loop {
        std::thread::sleep(Duration::from_millis(150));
        let now = stamps(args);
        if now == seen {
            continue;
        }
        // A burst of saves is one change.
        std::thread::sleep(Duration::from_millis(60));
        seen = stamps(args);
        let start = Instant::now();
        // A build that fails leaves the files of the last one.
        let mut round = Report::new(command);
        match once(args, &mut round) {
            Ok(()) if json => line(&mut round),
            Ok(()) => eprintln!("rebuilt in {} ms", start.elapsed().as_millis()),
            Err(failure) => eprintln!("error {}", failure.message),
        }
    }
}
