//! Print the schema of the settings, or what those of a book come to.
use crate::{Args, Failure, Report, Result, input::Book, output, settings};
use postext::engine::config::{effective, schema, section_schema, sections};
use serde_json::Value;
use std::io::Write;
use std::path::Path;

fn known() -> String {
    sections().collect::<Vec<_>>().join(", ")
}

/// A section, or a setting inside one (`diagrams.font`, `headings.levels`).
fn at<'a>(whole: &'a Value, path: &str) -> Result<&'a Value> {
    let steps: Vec<&str> = path.split('.').filter(|step| !step.is_empty()).collect();
    let first = steps.first().copied().unwrap_or(path);
    if !sections().any(|name| name == first) {
        return Err(Failure::usage(format!(
            "{first:?} is not a section of the configuration. The sections: {}",
            known()
        )));
    }
    let mut node = whole;
    for (index, step) in steps.iter().enumerate() {
        let next = match node {
            Value::Array(list) => step.parse::<usize>().ok().and_then(|index| list.get(index)),
            node => node.get(step),
        };
        node = next.ok_or_else(|| {
            let settings: Vec<_> = node.as_object().into_iter().flatten().map(|(key, _)| key.as_str()).collect();
            let near = match index {
                0 => String::new(),
                _ if settings.is_empty() => String::new(),
                _ => format!(". The settings of {}: {}", steps[..index].join("."), settings.join(", ")),
            };
            Failure::usage(format!("Nothing is resolved at {}{near}", steps[..=index].join(".")))
        })?;
    }
    Ok(node)
}

pub fn run(book: Option<&Book>, args: &Args, report: &mut Report) -> Result<()> {
    let section = args.get("section");
    let key = if args.flag("json-schema") { "schema" } else { "effective" };
    let value = if key == "schema" {
        match section {
            Some(name) => section_schema(name).ok_or_else(|| {
                Failure::usage(format!("{name:?} is not a section of the configuration. The sections: {}", known()))
            })?,
            None => schema().clone(),
        }
    } else {
        let (config, locale) = match book {
            Some(book) => {
                let document = settings::apply(book, args, report)?;
                (document.config().clone(), document.locale().to_owned())
            }
            None => (settings::alone(args, report)?, args.get("locale").unwrap_or_default().to_owned()),
        };
        let locale = config["locale"].as_str().map_or(locale, str::to_owned);
        if !locale.is_empty() {
            report.data["locale"] = locale.as_str().into();
        }
        let whole = effective(&config, &locale);
        section.map_or_else(|| Ok(whole.clone()), |path| at(&whole, path).cloned())?
    };
    if let Some(section) = section {
        report.data["section"] = section.into();
    }
    let text = format!("{value:#}\n");
    match args.get("out") {
        Some(path) if path != "-" => output::file(args, report, Path::new(path), "json", text.as_bytes(), None)?,
        _ if args.flag("json") => report.data[key] = value,
        _ => std::io::stdout().lock().write_all(text.as_bytes())?,
    }
    Ok(())
}
