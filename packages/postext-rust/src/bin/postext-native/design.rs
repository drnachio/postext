//! Take a design from a book, and set a book with one.
use crate::{
    Args, Failure, Report, Result,
    input::{self, Book},
    output,
};
use postext::Document;
use postext::engine::designs::{Convention, DesignFile, DesignPart, Starter};
use serde_json::json;
use std::path::Path;

/// `--parts page,text`. `None` when the option is missing.
fn parts(args: &Args, option: &str) -> Result<Option<Vec<DesignPart>>> {
    let Some(names) = args.get(option) else { return Ok(None) };
    let known = || DesignPart::ALL.iter().map(|part| part.name()).collect::<Vec<_>>().join(", ");
    let names = names.split(',').map(str::trim).filter(|name| !name.is_empty());
    let parts = names
        .map(|name| {
            DesignPart::parse(name)
                .ok_or_else(|| Failure::usage(format!("--{option}: no part {name:?} (the parts: {})", known())))
        })
        .collect::<Result<Vec<_>>>()?;
    if parts.is_empty() { Err(Failure::usage(format!("--{option} names no part"))) } else { Ok(Some(parts)) }
}

/// Write the design file of a book.
pub fn take(book: &Book, args: &Args, report: &mut Report) -> Result<()> {
    let parts = parts(args, "parts")?;
    let mut file =
        DesignFile::of(&crate::settings::apply(book, args, report)?, parts.as_deref().unwrap_or(DesignPart::ALL))?;
    if let Some(name) = args.get("design-name") {
        file.name = name.into();
    }
    for message in &file.warnings {
        report.warn(json!({"kind":"bundle", "severity":"warning", "message":message}));
    }
    let bytes = file.to_bundle(args.get("id"), args.get("description"), Some(book.doc.locale()))?;
    let base = if args.inputs.len() == 1 { book.base.clone() } else { postext::engine::Chapter::slug(&file.name) };
    let path = args.get("out").map_or_else(|| format!("{base}.design.postext"), Into::into);
    output::file(args, report, Path::new(&path), "postext", &bytes, None)?;
    let parts: Vec<_> = file.design.parts.iter().map(|part| part.name()).collect();
    report.data["design"] = json!({"name":file.name, "parts":parts});
    Ok(())
}

/// `--preset` under the settings of the book, `--design` over them and
/// `--composition` over the design.
pub fn apply(mut doc: Document, args: &Args) -> Result<Document> {
    if let Some(name) = args.get("preset") {
        let preset = Starter::named(name).ok_or_else(|| {
            let known = Starter::ALL.iter().map(|s| format!("{}|{}", s.id, s.aliases.join("|")));
            Failure::usage(format!("--preset: no preset {name:?} (there is {})", known.collect::<Vec<_>>().join(", ")))
        })?;
        doc = doc.with_config(preset.under(doc.config()))?;
    }
    let chosen = parts(args, "design-parts")?;
    if let Some(path) = args.get("design") {
        let fail = |error: String| Failure::new(format!("--design {path}: {error}"));
        let bytes = input::bytes(Path::new(path), 1 << 30)?;
        let file = DesignFile::open(bytes, Some(doc.locale())).map_err(|e| fail(e.to_string()))?;
        if chosen.as_ref().is_some_and(|parts| parts.iter().all(|part| !file.design.parts.contains(part))) {
            return Err(fail("none of the parts asked for is in the design".into()));
        }
        doc = doc.with_design(&file, chosen.as_deref())?;
    } else if chosen.is_some() {
        return Err(Failure::usage("--design-parts goes with --design"));
    }
    if let Some(tag) = args.get("composition") {
        let own = doc.config()["locale"].as_str().unwrap_or(doc.locale());
        let tag = if tag == "auto" { own } else { tag };
        let convention = Convention::for_language(tag).ok_or_else(|| {
            let known: Vec<_> = Convention::ALL.iter().map(|c| c.locale).collect();
            Failure::usage(format!(
                "--composition: no composition rules for {tag:?} (there are rules for {})",
                known.join(", ")
            ))
        })?;
        doc = doc.with_config(convention.design().apply(doc.config(), None))?;
    }
    Ok(doc)
}
