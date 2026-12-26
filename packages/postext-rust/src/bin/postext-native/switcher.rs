//! One HTML page with every version of a book (`html --switcher`).
use crate::{Args, Failure, Report, Result, input, output, settings, variants};
use postext::engine::publication::HtmlVersion;
use serde_json::json;
use std::time::Instant;

pub fn run(args: &Args, report: &mut Report) -> Result<()> {
    if args.flag("review-conditions") {
        return Err(Failure::usage(
            "--switcher writes every version, and --review-conditions one proof of them all. Say one of them",
        ));
    }
    let mut plain = args.clone();
    for key in ["variant", "when", "var"] {
        plain.remove(key);
    }
    let start = Instant::now();
    let book = input::open(&plain)?;
    report.time("read", start);
    // The settings of the command line and of its files can declare them.
    let names = variants::chosen(settings::apply(&book, &plain, &mut Report::new(&args.command))?.config(), &plain)?;
    let initial = args.get("variant");
    if let Some(name) = initial.filter(|name| !names.iter().any(|known| known == name)) {
        let known = names.join(", ");
        return Err(Failure::usage(format!(
            "--variant names the version that the page opens with: {name:?} is not one of {known}"
        )));
    }
    let mut views = Vec::new();
    for name in &names {
        let mut own = args.clone();
        for key in ["variants", "all-variants"] {
            own.remove(key);
        }
        own.set("variant", name);
        let mut notes = Report::new(&args.command);
        let document = settings::apply(&book, &own, &mut notes)?;
        let label = document.variant_label(name);
        let mut session = input::engine(&own, &document)?.session(document)?;
        if views.is_empty() {
            report.describe(&book, &own, &session)?;
        }
        let start = Instant::now();
        let view = session.compose()?;
        let view = input::music(&mut session, view, &mut notes)?;
        report.time(&format!("layout.{name}"), start);
        notes.layout(&view, &book, &own)?;
        for warning in notes.data["warnings"].as_array().into_iter().flatten() {
            // What every version has is told once.
            if !report.data["warnings"].as_array().is_some_and(|told| told.contains(warning)) {
                report.warn(warning.clone());
            }
        }
        views.push((label, view));
    }
    let row = |(name, (label, view)): (&String, &(String, _))| -> serde_json::Value {
        let view: &postext::engine::Snapshot = view;
        json!({"variant":name,"label":label,"pages":view.page_count()})
    };
    report.data["versions"] = names.iter().zip(&views).map(row).collect();
    report.data["pages"] = views[0].1.page_count().into();
    let version = |(name, (label, view))| HtmlVersion { name, label, view };
    let all: Vec<_> =
        names.iter().map(String::as_str).zip(views.iter().map(|(l, v)| (l.as_str(), v))).map(version).collect();
    let start = Instant::now();
    let result = output::written(&book, all[0].view, Some(output::Versions { all: &all, initial }), args, report);
    report.time(&args.command, start);
    result
}
