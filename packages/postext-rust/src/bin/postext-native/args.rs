use crate::{Failure, Result};
use std::collections::{BTreeMap, BTreeSet};

pub const HELP: &str = "\
postext-native COMMAND INPUT... [OPTIONS]

  info [--pages]                 Print an inventory and optional page counts
  check [--preflight]            Check a book and report editorial problems
  pack [--no-auto-thumbnail]     Build a .postext archive
  unpack [--force]               Extract an archive to a project directory
  image --page LABEL             Write one page (use '#1' for physical page 1)
  images [--pages SET]           Write pages to a folder
  pdf                            Publish a tagged or press-ready PDF
  html | epub | scorm            Publish a fixed or reflowable book
  docx                           Export an editable Word document
  idml                           Export editable InDesign pages and stories
  import-idml FILE               Convert an InDesign document or a bundled delivery
  import-docx FILE [BOOK]        Convert Word, or apply a returned review to its book
  jats | bits                    Export XML, figure files or a delivery archive
  brf | pef                      Transcribe a logical edition without print layout

Read a .postext file, a project directory, Markdown files or '-' for stdin.
Use -o PATH or -o - for the publication on stdout. --json appends a report.
--locale TAG  --config FILE  --set PATH=VALUE  --chapters 1,3-5
--resources DIR  --fonts DIR  --font-dir DIR  --cache-dir DIR  --offline  --strict
--fail-on KIND,...  --layout fixed|reflowable  --format png|jpeg|webp|svg
--pdfa LEVEL|none  --pdfua 1|2|none  --pdfx x4|x1a|none  --profile NAME|FILE
--color-space rgb|grayscale|cmyk  --no-accessible  --no-outlines  --page-negative
--no-viewer-actions  --with-pdf (jats, bits)
--dpi N  --quality N  --pattern page-{n:03}  --scorm-version 1.2|2004
--format brf|pef  --code ueb|es|fr  --grade 1|2  --cells N  --lines N
--math-code nemeth|latex  --duplex  --date YYYY-MM-DD
--tag-set publishing|archiving|authoring  --jats-version 1.4|1.3  --bits-version 2.2|2.1
--variant semantic|formatted|facsimile (docx)  --no-embed-fonts  --no-include-source
--images embed|link  --lines keep|reflow  --text thread|frames (idml)
--spreads single|facing  --fonts (collect redistributable IDML faces)
--document PATH  --links DIR  --layout auto|pages|flow (import-idml)
--conditions when|all|visible  --changes accept|reject  --hidden
--non-printing  --pasteboard  --no-masters  --force (project folder)
--template FILE  --report  --no-split  --no-auto-thumbnail  --dry-run (review)
--citation-style configured|numbered (default configured)
--profile none|pmc|scielo  --math mathml+tex|mathml|tex  --references both|element|mixed
--figures original|png|tiff  --asset-dir DIR  --package zip|pmc|meca
--crossref FILE  --depositor-name NAME  --depositor-email ADDRESS  --registrant NAME
--resource-url URL  --timestamp YYYYMMDDhhmmss
All work is offline. Unsupported options fail without invoking a host program.";

#[derive(Clone, Default)]
pub struct Args {
    pub command: String,
    pub inputs: Vec<String>,
    values: BTreeMap<String, Vec<String>>,
    pub fail_on: BTreeSet<String>,
}

enum Kind {
    Flag,
    Value,
}

fn option(command: &str, key: &str) -> Option<Kind> {
    use Kind::*;
    if matches!(key, "json" | "quiet" | "color" | "verbose" | "offline" | "help") {
        return Some(Flag);
    }
    if key == "out" && !matches!(command, "info" | "check") {
        return Some(Value);
    }
    if command == "import-idml" {
        return match key {
            "document" | "layout" | "conditions" | "changes" | "links" | "font-dir" | "locale" | "name" => Some(Value),
            "report" | "hidden" | "pasteboard" | "non-printing" | "masters" | "auto-thumbnail" | "force" => Some(Flag),
            _ => None,
        };
    }
    if command == "import-docx" {
        return match key {
            "template" | "config" | "locale" | "name" | "font-dir" | "resources" => Some(Value),
            "report" | "split" | "auto-thumbnail" | "dry-run" | "force" => Some(Flag),
            _ => None,
        };
    }
    if command == "idml" && key == "fonts" {
        return Some(Flag);
    }
    if command == "unpack" {
        return (key == "force").then_some(Flag);
    }
    if key == "cache-dir" && command != "pack" {
        return Some(Value);
    }
    if matches!(key, "config" | "locale" | "name" | "identifier" | "resources" | "fonts" | "font-dir") {
        return Some(Value);
    }
    if command == "pack" {
        return match key {
            "id" | "description" | "thumbnail" => Some(Value),
            "auto-thumbnail" => Some(Flag),
            _ => None,
        };
    }
    match (command, key) {
        (_, "set" | "chapters" | "markdown" | "when" | "var" | "variant" | "fail-on") => Some(Value),
        (_, "strict") | ("info", "pages") | ("check", "preflight") => Some(Flag),
        (
            "pdf",
            "pdfa" | "pdfua" | "pdfx" | "profile" | "color-space" | "title" | "author" | "language" | "publisher"
            | "description" | "date" | "rights",
        ) => Some(Value),
        ("pdf", "outlines" | "accessible" | "viewer-actions" | "page-negative") => Some(Flag),
        ("idml", "images" | "lines" | "spreads" | "text" | "title" | "conditions") => Some(Value),
        ("docx", "embed-fonts" | "include-source") => Some(Flag),
        ("jats" | "bits", "with-pdf") => Some(Flag),
        ("image", "page") | ("images", "pages" | "pattern") => Some(Value),
        ("image" | "images", "format" | "dpi" | "quality") => Some(Value),
        (
            "html" | "epub" | "scorm",
            "layout" | "title" | "author" | "publisher" | "description" | "language" | "date" | "rights" | "cover",
        ) => Some(Value),
        ("html" | "epub" | "scorm", "embed-fonts") => Some(Flag),
        ("scorm", "scorm-version" | "passing-score") => Some(Value),
        (
            "jats" | "bits",
            "math" | "citation-style" | "references" | "figures" | "package" | "asset-dir" | "title" | "author"
            | "publisher" | "language" | "date",
        ) => Some(Value),
        ("bits", "bits-version") => Some(Value),
        (
            "jats",
            "tag-set" | "jats-version" | "profile" | "crossref" | "depositor-name" | "depositor-email" | "registrant"
            | "resource-url" | "timestamp",
        ) => Some(Value),
        (
            "brf" | "pef",
            "format" | "code" | "grade" | "cells" | "lines" | "math-code" | "title" | "author" | "date" | "language",
        ) => Some(Value),
        ("brf" | "pef", "duplex") => Some(Flag),
        _ => None,
    }
}

impl Args {
    pub fn parse(command: &str, args: &[String]) -> Result<Self> {
        if !matches!(
            command,
            "info"
                | "check"
                | "pack"
                | "unpack"
                | "image"
                | "images"
                | "pdf"
                | "html"
                | "epub"
                | "scorm"
                | "brf"
                | "pef"
                | "docx"
                | "idml"
                | "import-idml"
                | "import-docx"
                | "jats"
                | "bits"
        ) {
            return Err(Failure::usage(format!("Unknown native command {command:?}. See --help.")));
        }
        let mut out = Self { command: command.into(), ..Self::default() };
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            if arg == "--" {
                out.inputs.extend(rest.cloned());
                break;
            }
            if arg == "-" || !arg.starts_with('-') {
                out.inputs.push(arg.clone());
                continue;
            }
            let arg = match arg.as_str() {
                "-o" => "out",
                "-q" => "quiet",
                "-v" => "verbose",
                "-h" => "help",
                key => key.strip_prefix("--").ok_or_else(|| Failure::usage(format!("Unknown option {key}")))?,
            };
            let (name, value) = arg.split_once('=').map_or((arg, None), |(n, v)| (n, Some(v)));
            let key = name.strip_prefix("no-").unwrap_or(name);
            let value = match option(command, key) {
                Some(Kind::Flag) if value.is_none() => (key == name).to_string(),
                Some(Kind::Value) if key == name => {
                    let text = value.or_else(|| rest.next().map(String::as_str).filter(|v| !v.starts_with("--")));
                    text.filter(|v| !v.is_empty())
                        .ok_or_else(|| Failure::usage(format!("--{name} needs a value")))?
                        .to_owned()
                }
                _ => return Err(Failure::usage(format!("Unsupported option --{name} for native {command}"))),
            };
            out.values.entry(key.to_owned()).or_default().push(value);
        }
        if out.flag("help") {
            return Ok(out);
        }
        if command == "import-idml" {
            if out.inputs.len() != 1 {
                return Err(Failure::usage("Give one .idml file, or one zipped InDesign package, to import"));
            }
            if out.get("out") == Some("-") {
                return Err(Failure::usage("A book is a folder or a .postext file: give -o a path"));
            }
        }
        if command == "import-docx" {
            if !(1..=2).contains(&out.inputs.len()) {
                return Err(Failure::usage("Give a Word file and optionally the original book"));
            }
            if out.inputs.len() == 2
                && (out.get("out").is_some()
                    || ["template", "name", "split", "auto-thumbnail", "force"].iter().any(|k| out.get(k).is_some()))
            {
                return Err(Failure::usage(
                    "Name the original book to apply edits in place. Conversion options only apply to new projects.",
                ));
            }
            if out.inputs.len() == 1 && (out.flag("dry-run") || out.get("resources").is_some()) {
                return Err(Failure::usage("--dry-run and --resources require the original book"));
            }
        }
        if out.inputs.is_empty()
            || (out.inputs.len() != 1 && (command == "unpack" || out.inputs.iter().any(|v| v == "-")))
        {
            return Err(Failure::usage("Give a project, Markdown sources or a single stdin stream"));
        }
        if out.get("out") == Some("-") && matches!(command, "images" | "unpack") {
            return Err(Failure::usage("This command needs an output directory"));
        }
        if out.get("offline") == Some("false") {
            return Err(Failure::usage("The native executable only supports offline operation"));
        }
        if let Some(list) = out.get("fail-on") {
            let names: BTreeSet<String> =
                list.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect();
            if names.is_empty()
                || names.iter().any(|s| {
                    !s.as_bytes()[0].is_ascii_alphabetic()
                        || s.chars().any(|c| !c.is_ascii_alphanumeric() && !".-_".contains(c))
                })
            {
                return Err(Failure::usage("Expected a comma-separated list of problem names for --fail-on"));
            }
            out.fail_on = names;
        }
        if command == "idml" && out.get("out") == Some("-") && (out.flag("fonts") || out.get("images") == Some("link"))
        {
            return Err(Failure::usage("Linked pictures and font companions require an IDML output filename"));
        }
        if command == "docx" && !matches!(out.word_design(), "semantic" | "formatted" | "facsimile") {
            return Err(Failure::usage("Expected --variant semantic, formatted or facsimile"));
        }
        Ok(out)
    }
    pub fn word_design(&self) -> &str {
        self.get("variant").unwrap_or("formatted")
    }
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key)?.last().map(String::as_str)
    }
    pub fn flag(&self, key: &str) -> bool {
        self.get(key) == Some("true")
    }
    pub fn list(&self, key: &str) -> impl Iterator<Item = &str> {
        self.values.get(key).into_iter().flatten().map(String::as_str)
    }
    pub fn number<T: std::str::FromStr + PartialOrd + Copy + std::fmt::Display>(
        &self,
        key: &str,
        min: T,
        max: T,
        default: T,
    ) -> Result<T> {
        let Some(value) = self.get(key) else { return Ok(default) };
        value
            .parse()
            .ok()
            .filter(|v| *v >= min && *v <= max)
            .ok_or_else(|| Failure::usage(format!("--{key} must be between {min} and {max}")))
    }
}

pub fn chapters(spec: &str, count: usize) -> Result<Vec<usize>> {
    let bad = || Failure::usage(format!("Invalid chapter selection {spec:?} for {count} chapters"));
    let mut selected = BTreeSet::new();
    for part in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (a, b) = part.split_once('-').map_or((part, None), |(a, b)| (a, Some(b)));
        let start = a.parse::<usize>().ok().filter(|&v| (1..=count).contains(&v)).ok_or_else(bad)?;
        let end = match b {
            Some("") => count,
            None => start,
            Some(s) => s.parse::<usize>().map_err(|_| bad())?.min(count),
        };
        if end < start {
            return Err(bad());
        }
        selected.extend(start - 1..end);
    }
    if selected.is_empty() {
        return Err(bad());
    }
    Ok(selected.into_iter().collect())
}
