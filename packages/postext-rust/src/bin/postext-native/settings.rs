//! Apply run-local settings after project layers and historical pins.
//! The existing command's object-only merge replaces arrays as a whole.
use crate::{
    Args, Failure, Report, Result,
    input::{self, Book},
};
use postext::Document;
use postext::engine::language::{ExceptionFile, Languages};
use postext::engine::publication::{EpubWeight, idml};
use serde_json::{Value, json};
use std::path::Path;

pub fn read(args: &Args) -> Result<Value> {
    let Some(path) = args.get("config") else {
        return Ok(json!({}));
    };
    let mut data = input::json_file(path)?;
    if data["config"].is_object() && ["chapters", "markdownFile", "name"].iter().any(|k| data.get(k).is_some()) {
        data = data["config"].take();
    }
    if !data.is_object() {
        return Err(Failure::new("Expected a JSON configuration object"));
    }
    Ok(data)
}

fn merge(base: &mut Value, over: Value) {
    if base.is_object() && over.is_object() {
        let Value::Object(map) = over else { unreachable!() };
        for (key, value) in map {
            merge(&mut base[key], value);
        }
    } else {
        *base = over;
    }
}

fn pair<'a>(item: &'a str, key: &str) -> Result<(&'a str, &'a str)> {
    item.split_once('=')
        .map(|(k, v)| (k.trim(), v))
        .filter(|(k, _)| !k.is_empty())
        .ok_or_else(|| Failure::usage(format!("--{key} takes NAME=VALUE")))
}

fn assign(root: &mut Value, setting: &str) -> Result<()> {
    let (path, raw) = pair(setting, "set")?;
    let mut slot = root;
    // Keep dotted paths and expansions bounded even for a generated command.
    let mut budget = 65536;
    for (depth, key) in path.split('.').enumerate() {
        if depth > 64 || key.is_empty() {
            return Err(Failure::usage("Invalid path in --set"));
        }
        let numeric = key.bytes().all(|c| c.is_ascii_digit());
        if !slot.is_object() && !slot.is_array() {
            *slot = if numeric { json!([]) } else { json!({}) };
        }
        if slot.is_array() {
            let index = key
                .parse::<usize>()
                .ok()
                .filter(|v| *v < budget)
                .ok_or_else(|| Failure::usage("Expected a bounded array index in --set"))?;
            let a = slot.as_array_mut().unwrap();
            if a.len() <= index {
                budget -= index + 1 - a.len();
                a.resize(index + 1, Value::Null);
            }
            slot = &mut a[index];
        } else {
            slot = &mut slot[key];
        }
    }
    *slot = serde_json::from_str(raw).unwrap_or_else(|_| raw.into());
    Ok(())
}

fn object(value: &mut Value, key: &str) -> Result<()> {
    if value.is_null() {
        *value = json!({});
    }
    if value.is_object() { Ok(()) } else { Err(Failure::usage(format!("Expected an object for {key}"))) }
}

/// `es=words.txt` or `words.txt`. A prefix counts only when it reads as a
/// language tag.
fn exceptions(config: &mut Value, args: &Args, report: &mut Report) -> Result<()> {
    let (mut added, mut replaced) = (0, 0);
    for spec in args.list("hyphenation-exceptions") {
        let tag = |tag: &str| {
            let mut parts = tag.split(['-', '_']);
            parts.next().is_some_and(|p| matches!(p.len(), 2..=3) && p.bytes().all(|b| b.is_ascii_alphabetic()))
                && parts.all(|p| matches!(p.len(), 1..=8) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
        };
        let (language, path) = match spec.split_once('=') {
            Some(("*", path)) if !path.is_empty() => (None, path),
            Some((name, path)) if !path.is_empty() && tag(name) => (Some(name), path),
            _ => (None, spec),
        };
        if let Some(name) = language.filter(|name| Languages::resolve(name).is_none()) {
            return Err(Failure::usage(format!(
                "--hyphenation-exceptions {spec}: no hyphenation patterns for {name:?}, so it has no list of its own; give the file without a language for every language's list"
            )));
        }
        let fail = |e: String| Failure::new(format!("--hyphenation-exceptions {path}: {e}"));
        let text = input::bytes(Path::new(path), 1 << 26)?;
        let file = ExceptionFile::read(std::str::from_utf8(&text).map_err(|e| fail(e.to_string()))?);
        object(&mut config["bodyText"], "bodyText")?;
        object(&mut config["bodyText"]["hyphenation"], "bodyText.hyphenation")?;
        let merged = file.merge(&mut config["bodyText"]["hyphenation"], language);
        let mut warn = |message: String| {
            report.warn(json!({"kind":"hyphenationExceptions", "severity":"warning", "message":message}));
        };
        if !file.dropped.is_empty() {
            let shown: Vec<_> = file.dropped.iter().take(5).map(|entry| format!("{entry:?}")).collect();
            let more = if file.dropped.len() > 5 { ", …" } else { "" };
            warn(format!(
                "{path}: {} entries are not a word the dictionary can keep (letters and hyphens only), left out: {}{more}",
                file.dropped.len(),
                shown.join(", ")
            ));
        }
        if !merged.unknown.is_empty() {
            warn(format!(
                "{path}: no hyphenation patterns for {}, so their lists are left out",
                merged.unknown.join(", ")
            ));
        }
        added += merged.added;
        replaced += merged.replaced;
    }
    if args.get("hyphenation-exceptions").is_some() {
        report.data["hyphenationExceptions"] = json!({"added":added, "replaced":replaced});
    }
    Ok(())
}

pub fn apply(book: &Book, args: &Args, report: &mut Report) -> Result<Document> {
    let mut doc = book.doc.clone();
    if let Some(chapters) = &book.chapters {
        doc = doc.select_chapters(chapters)?;
    }
    if !((args.writes("pdf") || matches!(args.command.as_str(), "cover" | "diagram"))
        && ["pdfx", "profile", "die-line", "formula-mathml", "pdfa", "pdfua"].iter().any(|k| args.get(k).is_some()))
        && ![
            "markdown",
            "config",
            "set",
            "variant",
            "when",
            "var",
            "preset",
            "design",
            "design-parts",
            "composition",
            "hyphenation-exceptions",
            "exercise-keys",
            "optimize-images",
            "max-image-side",
            "image-quality",
            "convert-webp",
            "marketplace",
        ]
        .iter()
        .any(|k| args.get(k).is_some())
        && !doc.config()["conditions"].is_object()
    {
        return Ok(doc);
    }
    let doc = crate::design::apply(doc, args)?;
    let mut config = doc.config().clone();
    if let Some(mode) = args.get("markdown") {
        if !matches!(mode, "none" | "gfm") {
            return Err(Failure::usage("--markdown takes gfm or none"));
        }
        object(&mut config["markdown"], "markdown")?;
        config["markdown"]["compat"] = mode.into();
    }
    if book.kind != "markdown" && args.get("config").is_some() {
        merge(&mut config, read(args)?);
    }
    exceptions(&mut config, args, report)?;
    for s in args.list("set") {
        assign(&mut config, s)?;
    }
    match args.get("exercise-keys") {
        None => (),
        Some(keys @ ("embed" | "omit")) => assign(&mut config, &format!("exercises.digital.keys={keys}"))?,
        Some(_) => return Err(Failure::usage("--exercise-keys takes embed or omit")),
    }
    if args.writes("epub") {
        epub(&mut config, args)?;
    }
    if args.writes("pdf") || matches!(args.command.as_str(), "cover" | "diagram") {
        crate::output::pdf::apply(args, &mut config)?;
    }
    run(&mut config, args)?;
    if args.command == "idml" && every_version(args)? {
        idml::every_version(&mut config);
    }
    Ok(doc.with_config(config)?)
}

/// Whether an InDesign document holds every version of its book.
pub fn every_version(args: &Args) -> Result<bool> {
    match args.get("conditions") {
        None | Some("all") => Ok(true),
        Some("active") => Ok(false),
        _ => Err(Failure::usage("--conditions takes all or active")),
    }
}

/// The options for the pictures of an EPUB and for its delivery.
fn epub(config: &mut Value, args: &Args) -> Result<()> {
    for (key, name) in [("optimize-images", "optimize"), ("convert-webp", "convertWebp")] {
        if args.get(key).is_some() {
            assign(config, &format!("epubGeneration.images.{name}={}", args.flag(key)))?;
        }
    }
    for (key, name, most) in [("max-image-side", "maxLongSide", 65535), ("image-quality", "quality", 100)] {
        if args.get(key).is_some() {
            let least = u32::from(key == "image-quality");
            assign(config, &format!("epubGeneration.images.{name}={}", args.number(key, least, most, least)?))?;
        }
    }
    if let Some(store) = args.get("marketplace") {
        let known: Vec<_> = EpubWeight::marketplaces().collect();
        if !known.contains(&store) {
            return Err(Failure::usage(format!("--marketplace takes one of {}", known.join(", "))));
        }
        assign(config, &format!("epubGeneration.delivery.marketplace={store}"))?;
    }
    Ok(())
}

/// A configuration file and the options of the run, without a book.
pub fn alone(args: &Args, report: &mut Report) -> Result<Value> {
    let mut config = read(args)?;
    exceptions(&mut config, args, report)?;
    for s in args.list("set") {
        assign(&mut config, s)?;
    }
    run(&mut config, args)?;
    Ok(config)
}

/// The variables, the version and the conditions of this run.
fn run(config: &mut Value, args: &Args) -> Result<()> {
    if args.get("var").is_some() {
        object(&mut config["variables"], "variables")?;
        for s in args.list("var") {
            let (key, value) = pair(s, "var")?;
            config["variables"][key] = value.into();
        }
    }
    // For Word, --variant selects the file design. It also selects a
    // version of the book only when that version is declared.
    let version = args
        .get("variant")
        .filter(|name| args.command != "docx" || config["conditions"]["variants"][*name].is_object());
    if version.is_some() || args.get("when").is_some() || config["conditions"].is_object() {
        let conditions = &mut config["conditions"];
        object(conditions, "conditions")?;
        if let Some(variant) = version {
            if !conditions["variants"][variant].is_object() {
                return Err(Failure::usage(format!("Unknown book variant {variant:?}")));
            }
            conditions["active"] = variant.into();
        }
        if args.get("when").is_some() {
            if let Some(variant) = conditions["active"].as_str() {
                conditions["active"] = conditions["variants"][variant].clone();
            }
            object(&mut conditions["active"], "conditions.active")?;
            for s in args.list("when") {
                let (axis, value) = pair(s, "when")?;
                if axis == "output" {
                    conditions["output"] = value.into();
                } else {
                    conditions["active"][axis] = value.into();
                }
            }
        }
        if args.flag("review-conditions") {
            conditions["review"] = true.into();
        }
        if conditions["output"].is_null() {
            match args.command.as_str() {
                "image" | "images" | "pdf" | "cover" => conditions["output"] = "pdf".into(),
                "epub" | "html" => conditions["output"] = args.command.clone().into(),
                _ => (),
            }
        }
    }
    Ok(())
}
