use crate::{Failure, Result};
use std::collections::{BTreeMap, BTreeSet};

pub const HELP: &str = "\
postext-native COMMAND INPUT... [OPTIONS]

  info [--pages]                 Print an inventory and optional page counts
  check [--preflight]            Check a book and report editorial problems
  pack [--no-auto-thumbnail]     Build a .postext archive
  design [--parts LIST]          Take the design of a book into a design file
  config --json-schema|--effective [--section PATH]
                                 Print the schema or the settings with defaults
  build --pdf F --epub F ...     Compose once and write several files (--watch)
  diagram FILE|BOOK              Draw one diagram cropped, or --all, with its check
  fonts FAMILY...|BOOK [--weights LIST]
                                 Download font families into the cache of the user
  diff BASE HEAD                 Compare the pages of two books
  join BOOK PART... [--dry-run]  Add chapters of other books and Markdown files
  unpack [--force]               Extract an archive to a project directory
  image --page LABEL             Write one page (use '#1' for physical page 1)
  images [--pages SET]           Write pages to a folder
  pdf                            Publish a tagged or press-ready PDF
  cover                          Write the print cover of a version, or a picture of it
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
--hyphenation-exceptions [LANG=]FILE
--all-variants  --variants a,b  --out-pattern {name}.{variant}.{ext}  --jobs N
--threads N|auto  Set the paragraphs of a long book on N threads (default auto)
--images DIR  --summary FILE  --title TEXT  --max-images N  --fail-on-change (diff)
--comment gitlab|bitbucket|azure  --artifacts-url URL (diff)
--docx-variant NAME  --idml-lines keep  --jats-math tex  --braille-grade 1 (build)
--id ID  --index N  --all  --lang mermaid|dot|d2|plantuml  --width column|page|8cm|60%
--fit column|natural  --theme NAME  --nudge ID:X,Y  --pad LENGTH  --svg-fonts embed|none
--background transparent|paper|COLOR  --check-only  --watch (diagram)
--chapters add:5,replace,skip  --rename OLD=NEW (join)
--design FILE  --design-parts LIST  --composition TAG|auto  --preset article
--resources DIR  --fonts DIR  --font-dir DIR  --system-fonts  --cache-dir DIR
--no-offline  Download the fonts that a book names and nothing has
--strict
--review-conditions  Keep the text of every version, marked (pdf, html)
--switcher  Write every version in one page with a list to choose from (html)
--answer-key FILE  --exercise-keys embed|omit (html, epub)  --mode multi|single (html)
--optimize-images  --max-image-side PX  --image-quality N  --convert-webp
--marketplace com|co.uk|de|... (epub)
--fail-on KIND,...  --report-format json|github|sarif|gitlab|junit  --report-file FILE
--path-prefix DIR  --layout fixed|reflowable  --format png|jpeg|webp|svg
--pdfa LEVEL|none  --pdfua 1|2|none  --pdfx x4|x1a|none  --profile NAME|FILE
--color-space rgb|grayscale|cmyk  --no-accessible  --no-outlines  --page-negative
--die-line page|none  --formula-mathml auto|associated|structure|none
--no-viewer-actions  --with-pdf (jats, bits)
--print-version ID  --sheet cover|jacket|endpaper-front|endpaper-back
--zone front|back|spine|flapFront|flapBack|sheet  --guides  --bleed-guide (cover)
--dpi N  --quality N  --print-preview  --pattern page-{n:03}  --scorm-version 1.2|2004
--format brf|pef  --code ueb|es|fr  --grade 1|2  --cells N  --lines N
--math-code nemeth|latex  --duplex  --date YYYY-MM-DD
--tag-set publishing|archiving|authoring  --jats-version 1.4|1.3  --bits-version 2.2|2.1
--variant semantic|formatted|facsimile (docx)  --no-embed-fonts  --no-include-source
--images embed|link  --lines keep|reflow  --text thread|frames (idml)
--spreads single|facing  --conditions all|active  --fonts (collect redistributable IDML faces)
--document PATH  --links DIR  --layout auto|pages|flow (import-idml)
--conditions when|all|visible  --changes accept|reject  --hidden
--non-printing  --pasteboard  --no-masters  --force (project folder)
--template FILE  --report  --no-split  --no-auto-thumbnail  --dry-run (review)
--citation-style configured|numbered (default configured)
--profile none|pmc|scielo  --math mathml+tex|mathml|tex  --references both|element|mixed
--figures original|png|tiff  --asset-dir DIR  --package zip|pmc|meca
--crossref FILE  --depositor-name NAME  --depositor-email ADDRESS  --registrant NAME
--resource-url URL  --timestamp YYYYMMDDhhmmss
Work is offline without --no-offline, except for the fonts command. Unsupported options fail without invoking a host program.";

/// The publications of `build`, in the order that they are written.
pub const TARGETS: &[&str] = &["pdf", "html", "epub", "images", "docx", "idml", "jats", "bits", "brf"];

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
    if matches!(key, "report-format" | "report-file" | "path-prefix") {
        return Some(Value);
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
    if command == "fonts" && key == "weights" {
        return Some(Value);
    }
    if command == "idml" && key == "fonts" {
        return Some(Flag);
    }
    if command == "join" {
        return match key {
            "chapters" | "rename" | "locale" => Some(Value),
            "dry-run" => Some(Flag),
            _ => None,
        };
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
    if key == "system-fonts" && command != "pack" {
        return Some(Flag);
    }
    if command == "pack" {
        return match key {
            "id" | "description" | "thumbnail" => Some(Value),
            "auto-thumbnail" => Some(Flag),
            _ => None,
        };
    }
    if command == "design" && matches!(key, "parts" | "design-name" | "id" | "description") {
        return Some(Value);
    }
    if command == "build" {
        return match key {
            "watch" => Some(Flag),
            // A proof is not a delivery.
            "review-conditions" => None,
            "answer-key" | "exercise-keys" => Some(Value),
            _ if TARGETS.contains(&key) => Some(Value),
            _ => own(key).and_then(|(target, key)| option(target, key)).or_else(|| shared(key)),
        };
    }
    if matches!(command, "pdf" | "html" | "epub" | "jats" | "bits" | "diff") {
        match key {
            "all-variants" => return Some(Flag),
            "variants" => return Some(Value),
            "out-pattern" | "jobs" if command != "diff" => return Some(Value),
            _ => (),
        }
    }
    match (command, key) {
        ("html", "assets") | ("html" | "epub", "answer-key" | "exercise-keys") => Some(Value),
        ("html", "switcher") => Some(Flag),
        (
            "diff",
            "comment" | "artifacts-url" | "images" | "max-images" | "image-url" | "summary" | "title" | "dpi"
            | "format" | "quality",
        ) => Some(Value),
        ("diff", "fail-on-change" | "print-preview") => Some(Flag),
        (_, "design" | "design-parts" | "composition" | "preset" | "hyphenation-exceptions" | "threads") => Some(Value),
        (
            "diagram",
            "format" | "id" | "index" | "lang" | "width" | "fit" | "theme" | "nudge" | "pad" | "background"
            | "svg-fonts" | "dpi" | "quality" | "pattern" | "color-space" | "profile",
        ) => Some(Value),
        ("diagram", "all" | "check-only" | "watch" | "accessible") => Some(Flag),
        ("config", "section") => Some(Value),
        ("config", "json-schema" | "effective") => Some(Flag),
        (_, "set" | "chapters" | "markdown" | "when" | "var" | "variant" | "fail-on") => Some(Value),
        (_, "strict") | ("info", "pages") | ("check", "preflight" | "all-variants") => Some(Flag),
        (
            "pdf" | "cover",
            "pdfa" | "pdfua" | "pdfx" | "profile" | "color-space" | "title" | "author" | "language" | "publisher"
            | "description" | "date" | "rights" | "die-line" | "formula-mathml",
        ) => Some(Value),
        ("pdf" | "cover", "outlines" | "accessible" | "viewer-actions" | "page-negative") => Some(Flag),
        ("idml", "images" | "lines" | "spreads" | "text" | "title" | "conditions") => Some(Value),
        ("pdf" | "html", "review-conditions") => Some(Flag),
        ("docx", "embed-fonts" | "include-source") => Some(Flag),
        ("jats" | "bits", "with-pdf") | ("cover", "guides" | "bleed-guide") => Some(Flag),
        ("cover", "print-version" | "sheet" | "zone" | "format" | "dpi" | "quality") => Some(Value),
        ("image" | "images" | "cover", "print-preview") => Some(Flag),
        ("images", "jobs") => Some(Value),
        ("image", "page") | ("images", "pages" | "pattern") => Some(Value),
        ("image" | "images", "format" | "dpi" | "quality") => Some(Value),
        (
            "html" | "epub" | "scorm",
            "layout" | "title" | "author" | "publisher" | "description" | "language" | "date" | "rights" | "cover",
        ) => Some(Value),
        ("html", "mode") => Some(Value),
        ("html" | "epub" | "scorm", "embed-fonts") | ("epub", "optimize-images" | "convert-webp") => Some(Flag),
        ("epub", "max-image-side" | "image-quality" | "marketplace") => Some(Value),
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

/// The target of an option such as `--idml-lines`, and its name there.
fn own(key: &str) -> Option<(&'static str, &str)> {
    let (first, name) = key.split_once('-')?;
    match (first, name) {
        ("braille", "math") => Some(("brf", "math-code")),
        ("braille", name) => Some(("brf", name)),
        ("docx", "fonts") => Some(("docx", "embed-fonts")),
        ("jats" | "bits", "version") => Some((if first == "jats" { "jats" } else { "bits" }, key)),
        ("docx" | "idml" | "jats" | "bits", name) => Some((TARGETS.iter().find(|target| **target == first)?, name)),
        _ => None,
    }
}

/// An option of `build` without the name of a target.
fn shared(key: &str) -> Option<Kind> {
    ["pdf", "html", "epub", "images"].into_iter().find_map(|target| option(target, key))
}

impl Args {
    /// Whether the run writes a publication.
    pub fn writes(&self, target: &str) -> bool {
        self.command == target || (self.command == "build" && self.get(target).is_some())
    }

    /// The options of one publication of `build`.
    pub fn target(&self, target: &str) -> Option<Self> {
        let path = self.get(target)?;
        let mut out = Self { command: target.into(), inputs: self.inputs.clone(), ..Self::default() };
        for (key, values) in &self.values {
            let name = match own(key) {
                Some((other, name)) if other == target => name,
                Some(_) => continue,
                None if TARGETS.contains(&key.as_str()) || (target == "docx" && key == "variant") => continue,
                None if option(target, key).is_some() => key,
                None => continue,
            };
            out.values.insert(name.to_owned(), values.clone());
        }
        out.set("out", path);
        if matches!(target, "jats" | "bits") && out.get("package").is_some() && self.get("pdf").is_some() {
            out.set("with-pdf", "true");
        }
        Some(out)
    }

    pub fn set(&mut self, key: &str, value: &str) {
        self.values.insert(key.into(), vec![value.into()]);
    }

    pub fn remove(&mut self, key: &str) {
        self.values.remove(key);
    }

    pub fn parse(command: &str, args: &[String]) -> Result<Self> {
        if !matches!(
            command,
            "info"
                | "check"
                | "pack"
                | "unpack"
                | "design"
                | "config"
                | "build"
                | "diff"
                | "diagram"
                | "fonts"
                | "join"
                | "image"
                | "images"
                | "pdf"
                | "cover"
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
                "-c" => "chapters",
                "-f" => "format",
                "-j" => "jobs",
                "-l" => "locale",
                "-n" => "dry-run",
                "-p" if command == "image" => "page",
                "-p" => "pages",
                "-s" => "set",
                "-t" => "template",
                "-w" => "watch",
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
        if command == "diff" && (out.inputs.len() != 2 || out.inputs.iter().any(|input| input == "-")) {
            return Err(Failure::usage("diff takes two books: the base and the head"));
        }
        if command == "join" && out.inputs.len() < 2 {
            return Err(Failure::usage(
                "Give the book (folder or .postext) and the files whose chapters join it (.postext books, book folders, Markdown chapters)",
            ));
        }
        if command == "config" {
            let schema = out.flag("json-schema");
            if schema == out.flag("effective") {
                return Err(Failure::usage(
                    "Give --json-schema (the schema of a configuration) or --effective (a configuration with its defaults filled in)",
                ));
            }
            if schema && !out.inputs.is_empty() {
                return Err(Failure::usage("--json-schema reads no book: it is the same for every configuration"));
            }
            if out.inputs.is_empty() {
                return Ok(out);
            }
        }
        if out.inputs.is_empty()
            || (out.inputs.len() != 1
                && !matches!(command, "diagram" | "fonts")
                && (command == "unpack" || out.inputs.iter().any(|v| v == "-")))
            || out.inputs.iter().filter(|v| *v == "-").count() > 1
        {
            return Err(Failure::usage("Give a project, Markdown sources or a single stdin stream"));
        }
        if out.get("out") == Some("-") && matches!(command, "images" | "unpack") {
            return Err(Failure::usage("This command needs an output directory"));
        }
        if out.get("offline") == Some("false") && cfg!(not(feature = "download")) {
            return Err(Failure::usage(
                "This executable was built without the `download` feature: it works offline only",
            ));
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
