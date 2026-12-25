//! The --json envelope is shared by Rust and Python command clients.
//! Preserve the first field and the indentation of the trailer after -o -.
mod findings;
mod fonts;
mod quality;
mod weight;
use crate::{Args, Result, input::Book, selection};
use postext::engine::{
    CancellationToken, Chapter, Diagnostic, Session, Severity, Snapshot,
    quality::{ConditionProblem, ReviewOptions},
};
use quality::Sources;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

pub struct Report {
    pub data: Value,
    pub unresolved_edits: bool,
    /// Two books differ and the run has to say so.
    pub changed: bool,
    /// Lines for a reader, after the names of the files.
    pub notes: Vec<String>,
}
/// Whether a face is a file of the font cache.
fn cached(cache: &Option<postext::FontCache>, face: &postext::engine::FontFace) -> bool {
    let d = face.descriptor();
    let family = cache.as_ref().and_then(|cache| cache.family(&d.family));
    family.is_some_and(|f| std::fs::read(f.file((d.weight, d.italic))).is_ok_and(|b| b[..] == face.bytes()[..]))
}

impl Report {
    pub fn new(command: &str) -> Self {
        Self {
            unresolved_edits: false,
            changed: false,
            notes: vec![],
            data: json!({"ok":true,"command":command,"version":env!("CARGO_PKG_VERSION"),"engine":"native","outputs":[],"warnings":[],"timings":{}}),
        }
    }
    pub fn time(&mut self, stage: &str, start: Instant) {
        self.data["timings"][stage] = (start.elapsed().as_secs_f64() * 1000.).into();
    }
    pub fn warn(&mut self, record: Value) {
        self.data["warnings"].as_array_mut().unwrap().push(record);
    }
    pub fn diagnostics(&mut self, list: &[Diagnostic]) {
        self.add_diagnostics(list.iter(), None);
    }
    fn add_diagnostics<'a>(
        &mut self,
        list: impl Iterator<Item = &'a Diagnostic>,
        mut places: Option<&mut Sources<'_>>,
    ) {
        for d in list {
            if matches!(d.code, "bundle-video" | "bundle-poster") {
                self.warn(json!({"kind":"bundle","severity":"warning","message":d.message}));
                continue;
            }
            let code = match d.code {
                "font-resource" | "font-substitution" | "running-font" => "missingFont",
                "missing-resource" => "unknownResourceId",
                "missing-glyphs" => "missingGlyph",
                other => other,
            };
            let severity = match d.severity {
                Severity::Warning => "warning",
                Severity::Error => "error",
                Severity::Info => "info",
            };
            let mut record = json!({"kind":code,"severity":severity,"message":d.message,"code":d.code});
            if let Some(page) = d.page {
                record["page"] = (page + 1).into();
            }
            if let Some(source) = &d.source {
                record["chapter"] = (source.chapter + 1).into();
                record["sourceStart"] = source.start.utf16.into();
                record["sourceEnd"] = source.end.utf16.into();
                if let Some(at) = places.as_mut().and_then(|places| places.at(*source).ok()) {
                    record["at"] = at.into();
                }
            }
            self.warn(record);
        }
    }
    pub fn output(&mut self, record: Value) {
        self.data["outputs"].as_array_mut().unwrap().push(record);
    }
    pub fn describe(&mut self, book: &Book, args: &Args, session: &Session) -> Result<()> {
        let doc = &book.doc;
        let preset = doc.manifest();
        let mut info =
            json!({"name":doc.name(),"id":preset["id"],"locale":doc.locale(),"chapters":doc.chapter_count()});
        if args.command == "info" {
            info.as_object_mut().unwrap().shift_remove("chapters");
            info["kind"] = book.kind.into();
            for key in ["description", "start"] {
                if let Some(v) = doc.metadata().get(key) {
                    info[key] = v.clone();
                }
            }
            if let Some(locales) = preset.get("locales") {
                info["locales"] = locales.clone();
            }
            if let Some(size) = doc.config()["page"].get("sizePreset") {
                info["pageSize"] = size.clone();
            }
            if let Some(list) = doc.config()["production"]["versions"].as_array() {
                info["versions"] = Value::Array(list.iter().filter_map(|v| v.get("id").cloned()).collect());
            }
            if let Some(map) = doc.config()["conditions"]["variants"].as_object() {
                info["variants"] = json!(map.keys().collect::<Vec<_>>());
            }
            let mut kinds = BTreeMap::<&str, usize>::new();
            for resource in doc.resources() {
                *kinds.entry(resource.metadata()["kind"].as_str().unwrap_or(resource.type_id())).or_default() += 1;
            }
            kinds.insert("total", doc.resources().len());
            self.data["resources"] = json!(kinds);
            let mut fonts = BTreeMap::<String, (BTreeSet<&str>, BTreeSet<String>)>::new();
            let embedded = postext::engine::FontLibrary::bundled()?;
            let cache = crate::fonts::cache(args);
            let mut add = |family: &str, source: &'static str, weight: u16, italic: bool| {
                let (origins, weights) = fonts.entry(family.into()).or_default();
                origins.insert(source);
                weights.insert(format!("{weight}{}", if italic { "i" } else { "" }));
            };
            for (_, face) in session.fonts().iter() {
                let d = face.descriptor();
                let source = if embedded.iter().any(|(_, f)| std::sync::Arc::ptr_eq(f.bytes(), face.bytes())) {
                    "embedded"
                } else if doc.fonts().iter().any(|f| f.family == d.family.as_ref()) {
                    "book"
                } else if cached(&cache, face) {
                    "cache"
                } else {
                    "font-dir"
                };
                add(&d.family, source, d.weight, d.italic);
            }
            self.data["fonts"]=Value::Array(fonts.into_iter().map(|(family,(sources,variants))|
                json!({"family":family,"source":sources.into_iter().collect::<Vec<_>>().join("+"),"variants":variants})).collect());
            self.data["chapters"] = Value::Array(
                doc.chapters()
                    .enumerate()
                    .map(|(i, c)| {
                        let text = c.source.text();
                        let title =
                            if c.title.is_empty() { Chapter::title_from(&text, i + 1) } else { c.title.to_string() };
                        let file = book.sources.get(i).map_or(c.file.as_ref(), String::as_str);
                        json!({"index":i+1,"title":title,"file":file,"words":text.split_whitespace().count()})
                    })
                    .collect(),
            );
            self.data["files"] = doc.file_names()?.len().into();
        }
        self.data["book"] = info;
        Ok(())
    }
    pub fn layout(&mut self, view: &Snapshot, book: &Book, args: &Args) -> Result<()> {
        self.data["pages"] = view.page_count().into();
        self.findings(view, book);
        self.add_diagnostics(view.other_diagnostics(), Some(&mut Sources::new(view, book)));
        if args.command == "info" {
            let mut counts = vec![0usize; view.document().chapter_count()];
            for page in selection::pages(view) {
                counts[page.chapter - 1] += 1;
            }
            for (i, pages) in counts.into_iter().enumerate() {
                let chapter = book.chapters.as_ref().map_or(i, |selected| selected[i]);
                self.data["chapters"][chapter]["pages"] = pages.into();
            }
        } else {
            let fallbacks: BTreeSet<_> = view
                .diagnostics()
                .iter()
                .filter(|d| matches!(d.code, "font-resource" | "font-substitution"))
                .map(|d| d.message.as_str())
                .collect();
            self.data["fonts"] = json!({"fallbacks":fallbacks,"unexpected":fallbacks.len()});
            self.faces(view, book, args)?;
        }
        Ok(())
    }
    pub fn check(&mut self, view: &Snapshot, book: &Book, args: &Args) -> Result<()> {
        let mut places = Sources::new(view, book);
        let start = Instant::now();
        self.data["layout"] = crate::digest::layout(view)?;
        let print = view.styles().print();
        let review = view.review_with(
            &ReviewOptions { preflight: args.flag("preflight"), ..Default::default() },
            &CancellationToken::new(),
        )?;
        self.time("review", start);
        if let Some(report) = &review.preflight {
            self.add_diagnostics(report.diagnostics.iter(), Some(&mut places));
            for issue in &report.issues {
                let severity = match issue.severity.as_str() {
                    "critical" => "error",
                    s => s,
                };
                let mut detail = issue.to_value();
                let fields = detail.as_object_mut().unwrap();
                for field in ["kind", "severity", "pageIndex", "rect", "sourceStart", "sourceEnd"] {
                    fields.shift_remove(field);
                }
                let text =
                    fields.iter().map(|(k, v)| format!("{k} {}", display_value(v))).collect::<Vec<_>>().join(", ");
                let label = view.page(issue.page).map(|p| p.label.as_ref());
                let mut record = json!({"kind":format!("preflight.{}",issue.kind()),"severity":severity,"page":label,"message":text,"data":detail});
                if let Some(source) = issue.source {
                    record["at"] = places.at(source)?.into();
                }
                self.warn(record);
            }
            self.data["preflight"] =
                json!({"standard":print.standard,"profile":print.profile,"issues":report.issues.len()});
        }
        // Ordinary flow has no template reflow events.
        self.data["reflow"] = json!([]);
        self.contrast(&review.contrast, &mut places)?;
        self.reading(review, &mut places)?;
        if args.flag("all-variants") { self.versions(view, &mut places) } else { Ok(()) }
    }

    /// The conditions of the text in each version that the book declares.
    fn versions(&mut self, view: &Snapshot, places: &mut Sources<'_>) -> Result<()> {
        let config = view.document().config();
        let names: Vec<_> =
            config["conditions"]["variants"].as_object().into_iter().flatten().map(|(k, _)| k).collect();
        if names.is_empty() {
            let message = "--all-variants: the book declares no variants (conditions.variants)";
            self.warn(json!({"kind":"condition","severity":"info","message":message}));
            return Ok(());
        }
        let mut counts = json!({});
        for name in names {
            let found = view.document().with_variant(name)?.condition_notices()?;
            // What no version shows is told once, with the version checked.
            let own = found.into_iter().filter(|n| n.problem != ConditionProblem::NeverShown);
            let mut count = 0;
            for notice in own {
                count += 1;
                self.warn(json!({"kind":format!("condition.{}", notice.problem.code()),"severity":"warning",
                    "message":format!("[{name}] {notice}"),"at":places.at(notice.source)?,"data":{"variant":name}}));
            }
            counts[name] = count.into();
        }
        self.data["variants"] = counts;
        Ok(())
    }
    pub fn finish(&mut self, args: &Args) -> u8 {
        // A diagram is judged by its own problems, not by those of its faces.
        let strict = args.flag("strict") && args.command != "diagram";
        let (mut warnings, mut errors, mut failed) = (0, 0, 0);
        let quiet = args.flag("json") || args.flag("quiet");
        for w in self.data["warnings"].as_array().unwrap() {
            let kind = w["kind"].as_str().unwrap_or("unknown");
            let level = w["severity"].as_str().unwrap_or("warning");
            if level == "warning" {
                warnings += 1;
            }
            if level == "error" {
                errors += 1;
            }
            if level != "info" && (strict || args.fail_on.contains(kind)) {
                failed += 1;
            }
            if !quiet && (level != "info" || args.flag("verbose")) {
                eprintln!("{level} {kind}  {}", w["message"].as_str().unwrap_or(""));
            }
        }
        let passed = failed == 0 && !self.changed && !self.unresolved_edits && (args.command != "check" || errors == 0);
        if args.command == "check" {
            self.data["check"] = json!({"errors":errors,"warnings":warnings,"passed":passed});
            if !quiet {
                eprintln!("{}  {errors} errors, {warnings} warnings", if passed { "Passed" } else { "Failed" });
            }
        } else if matches!(args.command.as_str(), "html" | "epub" | "scorm" | "pdf")
            || strict
            || !args.fail_on.is_empty()
        {
            self.data["failPolicy"] = json!({"strict":strict,"failing":failed,"passed":passed});
            if !args.fail_on.is_empty() {
                self.data["failPolicy"]["failOn"] = json!(args.fail_on);
            }
        }
        if !quiet {
            if args.command == "info" {
                println!(
                    "{}  ({})",
                    self.data["book"]["name"].as_str().unwrap_or(""),
                    self.data["book"]["locale"].as_str().unwrap_or("")
                );
                for c in self.data["chapters"].as_array().unwrap() {
                    let pages = c["pages"].as_u64().map(|n| format!("  {n} pages")).unwrap_or_default();
                    println!("  {}  {}  {} words{pages}", c["index"], c["title"].as_str().unwrap_or(""), c["words"]);
                }
            }
            for file in self.data["outputs"].as_array().unwrap() {
                if file["path"] != "-" {
                    eprintln!("Wrote {}", file["path"].as_str().unwrap_or("output"));
                }
            }
            self.notes.iter().for_each(|line| eprintln!("{line}"));
        }
        if passed { 0 } else { 3 }
    }
}

fn display_value(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => {
            n.as_f64().map_or_else(|| n.to_string(), |v| (((v * 100. + 0.5).floor()) / 100.).to_string())
        }
        Value::Object(m) if m.contains_key("width") && m.contains_key("height") => {
            format!("{}×{}", display_value(&m["width"]), display_value(&m["height"]))
        }
        Value::Array(values) => values.iter().map(display_value).collect::<Vec<_>>().join(","),
        _ => value.to_string(),
    }
}
