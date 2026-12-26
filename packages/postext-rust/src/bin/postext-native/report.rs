//! The --json envelope is shared by Rust and Python command clients.
//! Preserve the first field and the indentation of the trailer after -o -.
mod findings;
mod fonts;
mod info;
mod quality;
mod weight;
use crate::{Args, Result, input::Book, selection, terminal};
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
    /// The chapters laid out again, when the others stand as they were.
    pub laid_out: Option<usize>,
    level: Level,
    /// The warnings told already, and how many of each kind.
    seen: BTreeSet<String>,
    kinds: BTreeMap<String, usize>,
}
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Level {
    /// Collects, for another report to tell.
    Silent,
    Quiet,
    Normal,
    Verbose,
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
            laid_out: None,
            level: Level::Silent,
            seen: BTreeSet::new(),
            kinds: BTreeMap::new(),
            data: json!({"ok":true,"command":command,"version":env!("CARGO_PKG_VERSION"),"engine":"native","outputs":[],"warnings":[],"timings":{}}),
        }
    }
    /// Tells what happens on standard error as it happens.
    pub fn aloud(mut self, args: &Args) -> Self {
        self.level = match () {
            () if args.flag("quiet") => Level::Quiet,
            () if args.flag("verbose") => Level::Verbose,
            () => Level::Normal,
        };
        self
    }
    /// A line for a reader.
    pub fn info(&self, line: &str) {
        if self.level >= Level::Normal {
            eprintln!("{line}");
        }
    }
    pub fn detail(&self, line: &str) {
        if self.level == Level::Verbose {
            eprintln!("{}", terminal::dim(line));
        }
    }
    pub fn time(&mut self, stage: &str, start: Instant) {
        self.data["timings"][stage] = (start.elapsed().as_secs_f64() * 1000.).into();
    }
    /// Adds a warning, once, and tells it. A long run of one kind is cut
    /// short.
    pub fn warn(&mut self, record: Value) {
        let text = |key: &str| record[key].as_str().unwrap_or_default();
        let (kind, at, page) = (text("kind"), text("at"), text("page"));
        if !self.seen.insert(format!("{kind}|{}|{at}|{page}", text("message"))) {
            return;
        }
        let same = self.kinds.entry(kind.to_owned()).or_default();
        *same += 1;
        let loud = self.level >= Level::Normal || (self.level == Level::Quiet && text("severity") == "error");
        if loud && self.level != Level::Verbose && *same > 5 {
            if *same == 6 {
                let line = format!("  … more \"{kind}\" warnings (--verbose shows them all)");
                eprintln!("{}", terminal::dim(&line));
            }
        } else if loud {
            let tag = match text("severity") {
                "error" => terminal::red("error"),
                "info" => terminal::cyan("note"),
                _ => terminal::yellow("warning"),
            };
            let page = if page.is_empty() { String::new() } else { format!("page {page}") };
            let place = [at, &page].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
            let place = if place.is_empty() { place } else { format!(" {}", terminal::dim(&format!("({place})"))) };
            eprintln!("{tag} {}{place}: {}", terminal::dim(kind), text("message"));
        }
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
            // The report of the fonts has each family once.
            if fonts::is_absence(d.code) {
                continue;
            }
            let code = match d.code {
                "font-resource" => "missingFont",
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
                record["page"] = (page + 1).to_string().into();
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
        if let Some(path) = record["path"].as_str().filter(|path| *path != "-") {
            let pages = record["pages"].as_u64().map(|n| format!(" {}", terminal::dim(&format!("{n} pages"))));
            let size = record["bytes"].as_u64().map(|n| format!(" {}", terminal::dim(&terminal::size(n))));
            let more = pages.unwrap_or_default() + &size.unwrap_or_default();
            self.info(&format!("{} {path}{more}", terminal::green("wrote")));
        }
        self.record(record);
    }
    /// Adds an output that is told with others.
    pub fn record(&mut self, record: Value) {
        self.data["outputs"].as_array_mut().unwrap().push(record);
    }
    pub fn describe(&mut self, book: &Book, args: &Args, session: &Session) -> Result<()> {
        let doc = &book.doc;
        let preset = doc.manifest();
        // The settings of this run, with its design.
        let config = session.document().config();
        let (chapters, resources) = (doc.chapter_count(), doc.resources().len());
        self.detail(&format!("{} ({}): {chapters} chapters, {resources} resources", doc.name(), doc.locale()));
        let mut info =
            json!({"name":doc.name(),"id":preset["id"],"locale":doc.locale(),"chapters":doc.chapter_count()});
        if args.command == "info" {
            info.as_object_mut().unwrap().shift_remove("chapters");
            info["kind"] = book.kind.into();
            if let Some(v) = doc.metadata().get("description") {
                info["description"] = v.clone();
            }
            if let Some(start) = doc.start() {
                info["start"] = start.to_value();
            }
            if let Some(locales) = preset.get("locales") {
                info["locales"] = locales.clone();
            }
            if let Some(size) = config["page"].get("sizePreset") {
                info["pageSize"] = size.clone();
            }
            if let Some(list) = config["production"]["versions"].as_array() {
                info["versions"] = Value::Array(list.iter().filter_map(|v| v.get("id").cloned()).collect());
            }
            if let Some(map) = config["conditions"]["variants"].as_object() {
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
            // A family that no font has is set in that of the text.
            let mut absent = vec![];
            for name in session.document().font_families() {
                if session.fonts().select(&name, 400, false).is_none() {
                    for (_, face) in embedded.iter().filter(|(_, f)| f.descriptor().family.as_ref() == "EB Garamond") {
                        add(&name, "fallback", face.descriptor().weight, face.descriptor().italic);
                    }
                    // The pages tell it with the place that asks for it.
                    if !args.flag("pages") {
                        absent.push(name);
                    }
                }
            }
            for name in absent {
                self.missing(args, &name, "EB Garamond", &Value::Null);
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
        self.composed(view);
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
            self.faces(view, book, args, false)?;
        } else {
            self.data["fonts"] = json!({"fallbacks":[],"unexpected":0});
            self.faces(view, book, args, true)?;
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
        let log = view.reflow();
        let log = log.iter().map(|page| {
            let (label, lines) = (&page.label, page.lines.join("; "));
            self.info(&format!("{} p. {label} ({}): {lines}", terminal::dim("reflow"), page.template));
            let mut record = page.exchange();
            let chapter = view.document().chapters().nth(page.chapter);
            let original = book.chapters.as_ref().map_or(page.chapter, |selected| selected[page.chapter]);
            let file = book.sources.get(original).cloned();
            if let Some(name) = file.or_else(|| Some(chapter?.file.to_string())) {
                record["chapter"] = name.into();
            }
            record
        });
        self.data["reflow"] = log.collect::<Vec<_>>().into();
        self.contrast(&review.contrast, &mut places)?;
        self.reading(review, &mut places)?;
        // A selection may leave out the page that sets the attribute.
        if book.chapters.is_none() {
            for unmet in view.unmet_conditions() {
                self.warn(json!({"kind":"conditionNeverMet","severity":"info","message":unmet.to_string(),
                    "data":unmet.exchange()}));
            }
        }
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
    /// The warnings that `--strict` and `--fail-on` do not let pass.
    fn failing(&self, args: &Args) -> Vec<String> {
        // A diagram is judged by its own problems, not by those of its faces.
        let strict = args.flag("strict") && args.command != "diagram";
        let mut out = vec![];
        for w in self.data["warnings"].as_array().unwrap() {
            let kind = w["kind"].as_str().unwrap_or("unknown");
            let problem = w["data"]["problem"].as_str().filter(|_| kind == "diagram");
            let name = problem.map_or(kind.to_owned(), |problem| format!("diagram.{problem}"));
            let named = [kind, &name].into_iter().chain(problem).any(|name| args.fail_on.contains(name));
            if w["severity"] != "info" && (strict || named) {
                out.push(name);
            }
        }
        out
    }

    /// Judges a finished run. Gives its exit code.
    pub fn finish(&mut self, args: &Args) -> u8 {
        for warning in crate::fonts::failures() {
            self.warn(warning);
        }
        let strict = args.flag("strict") && args.command != "diagram";
        let failing = self.failing(args);
        let of =
            |level: &str| self.data["warnings"].as_array().unwrap().iter().filter(|w| w["severity"] == level).count();
        let (errors, warnings) = (of("error"), of("warning"));
        let check = args.command == "check";
        let passed = failing.is_empty() && !self.changed && !self.unresolved_edits && !(check && errors > 0);
        if check {
            self.data["check"] = json!({"errors":errors,"warnings":warnings,"passed":passed});
            let (errors, count) = (terminal::count(errors, "error"), terminal::count(warnings, "warning"));
            self.info(&if !passed {
                terminal::red(&format!("check failed: {errors}, {count}"))
            } else if warnings > 0 {
                terminal::green(&format!("check passed with {count}"))
            } else {
                terminal::green("check passed")
            });
        } else if matches!(args.command.as_str(), "html" | "epub" | "scorm" | "pdf" | "build")
            || strict
            || !args.fail_on.is_empty()
        {
            self.data["failPolicy"] = json!({"strict":strict,"failing":failing.len(),"passed":failing.is_empty()});
            if !args.fail_on.is_empty() {
                self.data["failPolicy"]["failOn"] = json!(args.fail_on);
            }
            if !failing.is_empty() {
                let count = terminal::count(failing.len(), "problem");
                let cause = if strict { "under --strict" } else { "named by --fail-on" };
                let mut kinds: Vec<&str> = vec![];
                for kind in &failing {
                    if !kinds.contains(&kind.as_str()) {
                        kinds.push(kind);
                    }
                }
                self.info(&terminal::red(&format!("failed: {count} {cause} ({})", kinds.join(", "))));
            }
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
