//! One composition and several publications of it.
use crate::{
    Args, Failure, Report, Result,
    args::TARGETS,
    input::{self, Book},
    output, settings, terminal,
};
use postext::engine::{CancellationToken, Edit, Session, Snapshot, publication::idml::every_version};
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

/// The last build, which the next one of `--watch` goes on from.
type Kept = Option<Session>;

/// How the text of a chapter became another.
fn difference(old: &str, new: &str) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
    let mut head = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
    while !old.is_char_boundary(head) {
        head -= 1;
    }
    let (a, b) = (&old[head..], &new[head..]);
    let mut tail = a.bytes().rev().zip(b.bytes().rev()).take_while(|(a, b)| a == b).count();
    while !a.is_char_boundary(a.len() - tail) || !b.is_char_boundary(b.len() - tail) {
        tail -= 1;
    }
    (head..old.len() - tail, head..new.len() - tail)
}

/// Takes a session on to the text of `document`, and counts the chapters
/// that it changes. None when more than the words of the chapters is
/// another.
fn follow(session: &mut Session, document: &postext::Document) -> Result<Option<(Snapshot, usize)>> {
    let last = session.document();
    let same = last.chapter_count() == document.chapter_count()
        && last.chapters().zip(document.chapters()).all(|(a, b)| a.file == b.file)
        && last.config() == document.config()
        && last.metadata() == document.metadata()
        && last.font_families() == document.font_families();
    if !same {
        return Ok(None);
    }
    let mut edited = 0;
    for (chapter, new) in document.chapters().enumerate() {
        let Some(old) = session.document().chapter(chapter).map(|c| c.source.text().into_owned()) else {
            return Ok(None);
        };
        let new = new.source.text();
        if old != new {
            let revision = session.document().revision();
            let (bytes, put) = difference(&old, &new);
            session.edit(Edit { revision, chapter, bytes, text: &new[put] })?;
            edited += 1;
        }
    }
    Ok(session.snapshot().cloned().map(|view| (view, edited)))
}

pub fn once(args: &Args, report: &mut Report) -> Result<()> {
    round(args, report, &mut None)
}

/// Reads the book and writes every target. `kept` has the last build when
/// only files of text are others since. A round that fails keeps nothing.
fn round(args: &Args, report: &mut Report, kept: &mut Kept) -> Result<()> {
    let targets: Vec<Args> = TARGETS.iter().filter_map(|target| args.target(target)).collect();
    if targets.is_empty() {
        return Err(Failure::usage(format!("Say what to write: --{}", TARGETS.join(", --"))));
    }
    let mut last = kept.take();
    let start = Instant::now();
    let book = input::open(args)?;
    report.time("read", start);
    let document = settings::apply(&book, args, report)?;
    let mut previous = None;
    let view = if targets.iter().any(paged) {
        let start = Instant::now();
        let known = last.as_ref().and_then(|session| session.snapshot().cloned());
        let followed = last.as_mut().map(|session| follow(session, &document)).transpose()?.flatten();
        let view = if let Some((view, edited)) = followed {
            report.time("layout", start);
            let session = last.as_mut().ok_or_else(|| Failure::new("No session to go on from"))?;
            let view = input::music(session, view, report)?;
            report.laid_out = Some(edited);
            previous = known;
            view
        } else {
            let mut session = input::engine(args, &document)?.session(document.clone())?;
            report.time("fonts", start);
            report.describe(&book, args, &session)?;
            let start = Instant::now();
            let view = session.compose_with(&CancellationToken::new(), |_| {})?;
            report.time("layout", start);
            let view = input::music(&mut session, view, report)?;
            last = Some(session);
            view
        };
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
        let versions = versions.map(|doc| input::composed(args, doc, report)).transpose()?;
        let view = versions.as_ref().or(view.as_ref()).filter(|_| paged(target));
        match (target.command.as_str(), view, &previous) {
            ("images", Some(view), Some(previous)) => output::repaint(&book, view, previous, target, report)?,
            _ => write(&book, &document, view, target, report)?,
        }
        report.time(&target.command, start);
    }
    *kept = last;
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
    let mut kept = None;
    watch(args, report, "build", |args, report, words| {
        if !words {
            kept = None;
        }
        round(args, report, &mut kept)
    })
}

/// Whether two states of the inputs differ in the words of files alone,
/// with none more and none less.
fn only_words(before: &Stamps, now: &Stamps) -> bool {
    let words = |path: &Path| matches!(&*input::ext(path), "md" | "markdown" | "mdx" | "txt");
    let paths = |of: &Stamps, other: &Stamps| of.difference(other).map(|(path, ..)| path.clone()).collect::<Vec<_>>();
    let (old, new) = (paths(before, now), paths(now, before));
    old == new && new.iter().all(|path| words(path))
}

/// Run once, and with `--watch` again after each change of the inputs,
/// saying whether only words are others. With `--json` each round is a line of output.
pub fn watch(
    args: &Args,
    report: &mut Report,
    command: &str,
    mut once: impl FnMut(&Args, &mut Report, bool) -> Result<()>,
) -> Result<()> {
    if !args.flag("watch") {
        return once(args, report, false);
    }
    if args.inputs.iter().any(|input| input == "-") {
        return Err(Failure::usage("--watch reads files, not stdin"));
    }
    let mut seen = stamps(args);
    once(args, report, false)?;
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
    let inputs = args.inputs.join(", ");
    report.info(&terminal::dim(&format!("watching {inputs} — Ctrl+C to stop")));
    loop {
        std::thread::sleep(Duration::from_millis(150));
        let now = stamps(args);
        if now == seen {
            continue;
        }
        // A burst of saves is one change.
        std::thread::sleep(Duration::from_millis(60));
        let now = stamps(args);
        let words = only_words(&seen, &now);
        seen = now;
        let start = Instant::now();
        // A build that fails leaves the files of the last one.
        let mut round = Report::new(command).aloud(args);
        match once(args, &mut round, words) {
            Ok(()) if json => line(&mut round),
            Ok(()) => {
                let time = start.elapsed().as_millis();
                round.info(&terminal::dim(&format!("rebuilt in {time} ms — watching")));
            }
            Err(failure) => eprintln!("{} {}", terminal::red("error"), failure.message),
        }
    }
}
