//! `postext-native diagram`: draw one diagram, or those of a book, cropped
//! to the drawing, with its check.
use crate::{
    Args, Failure, Report, Result, build,
    input::{self, Book},
    output, settings, terminal,
};
use postext::engine::{
    CancellationToken, Chapter, Color, Document, Format, Limits,
    diagrams::{DiagramDrawing, DiagramSlot, DiagramSource, DrawOptions, SheetOptions},
};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

const PROBLEMS: &[&str] = &[
    "syntaxError",
    "typeUnsupported",
    "styleIgnored",
    "unknownClass",
    "unknownTheme",
    "chartDataMissing",
    "scaled",
    "hairline",
    "textTooSmall",
    "staleHint",
];

/// The language of a file by its extension.
fn language(path: &str) -> Option<&'static str> {
    match input::ext(Path::new(path)).as_str() {
        "mmd" | "mermaid" => Some("mermaid"),
        "dot" | "gv" => Some("dot"),
        "d2" => Some("d2"),
        "puml" | "plantuml" => Some("plantuml"),
        _ => None,
    }
}

/// A file of a diagram, or stdin, instead of a book.
fn alone(input: &str) -> bool {
    input == "-" || language(input).is_some()
}

/// A diagram with the file that it is written in.
struct Target {
    source: DiagramSource,
    file: String,
    chapter: Option<String>,
}

impl Target {
    /// Where a problem is, by the line of the source that it names.
    fn at(&self, line: Option<u64>) -> String {
        let first = self.source.line;
        let line = line.map_or_else(|| first.saturating_sub(1).max(1), |n| (first + n as usize).saturating_sub(1));
        format!("{}:{line}", self.file)
    }
}

/// A length such as `8cm` or `480px`, in document pixels.
fn length(raw: &str, name: &str, dpi: f64) -> Result<f64> {
    let text = raw.trim();
    let split = text.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(text.len());
    let size = text[..split].parse::<f64>().ok().filter(|_| text.starts_with(|c: char| c.is_ascii_digit()));
    let unit = match text[split..].trim().to_ascii_lowercase().as_str() {
        "mm" => dpi / 25.4,
        "cm" => dpi / 2.54,
        "in" => dpi,
        "pt" => dpi / 72.,
        "px" => 1.,
        _ => 0.,
    };
    size.filter(|_| unit > 0.)
        .map(|size| size * unit)
        .ok_or_else(|| Failure::usage(format!("--{name}: {raw:?} is not a length (mm, cm, in, pt or px)")))
}

fn slot(args: &Args, dpi: f64) -> Result<Option<DiagramSlot>> {
    let Some(raw) = args.get("width").map(str::trim) else { return Ok(None) };
    Ok(Some(match (raw, raw.strip_suffix('%')) {
        ("column", _) => DiagramSlot::Column,
        ("page", _) => DiagramSlot::Page,
        (_, Some(share)) => {
            let share = share.trim().parse::<f64>().ok().filter(|v| *v > 0. && *v <= 100.);
            let share =
                share.ok_or_else(|| Failure::usage(format!("--width: a share runs from 1% to 100% ({raw:?})")))?;
            if share < 100. { DiagramSlot::Share(share / 100.) } else { DiagramSlot::Column }
        }
        _ => DiagramSlot::Length(length(raw, "width", dpi)?),
    }))
}

/// `ID:X,Y`, several in one value or in several.
fn nudge(args: &Args) -> Result<BTreeMap<String, (f64, f64)>> {
    let mut out = BTreeMap::new();
    for pair in args.list("nudge").flat_map(|raw| raw.split(|c: char| c.is_whitespace() || c == ';')) {
        if pair.is_empty() {
            continue;
        }
        let read = pair.rsplit_once(':').filter(|(id, _)| !id.is_empty()).and_then(|(id, at)| {
            let (x, y) = at.split_once(',')?;
            let number = |s: &str| s.parse::<f64>().ok().filter(|v| v.is_finite());
            Some((id.to_owned(), (number(x)?, number(y)?)))
        });
        let (id, at) = read.ok_or_else(|| {
            Failure::usage(format!("--nudge: {pair:?} reads no hint (write ID:X,Y, in em of the node labels)"))
        })?;
        out.insert(id, at);
    }
    Ok(out)
}

/// The book of the settings, and the diagrams to draw in it.
fn targets(args: &Args, report: &mut Report) -> Result<(Book, Document, Vec<Target>)> {
    let asked = args.get("lang").map(|name| {
        let known = match name.to_ascii_lowercase().as_str() {
            "mermaid" | "mmd" => "mermaid",
            "dot" | "graphviz" | "gv" => "dot",
            "d2" => "d2",
            "plantuml" | "puml" => "plantuml",
            _ => return Err(Failure::usage(format!("--lang takes mermaid, dot, d2 or plantuml (got {name:?})"))),
        };
        Ok(known)
    });
    let asked = asked.transpose()?;
    let (files, books): (Vec<_>, Vec<_>) = args.inputs.iter().partition(|input| alone(input));
    let mut ids: Vec<_> = args.list("id").map(str::to_owned).collect();
    let mut own = args.clone();
    own.inputs = books
        .into_iter()
        .map(|input| match input.split_once('#') {
            Some((path, id)) if !path.is_empty() && !Path::new(input).exists() => {
                ids.push(id.to_owned());
                path.to_owned()
            }
            _ => input.clone(),
        })
        .collect();
    let has_book = !own.inputs.is_empty();
    let book = if has_book {
        input::open(&own)?
    } else {
        // Diagrams outside a book, in the settings by default and those of
        // the options.
        let config = settings::read(args)?;
        let locale = args.get("locale").or_else(|| config["locale"].as_str()).unwrap_or("en").to_owned();
        let doc = Document::book("diagram", &locale, vec![Chapter::new("diagram.md", "", "")], config)?;
        Book { doc, kind: "markdown", base: "diagram".into(), chapters: None, sources: vec![] }
    };
    let document = settings::apply(&book, &own, report)?;
    let mut out = Vec::new();
    for file in files {
        let bytes = input::bytes(Path::new(file), Limits::default().file_bytes)?;
        let text = std::str::from_utf8(&bytes).map_err(|_| Failure::new(format!("Invalid UTF-8 in {file}")))?;
        let language = asked.or_else(|| language(file)).unwrap_or("mermaid");
        let (id, file) = if file == "-" {
            ("stdin", "<stdin>")
        } else {
            (Path::new(file).file_stem().and_then(|s| s.to_str()).unwrap_or("diagram"), file.as_str())
        };
        let source = DiagramSource::new(id, language, text).expect("a known language");
        out.push(Target { source, file: file.into(), chapter: None });
    }
    if has_book {
        let all = document.diagrams()?.into_iter().map(|source| {
            let Some(range) = source.range else {
                return Target { file: format!("resource {}", source.id), source, chapter: None };
            };
            let original = book.chapters.as_ref().map_or(range.chapter, |list| list[range.chapter]);
            let written = document.chapter(range.chapter).map_or("", |c| c.file.as_ref());
            let file = book.sources.get(original).map_or(written, String::as_str).to_owned();
            Target { source, chapter: Some(file.clone()), file }
        });
        out.extend(pick(all.collect(), &ids, args, &own.inputs.join(" "))?);
    }
    Ok((book, document, out))
}

/// Those of the book that the options name.
fn pick(mut all: Vec<Target>, ids: &[String], args: &Args, name: &str) -> Result<Vec<Target>> {
    let list = |all: &[Target]| {
        let names: Vec<_> = all.iter().take(12).map(|t| &*t.source.id).collect();
        format!("{}{}", names.join(", "), if all.len() > 12 { "…" } else { "" })
    };
    if all.is_empty() && ids.is_empty() {
        return Err(Failure::usage(format!("{name} holds no diagram")));
    }
    if args.flag("all") {
        return Ok(all);
    }
    if !ids.is_empty() {
        let mut out = Vec::new();
        for id in ids {
            let find = |name: &str| all.iter().position(|t| &*t.source.id == name);
            let Some(at) = find(id).or_else(|| find(&format!("fig:{id}"))) else {
                let known = if all.is_empty() { String::new() } else { format!(" (the diagrams: {})", list(&all)) };
                return Err(Failure::usage(format!("No diagram {id:?}{known}")));
            };
            let Target { source, file, chapter } = &all[at];
            out.push(Target { source: source.clone(), file: file.clone(), chapter: chapter.clone() });
        }
        return Ok(out);
    }
    if args.get("index").is_some() {
        let index = args.number("index", 1, all.len(), 1)?;
        return Ok(vec![all.swap_remove(index - 1)]);
    }
    if all.len() == 1 {
        return Ok(all);
    }
    Err(Failure::usage(format!("{} diagrams: pick one with --id ({}), --index N or --all", all.len(), list(&all))))
}

/// Where the drawings go and how they are written.
struct Files {
    format: Format,
    folder: bool,
    check_only: bool,
}

fn files(args: &Args, count: usize) -> Result<Files> {
    let out = args.get("out").filter(|path| *path != "-");
    let named = out.map(|path| input::ext(Path::new(path))).unwrap_or_default();
    let read = |name: &str| match name {
        "svg" => Some(Format::Svg),
        "pdf" => Some(Format::Pdf),
        "png" => Some(Format::Png),
        "webp" => Some(Format::WebP),
        "jpg" | "jpeg" => Some(Format::Jpeg),
        _ => None,
    };
    let format = match args.get("format") {
        Some(name) => read(name).ok_or_else(|| Failure::usage("--format takes svg, pdf, png, webp or jpeg"))?,
        None => read(&named).unwrap_or(Format::Svg),
    };
    if count > 1 && args.get("out") == Some("-") {
        return Err(Failure::usage("-o - writes one diagram; give a folder for several"));
    }
    let check_only = args.flag("check-only");
    if count > 1 && !check_only && out.is_none() {
        return Err(Failure::usage(
            "Several diagrams: give -o a folder (with --pattern for the names) or --check-only",
        ));
    }
    let folder = count > 1 || out.is_some_and(|p| read(&named).is_none() && (p.ends_with('/') || args.flag("all")));
    Ok(Files { format, folder, check_only })
}

fn extension(format: Format) -> &'static str {
    match format {
        Format::Pdf => "pdf",
        Format::Png => "png",
        Format::WebP => "webp",
        Format::Jpeg => "jpg",
        _ => "svg",
    }
}

/// A name for a file out of words that may not suit one.
fn safe(text: &str) -> String {
    let split = |c: char| c.is_whitespace() || c.is_control() || "\\/:*?\"<>|".contains(c);
    let name = text.split(split).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-");
    let name = name.trim_matches('-');
    if name.is_empty() || name.bytes().all(|b| b == b'.') { "diagram".into() } else { name.into() }
}

fn file_name(pattern: &str, target: &Target, number: usize, format: Format) -> String {
    let chapter = target.chapter.as_deref().map(|name| safe(name.rsplit_once('.').map_or(name, |(stem, _)| stem)));
    pattern
        .replace("{id}", &safe(&target.source.id))
        .replace("{n}", &number.to_string())
        .replace("{chapter}", &chapter.unwrap_or_default())
        .replace("{format}", extension(format))
        .replace("{ext}", extension(format))
}

fn rounded(value: f64, by: f64) -> Value {
    let value = (value * by).round() / by;
    if value.fract() == 0. && value.abs() < 1e15 { (value as i64).into() } else { value.into() }
}

/// The check of a drawing, as the schema of the command describes it.
fn entry(target: &Target, d: &DiagramDrawing, warnings: &[Value], output: Option<&str>) -> Value {
    let mm = |px: f64| rounded(px * 25.4 / d.dpi, 10.);
    let pt = |px: f64| rounded(px * 72. / d.dpi, 100.);
    let format = target.source.format();
    let info = &d.info;
    let (width, height) = if d.failed { (0., 0.) } else { d.size() };
    let mut out = json!({
        "id":&*d.id, "source":format!("{}:{}", target.file, target.source.line), "format":format,
    });
    let place = |out: &mut Value, key: &str, value: Option<Value>| {
        if let Some(value) = value {
            out[key] = value;
        }
    };
    place(&mut out, "kind", info.kind.map(Into::into));
    out["theme"] = d.theme.as_ref().into();
    place(&mut out, "caption", target.source.caption().map(Into::into));
    out["width"] = json!({"context":d.slot.name(), "columnPx":rounded(d.column, 10.), "columnMm":mm(d.column),
        "slotPx":rounded(d.room, 10.), "slotMm":mm(d.room)});
    out["naturalPx"] = json!({"width":rounded(d.natural.0, 10.), "height":rounded(d.natural.1, 10.)});
    out["scale"] = rounded(d.scale, 1000.);
    out["printedMm"] = json!({"width":mm(width), "height":mm(height)});
    out["minStrokePt"] = pt(info.min_stroke * d.scale);
    out["minTextPt"] = pt(info.min_text * d.scale);
    out["alt"] = d.alt.as_ref().into();
    place(&mut out, "description", (!info.description.is_empty()).then(|| info.description.as_ref().into()));
    if !info.nodes.is_empty() {
        let nodes = info.nodes.iter().map(|n| {
            let mut node = json!({"id":&*n.id, "x":rounded(n.area.x * d.natural.0, 10.),
                "y":rounded(n.area.y * d.natural.1, 10.), "w":rounded(n.area.width * d.natural.0, 10.),
                "h":rounded(n.area.height * d.natural.1, 10.), "label":&*n.label});
            for (key, value) in [("link", &n.link), ("tooltip", &n.tooltip), ("target", &n.target)] {
                place(&mut node, key, value.as_deref().map(Into::into));
            }
            node
        });
        out["nodes"] = nodes.collect();
    }
    place(&mut out, "steps", (info.steps > 0).then(|| info.steps.into()));
    place(&mut out, "em", (info.em > 0.).then(|| rounded(info.em, 100.)));
    if !d.nudge.is_empty() {
        let moves: Map<_, _> = d
            .nudge
            .iter()
            .map(|(id, (x, y))| (id.clone(), json!({"x":rounded(*x, 1e6), "y":rounded(*y, 1e6)})))
            .collect();
        out["nudge"] = moves.into();
    }
    out["failed"] = d.failed.into();
    let sum = Sha256::digest(format!("{}\0{}", (d.scale * 1000.).round() / 1000., d.svg));
    let sum: String = sum.iter().map(|b| format!("{b:02x}")).collect();
    out["digest"] = format!("sha256:{sum}").into();
    place(&mut out, "output", output.map(Into::into));
    out["warnings"] = warnings
        .iter()
        .map(|w| {
            let mut row = json!({"kind":"diagram", "severity":w["severity"]});
            for (key, value) in w["data"].as_object().into_iter().flatten().filter(|(key, _)| *key != "resourceId") {
                row[key] = value.clone();
            }
            row["at"] = w["at"].clone();
            row
        })
        .collect();
    out
}

/// What is wrong with a drawing, in the shape of `check`.
fn warnings(target: &Target, d: &DiagramDrawing) -> Vec<Value> {
    let rows = d.findings.iter().map(|finding| {
        let mut data = finding.details.as_object().cloned().unwrap_or_default();
        data.shift_remove("kind");
        let grave = matches!(data.get("problem").and_then(Value::as_str), Some("syntaxError" | "typeUnsupported"));
        let severity = if d.failed && grave { "error" } else { "warning" };
        json!({"kind":"diagram", "severity":severity, "message":finding.message(),
            "at":target.at(data.get("line").and_then(Value::as_u64)), "data":data})
    });
    rows.collect()
}

/// The settings of the diagrams that are not used as they are written.
fn slips(d: &DiagramDrawing) -> Vec<Value> {
    let about = |path: &str| {
        let path = path.strip_prefix("htmlViewer.overrides.").unwrap_or(path);
        ["diagrams", "diagramThemes"].iter().any(|key| {
            path.strip_prefix(key).is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
        })
    };
    let found =
        d.view().findings().into_iter().filter(|f| matches!(f.kind(), "unknownConfigKey" | "configTypeMismatch"));
    let rows = found.filter(|f| f.details["path"].as_str().is_some_and(about) || f.details["suggestion"] == "diagrams");
    rows.map(|f| {
        let mut data = json!({"path":f.details["path"], "value":f.details["value"]});
        if let Some(name) = f.details.get("suggestion") {
            data["suggestion"] = name.clone();
        }
        json!({"kind":f.kind(), "severity":"warning", "message":f.message(), "at":"config", "data":data})
    })
    .collect()
}

fn once(args: &Args, report: &mut Report) -> Result<()> {
    if let Some(name) = args.fail_on.iter().find(|name| !PROBLEMS.contains(&name.as_str())) {
        return Err(Failure::usage(format!(
            "--fail-on: {name:?} is no problem of a diagram ({})",
            PROBLEMS.join(", ")
        )));
    }
    let start = Instant::now();
    let (_, document, targets) = targets(args, report)?;
    report.time("read", start);
    let plan = files(args, targets.len())?;
    let own = output::settings(args)?;
    let dpi = document.resolved_styles()?.page.dpi;
    let options = DrawOptions {
        slot: slot(args, dpi)?,
        fit: match args.get("fit") {
            None => None,
            Some("column") => Some(true),
            Some("natural") => Some(false),
            _ => return Err(Failure::usage("--fit takes column or natural")),
        },
        theme: args.get("theme").map(str::to_owned),
        nudge: nudge(args)?,
    };
    let padding = args.get("pad").map_or(Ok(0.), |raw| length(raw, "pad", dpi))?;
    let ground = match args.get("background") {
        None | Some("transparent" | "paper") => None,
        Some(name) => Some(
            Color::from_hex(name)
                .ok_or_else(|| Failure::usage("--background takes transparent, paper or a colour such as #ffffff"))?,
        ),
    };
    let faces = match args.get("svg-fonts") {
        None | Some("embed") => true,
        Some("none") => false,
        _ => return Err(Failure::usage("--svg-fonts takes embed or none")),
    };
    let start = Instant::now();
    let engine = input::engine(args, &document)?;
    report.time("fonts", start);
    let strict = args.flag("strict");
    let pattern = args.get("pattern").unwrap_or("{id}.{ext}");
    let cancel = CancellationToken::new();
    let (mut draw, mut write) = (0., 0.);
    let mut names = BTreeSet::new();
    let mut entries = Vec::new();
    let mut slips_told = false;
    for (i, target) in targets.iter().enumerate() {
        let start = Instant::now();
        let d = engine.draw_diagram(&document, &target.source, &options)?;
        draw += start.elapsed().as_secs_f64() * 1000.;
        if !slips_told {
            slips_told = true;
            let slips = slips(&d);
            report.changed |= strict && !slips.is_empty();
            slips.into_iter().for_each(|slip| report.warn(slip));
        }
        let sheet = SheetOptions {
            padding,
            ground: if args.get("background") == Some("paper") { Some(d.paper()) } else { ground },
        };
        let path = (!plan.check_only).then(|| {
            let name = file_name(pattern, target, i + 1, plan.format);
            match args.get("out") {
                Some(out) if plan.folder => Path::new(out).join(name),
                Some(out) => PathBuf::from(out),
                None => PathBuf::from(name),
            }
        });
        if let Some(path) = &path {
            if !names.insert(path.clone()) {
                return Err(Failure::usage(format!(
                    "Two diagrams would be written to {}: add {{n}} or {{chapter}} to --pattern",
                    path.display()
                )));
            }
            let start = Instant::now();
            let bytes = if plan.format == Format::Svg {
                let (svg, told) = d.to_svg(&sheet, faces)?;
                report.diagnostics(&told);
                svg.into_bytes()
            } else {
                let page = engine.diagram_sheet(&d, &sheet)?;
                let mut options = own.clone();
                if plan.format == Format::Pdf {
                    output::pdf::configure(&mut options, args)?;
                    options.pdf.outlines = Some(false);
                } else if plan.format != Format::Jpeg {
                    options.paper = Color::CLEAR;
                }
                let made = page.export_with(plan.format, &options, &cancel, |_| {})?;
                report.diagnostics(&made.diagnostics);
                made.bytes
            };
            let kind = if plan.format == Format::Jpeg { "jpeg" } else { extension(plan.format) };
            output::file(args, report, path, kind, &bytes, None)?;
            write += start.elapsed().as_secs_f64() * 1000.;
        }
        let told = warnings(target, &d);
        let named = |name: &str| told.iter().any(|w| w["data"]["problem"] == name);
        report.changed |= d.failed || (strict && !told.is_empty()) || args.fail_on.iter().any(|name| named(name));
        let (w, h) = d.size();
        let mm = |px: f64| ((px + padding * 2.) * 254. / d.dpi).round() / 10.;
        let place = if d.slot == DiagramSlot::Page { "text block" } else { "column" };
        let drawn = || format!("{} % in its {place}, {} × {} mm", (d.scale * 100.).round(), mm(w), mm(h));
        let state = if d.failed { terminal::red("not drawn") } else { drawn() };
        let mut problems = vec![];
        told.iter().filter_map(|w| w["data"]["problem"].as_str()).for_each(|name| problems.push(name));
        let problems = match problems.as_slice() {
            [] => String::new(),
            list => terminal::yellow(&format!(" — {}", list.join(", "))),
        };
        let file = path.as_deref().map(|path| terminal::dim(&format!(" → {}", path.display())));
        report.info(&format!("{}: {state}{problems}{}", d.id, file.unwrap_or_default()));
        entries.push(entry(target, &d, &told, path.as_deref().and_then(Path::to_str)));
        told.into_iter().for_each(|w| report.warn(w));
    }
    report.data["timings"]["draw"] = draw.into();
    report.data["timings"]["write"] = write.into();
    report.data["diagrams"] = entries.into();
    Ok(())
}

pub fn run(args: &Args, report: &mut Report) -> Result<()> {
    build::watch(args, report, "diagram", |args, report, _| once(args, report))
}
