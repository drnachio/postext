//! Apply run-local settings after project layers and historical pins.
//! The existing command's object-only merge replaces arrays as a whole.
use crate::{
    Args, Failure, Result,
    input::{self, Book},
};
use postext::Document;
use serde_json::{Value, json};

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

pub fn apply(book: &Book, args: &Args) -> Result<Document> {
    let mut doc = book.doc.clone();
    if let Some(chapters) = &book.chapters {
        doc = doc.select_chapters(chapters)?;
    }
    if !(args.command == "pdf" && (args.get("pdfx").is_some() || args.get("profile").is_some()))
        && !["markdown", "config", "set", "variant", "when", "var"].iter().any(|k| args.get(k).is_some())
        && !doc.config()["conditions"].is_object()
    {
        return Ok(doc);
    }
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
    for s in args.list("set") {
        assign(&mut config, s)?;
    }
    if args.command == "pdf" {
        crate::output::pdf::apply(args, &mut config)?;
    }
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
        if conditions["output"].is_null() {
            match args.command.as_str() {
                "image" | "images" | "pdf" => conditions["output"] = "pdf".into(),
                "epub" | "html" => conditions["output"] = args.command.clone().into(),
                _ => (),
            }
        }
    }
    Ok(doc.with_config(config)?)
}
