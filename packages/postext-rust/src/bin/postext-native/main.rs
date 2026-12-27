//! Native command adapter. Keep composition and publication in the SDK.
#![forbid(unsafe_code)]
mod args;
mod build;
mod ci;
mod config;
mod design;
mod diagram;
mod diff;
mod digest;
mod fonts;
mod help;
mod import_idml;
mod import_word;
mod input;
mod join;
mod loose;
mod output;
mod report;
mod selection;
mod settings;
mod switcher;
mod terminal;
mod variants;

use args::Args;
use postext::engine::{self, CancellationToken, Stage};
use report::Report;
use std::io::{self, Write};
use std::process::ExitCode;
use std::time::Instant;

type Result<T> = std::result::Result<T, Failure>;
struct Failure {
    code: u8,
    message: String,
}
impl Failure {
    fn new(message: impl Into<String>) -> Self {
        Self { code: 1, message: message.into() }
    }
    fn usage(message: impl Into<String>) -> Self {
        Self { code: 2, message: message.into() }
    }
}
impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Self::new(e.to_string())
    }
}
impl From<engine::Error> for Failure {
    fn from(e: engine::Error) -> Self {
        Self::new(e.to_string())
    }
}
impl From<serde_json::Error> for Failure {
    fn from(e: serde_json::Error) -> Self {
        Self::new(e.to_string())
    }
}

fn run(args: &Args, report: &mut Report) -> Result<()> {
    match args.command.as_str() {
        "import-idml" => import_idml::run(args, report),
        "import-docx" => import_word::run(args, report),
        "join" => join::run(args, report),
        "diff" => diff::run(args, report),
        "diagram" => diagram::run(args, report),
        "fonts" => fonts::run(args, report),
        "build" if variants::asked(args) => variants::run(args, report, build::once),
        "build" => build::run(args, report),
        "check" => publish(args, report),
        "html" if args.flag("switcher") => switcher::run(args, report),
        _ if variants::asked(args) => variants::run(args, report, publish),
        _ => publish(args, report),
    }
}

/// One version of a book in one format.
fn publish(args: &Args, report: &mut Report) -> Result<()> {
    if args.command == "config" && args.inputs.is_empty() {
        return config::run(None, args, report);
    }
    let start = Instant::now();
    let book = input::open(args)?;
    report.time("read", start);
    if args.command == "unpack" {
        return output::unpack(&book, args, report);
    }
    if args.command == "pack" {
        return output::pack(&book, args, report);
    }
    if args.command == "design" {
        return design::take(&book, args, report);
    }
    if args.command == "config" {
        return config::run(Some(&book), args, report);
    }
    let start = Instant::now();
    let document = settings::apply(&book, args, report)?;
    if matches!(args.command.as_str(), "jats" | "bits") && !args.flag("with-pdf") {
        let result = output::scholarly::publish(&book, &document, None, args, report);
        report.time(&args.command, start);
        return result;
    }
    if args.command == "docx" && args.word_design() != "facsimile" {
        let result = output::word::publish(&book, &document, None, args, report);
        report.time(&args.command, start);
        return result;
    }
    if matches!(args.command.as_str(), "brf" | "pef") {
        let result = output::logical(&book, &document, args, report);
        report.time("braille", start);
        return result;
    }
    let engine = input::engine(args, &document)?;
    let mut session = engine.session(document)?;
    report.time("fonts", start);
    report.describe(&book, args, &session)?;
    if args.command == "info" && !args.flag("pages") {
        report.diagnostics(book.doc.diagnostics());
        return Ok(());
    }
    let start = Instant::now();
    let mut first = None;
    let cancel = CancellationToken::new();
    let view = session.compose_with(&cancel, |progress| {
        if progress.stage == Stage::Page && first.is_none() {
            first = Some(start.elapsed().as_secs_f64() * 1000.);
        }
    })?;
    report.time("layout", start);
    let view = input::music(&mut session, view, report)?;
    report.threads(&view, args)?;
    if let Some(first) = first {
        report.data["timings"]["firstPage"] = first.into();
    }
    report.layout(&view, &book, args)?;
    match args.command.as_str() {
        "info" => Ok(()),
        "docx" => {
            let start = Instant::now();
            let result = output::word::publish(&book, view.document(), Some(&view), args, report);
            report.time(&args.command, start);
            result
        }
        "jats" | "bits" => {
            let start = Instant::now();
            let result = output::scholarly::publish(&book, view.document(), Some(&view), args, report);
            report.time(&args.command, start);
            result
        }
        "check" => report.check(&view, &book, args),
        _ => {
            let start = Instant::now();
            let result = output::publish(&book, &view, args, report);
            report.time(&args.command, start);
            result
        }
    }
}

/// The help of a command, or of the whole program.
fn screen(topic: Option<&str>) -> ExitCode {
    let help = help::read();
    let Some(name) = topic else {
        println!("{}", help::main());
        return ExitCode::SUCCESS;
    };
    let Some(command) = help.commands.iter().find(|c| c.name == name) else {
        eprintln!("{} {}", terminal::red("error"), args::unknown(name).message);
        return ExitCode::from(2);
    };
    println!("{}", help::of(command, &help));
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let mut argv = Vec::new();
    for arg in std::env::args_os().skip(1) {
        let Ok(value) = arg.into_string() else {
            eprintln!("error Arguments must be valid UTF-8");
            return ExitCode::from(2);
        };
        argv.push(value);
    }
    terminal::set_color(None);
    // The colours are the one option that can stand before the command.
    if let Some(color) = argv.first().and_then(|s| ["--no-color", "--color"].iter().position(|c| s == c)) {
        terminal::set_color(Some(color == 1));
        argv.remove(0);
    }
    let command = argv.first().map_or("--help", String::as_str);
    if matches!(command, "-V" | "-v" | "--version" | "version") {
        let v = env!("CARGO_PKG_VERSION");
        println!("postext {v} (engine {v}, native {}-{})", std::env::consts::OS, std::env::consts::ARCH);
        return ExitCode::SUCCESS;
    }
    if matches!(command, "help" | "--help" | "-h") {
        let topic = argv.get(1).filter(|_| command == "help");
        return screen(topic.map(String::as_str));
    }
    let start = Instant::now();
    let mut report = Report::new(command);
    let mut json = argv.iter().take_while(|s| *s != "--").any(|s| s == "--json");
    let parsed = Args::parse(command, &argv[1..]).and_then(|mut args| {
        if ci::targets(&args)?.contains(&("json", None)) {
            json = true;
            args.set("json", "true");
        }
        Ok(args)
    });
    let result = match &parsed {
        Ok(args) if args.flag("help") => {
            return screen(Some(command));
        }
        Ok(args) if args.flag("version") => {
            let v = env!("CARGO_PKG_VERSION");
            println!("postext {v} (engine {v})");
            return ExitCode::SUCCESS;
        }
        Ok(args) => {
            terminal::set_color(args.get("color").map(|v| v == "true"));
            report = report.aloud(args);
            let done = run(args, &mut report);
            if done.is_ok() && args.command == "info" && !json {
                println!("{}", report.inventory());
            }
            done.map(|()| report.finish(args))
        }
        Err(failure) => Err(Failure { code: failure.code, message: failure.message.clone() }),
    };
    let code = result.unwrap_or_else(|failure| {
        if !json || !parsed.as_ref().is_ok_and(|args| args.flag("quiet")) {
            eprintln!("{} {}", terminal::red("error"), failure.message);
            if failure.code == 2 {
                eprintln!("Run \"postext help {command}\" for the options.");
            }
        }
        report.data["error"] = failure.message.into();
        failure.code
    });
    report.data["ok"] = (code == 0).into();
    report.data["exitCode"] = code.into();
    report.time("total", start);
    if json && writeln!(io::stdout().lock(), "{:#}", report.data).is_err() {
        return ExitCode::FAILURE;
    }
    if let Ok(args) = &parsed
        && let Err(error) = ci::write(&ci::targets(args).unwrap_or_default(), args.get("path-prefix"), &report.data)
    {
        eprintln!("error {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::from(code)
}
