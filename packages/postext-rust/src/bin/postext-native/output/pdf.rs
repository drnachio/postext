//! CLI spelling and file access for the in-process PDF writer.
use super::{Args, ExportOptions, Failure, Limits, Result, input, scholarly};
use postext::engine::{color::PressProfile, publication::pdf::ColorSpace};
use serde_json::{Value, json};
use std::path::Path;

/// The settings of the PDF, made when the project has none.
fn generation(v: &mut Value) -> Result<&mut Value> {
    let own = &mut v["pdfGeneration"];
    if own.is_null() {
        *own = json!({})
    }
    if own.is_object() { Ok(own) } else { Err(Failure::usage("Expected a PDF configuration object")) }
}

/// Options that stand for settings, so that the notices about the settings
/// see them too.
pub(crate) fn apply(args: &Args, v: &mut Value) -> Result<()> {
    if let Some(mode) = args.get("formula-mathml") {
        if !matches!(mode, "auto" | "associated" | "structure" | "none") {
            return Err(Failure::usage("--formula-mathml takes auto, associated, structure or none"));
        }
        generation(v)?["formulaMathML"] = mode.into();
    }
    if args.get("pdfa").is_some() || args.get("pdfua").is_some() {
        let mut targets: Vec<_> = v["pdfGeneration"]["conformance"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        for key in ["pdfa", "pdfua"] {
            let Some(value) = args.get(key) else { continue };
            let text = value.to_ascii_lowercase();
            let level = text.strip_prefix(key).map(|s| s.strip_prefix('-').unwrap_or(s)).unwrap_or(&text);
            targets.retain(|v| !v.starts_with(&format!("{key}-")));
            if level == "none" {
                continue;
            }
            let target = format!("{key}-{level}");
            if !postext::engine::publication::pdf::supports_target(&target) {
                return Err(Failure::usage(format!("Unknown --{key} level {value}")));
            }
            targets.push(target);
        }
        generation(v)?["conformance"] = targets.into();
    }
    for name in ["profile", "pdfx", "die-line"] {
        let Some(value) = args.get(name) else { continue };
        let print = &mut v["print"];
        if print.is_null() {
            *print = json!({})
        }
        if !print.is_object() {
            return Err(Failure::usage("Expected a print configuration object"));
        }
        if name == "pdfx" {
            print["standard"] = match value {
                "none" => "none",
                "x4" | "pdfx4" => "pdfx4",
                "x1a" | "pdfx1a" => "pdfx1a",
                _ => return Err(Failure::usage("--pdfx takes none, x1a or x4")),
            }
            .into();
        } else if name == "die-line" {
            if !matches!(value, "page" | "none") {
                return Err(Failure::usage("--die-line takes page or none"));
            }
            if !print["dieLine"].is_object() {
                print["dieLine"] = json!({});
            }
            print["dieLine"]["output"] = value.into();
        } else if PressProfile::find(value).is_some() {
            print["outputProfile"] = value.into();
        } else {
            let path = Path::new(value);
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .filter(|_| path.is_file())
                .ok_or_else(|| Failure::usage("--profile takes a catalog name or local ICC file"))?;
            print["outputProfile"] = "custom".into();
            print["customProfile"] = json!({"name":name,"fileId":name});
        }
    }
    Ok(())
}

/// The moment that a reproducible build sets, in seconds.
fn epoch() -> Result<Option<u64>> {
    let read = |raw: String| raw.parse().map_err(|_| Failure::usage("Invalid SOURCE_DATE_EPOCH"));
    std::env::var("SOURCE_DATE_EPOCH").ok().map(read).transpose()
}

fn instant(seconds: u64) -> Result<String> {
    let s = scholarly::utc(seconds)?;
    Ok(format!("{}-{}-{}T{}:{}:{}Z", &s[..4], &s[4..6], &s[6..8], &s[8..10], &s[10..12], &s[12..]))
}

/// When a file is made: now, or the moment that a reproducible build sets.
pub(super) fn made() -> Result<String> {
    let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    instant(epoch()?.unwrap_or_else(now))
}

pub(crate) fn configure(o: &mut ExportOptions, args: &Args) -> Result<()> {
    if let Some(seconds) = epoch()? {
        o.metadata.modified = instant(seconds)?;
    }
    let pdf = &mut o.pdf;
    let flag = |name| args.get(name).map(|_| args.flag(name));
    pdf.accessible = flag("accessible");
    pdf.outlines = flag("outlines");
    pdf.viewer_actions = flag("viewer-actions");
    pdf.page_negative = args.flag("page-negative");
    pdf.color_space = match args.get("color-space") {
        None => None,
        Some("rgb") => Some(ColorSpace::Rgb),
        Some("cmyk") => Some(ColorSpace::Cmyk),
        Some("grayscale") => Some(ColorSpace::Grayscale),
        _ => return Err(Failure::usage("--color-space takes rgb, cmyk or grayscale")),
    };
    if matches!(args.command.as_str(), "pdf" | "cover" | "diagram")
        && let Some(name) = args.get("profile")
        && PressProfile::find(name).is_none()
    {
        pdf.output_profile = Some(input::bytes(Path::new(name), Limits::default().file_bytes)?);
    }
    Ok(())
}
