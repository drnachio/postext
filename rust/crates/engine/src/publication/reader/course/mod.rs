//! SCORM is assembled from native reading-order and page projections.
//! The included scripts are output resources and never run in the engine.
mod manifest;
mod player;
mod selection;
use super::super::{
    book::words as words_of,
    container::Container,
    course::{CourseItem, CourseLayout, ScormVersion},
    svg,
};
use super::{
    Assets, Book, ExportOptions, N, Reader, Xml,
    controls::{self, data},
};
use crate::{
    Diagnostic, Error, Medium, Result, Snapshot, Stage,
    exercises::{AnswerPolicy, words},
    runtime::Job,
};
use manifest::{Manifest, Sco};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::ops::Range;
use std::sync::OnceLock;

const SCRIPT: &[u8] = include_bytes!("../../../../data/course/player.js");
const CSS: &[u8] = include_bytes!("../../../../data/course/player.css");
const SCHEMAS: &[u8] = include_bytes!("../../../../data/course/schemas.deflate");
pub(super) struct Unit {
    pub number: usize,
    title: String,
    pub chapter: usize,
    pub included: BTreeSet<usize>,
    pub owned: BTreeSet<usize>,
    pub pages: Range<usize>,
    offset: usize,
}
impl Unit {
    pub(super) fn path(&self, part: usize, fixed: bool) -> String {
        if fixed {
            format!("pages/page-{:04}.xhtml", 1 + self.offset + part.saturating_sub(self.pages.start))
        } else {
            format!("text/chapter-{:03}.xhtml", self.number + 1)
        }
    }
    pub(super) fn scope(&self, fixed: bool) -> String {
        if fixed { self.number.to_string() } else { self.path(self.chapter, false) }
    }
}
fn schemas() -> Result<&'static BTreeMap<String, BTreeMap<String, String>>> {
    static DATA: OnceLock<BTreeMap<String, BTreeMap<String, String>>> = OnceLock::new();
    if let Some(data) = DATA.get() {
        return Ok(data);
    }
    let bytes = postext_compress::inflate_raw(SCHEMAS, 4_000_000).map_err(|_| Error::Export("SCORM schemas".into()))?;
    let parsed =
        serde_json::from_slice(&bytes).map_err(|_| Error::Export("invalid embedded SCORM schema set".into()))?;
    Ok(DATA.get_or_init(|| parsed))
}
// Each immutable prefix holds only player assets and one schema set. No
// document bytes, user fonts, metadata, or responses enter a process cache.
struct Prefix {
    zip: Container,
    shared: Vec<String>,
}
fn prefix(version: ScormVersion, interactive: bool) -> Result<&'static Prefix> {
    static PREFIXES: [OnceLock<Prefix>; 4] = [const { OnceLock::new() }; 4];
    let slot = &PREFIXES[2 * usize::from(version == ScormVersion::V2004) + usize::from(interactive)];
    if let Some(prefix) = slot.get() {
        return Ok(prefix);
    }
    let mut zip = Container::new(4_000_000)?;
    let mut shared = vec![];
    for (name, data) in [
        ("player/player.js", SCRIPT),
        ("player/player.css", CSS),
        ("content/scripts/exercises.js", controls::COURSE.as_bytes()),
    ] {
        if !interactive && name.ends_with("exercises.js") {
            continue;
        }
        zip.add(name, data, 9)?;
        shared.push(name.to_string())
    }
    for (name, body) in
        schemas()?.get(version.name()).ok_or_else(|| Error::Export("missing SCORM schema version".into()))?
    {
        zip.add(name, body, 9)?;
    }
    Ok(slot.get_or_init(|| Prefix { zip, shared }))
}
pub(in crate::publication) fn publish(
    view: &Snapshot,
    options: &ExportOptions,
    job: &mut Job<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<Vec<u8>> {
    let cfg = &options.course;
    let fixed = cfg.layout == CourseLayout::Fixed;
    let book = Book::new(view, options, job.cancel)?;
    let default;
    let items = if let Some(items) = &cfg.items {
        items
    } else {
        // A chapter is named by its first heading, and not by the title of
        // the part that it opens.
        let own = |items: Range<usize>| {
            let mut own = book.items[items].iter().filter(|i| i.outline_level().is_some_and(|n| n > 0));
            own.find_map(|i| i.read.text).map(|t| words_of(&t.value)).filter(|s| !s.is_empty())
        };
        let named = book.chapters.iter().cloned().zip(&book.titles).enumerate();
        default = named
            .map(|(chapter, (items, title))| {
                let title = own(items).unwrap_or_else(|| title.clone());
                CourseItem::Unit { title, chapter, range: None }
            })
            .collect::<Vec<_>>();
        &default
    };
    let mut plan = selection::Plan::default();
    let tree = plan.select(&book, items, job.cancel, diagnostics, 0)?;
    if plan.units.is_empty() {
        return Err(Error::Export("course selection contains no reading items".into()));
    }
    if fixed {
        // A selected section includes whole touched pages, even where an
        // image belongs to a different section on that same page.
        let pages = plan.units.iter().flat_map(|unit| unit.pages.clone());
        diagnostics.extend(super::super::missing::on_pages(view, Medium::Scorm, pages, job.cancel)?);
    }
    let digital = &view.exercises().digital;
    if digital.answers == AnswerPolicy::Omit {
        diagnostics.push(Diagnostic::warning(
            "course-keys-omitted",
            "Omitting answer keys disables local grading and LMS scores.",
        ))
    }
    let percent = cfg.passing_score.unwrap_or(digital.passing_score);
    if !percent.is_finite() {
        return Err(Error::Configuration("SCORM passing score must be finite".into()));
    }
    let passing = (percent > 0. && digital.answers == AnswerPolicy::Include && digital.interactive)
        .then(|| percent.min(100.) / 100.);
    let mut assets =
        Assets::selected(&book, Medium::Scorm, fixed, options, diagnostics, job.cancel, Some(&plan.included))?;
    let formulas = super::formulas::Formulas::new(view, Medium::Scorm);
    formulas.css(&mut assets.css, fixed);
    let mut reader = Reader {
        book,
        options,
        assets,
        formulas,
        fixed,
        epub: true,
        medium: Medium::Scorm,
        practice: true,
        web: None,
        lighter: None,
        #[cfg(feature = "pdf")]
        live: None,
        unit: None,
    };
    let interactive = digital.interactive && !view.exercises().all().is_empty();
    let prefix = prefix(cfg.version, interactive)?;
    let mut zip = prefix.zip.fork(options.max_bytes)?;
    let mut shared = prefix.shared.clone();
    let mut asset = |path: &str, bytes: &[u8], level: u8| -> Result<()> {
        job.cancel.check()?;
        zip.add(path, bytes, level)?;
        shared.push(path.to_owned());
        Ok(())
    };
    let css = format!("{}\n{}", reader.assets.css, controls::CSS);
    asset("content/styles/book.css", css.as_bytes(), 9)?;
    for file in &reader.assets.files {
        asset(
            &format!("content/{}", file.path),
            &file.asset.bytes,
            if file.asset.mime.starts_with("image/") && file.asset.mime != "image/svg+xml" { 0 } else { 6 },
        )?
    }
    // The picture of the project is not a page of its course.
    let cover = if !fixed && options.cover.is_some() { reader.cover()? } else { None };
    let outline = reader.toc();
    if let Some(img) = &cover {
        let path = format!("content/images/cover.{}", super::assets::suffix(img.mime)?);
        asset(&path, &img.bytes, 0)?;
    }
    let mut scos = vec![];
    let total = plan.units.len();
    let mut art = BTreeSet::new();
    let mut plates = BTreeMap::new();
    let mut shown = svg::Definitions::sharing("../images/", None);
    for unit in plan.units {
        job.cancel.check()?;
        reader.unit = Some(unit);
        let unit = reader.unit.as_ref().unwrap();
        let mut sco = Sco::new(unit);
        if unit.number == 0
            && let Some(img) = &cover
        {
            let mut s = reader.root(&reader.book.meta.title);
            write!(
                s,
                r#"</head><body><img alt="{}" style="max-width:100%" src="../images/cover.{}"/></body></html>"#,
                Xml(&reader.book.meta.title),
                super::assets::suffix(img.mime)?
            )?;
            let path = "content/text/cover.xhtml";
            zip.add(path, s, 9)?;
            sco.paths.push(path.into())
        }
        let parts = if fixed { unit.pages.clone() } else { unit.chapter..unit.chapter + 1 };
        for n in parts {
            job.cancel.check()?;
            let title = if fixed {
                format!("{} ({})", reader.book.meta.title, reader.page_label(n))
            } else {
                unit.title.clone()
            };
            let mut s = reader.root(&title);
            if fixed {
                let p = view.page(n).ok_or(Error::InvalidPosition)?;
                let (w, h) = reader.viewport(p);
                write!(s, r#"<meta name="viewport" content="width={}, height={}"/>"#, N(w), N(h))?;
                let path = format!("content/art/page-{}.svg", n + 1);
                if !art.contains(&n) {
                    let svg = reader.svg(n, job, &mut shown)?;
                    let pictures = shown.close_page();
                    if !pictures.is_empty() {
                        svg::gather(&mut plates, pictures)?;
                        shown.drawn = Some(svg);
                    } else {
                        art.insert(n);
                        zip.add(&path, svg, 6)?;
                        shared.push(path);
                    }
                }
            } else {
                s.push_str(r#"<meta name="viewport" content="width=device-width, initial-scale=1"/>"#)
            }
            s.push_str(r#"<link rel="stylesheet" type="text/css" href="../styles/book.css"/>"#);
            if interactive {
                s.push_str(r#"<script src="../scripts/exercises.js" defer="defer"></script>"#)
            }
            s.push_str("</head><body>");
            reader.body(n, &mut s, job, &mut shown)?;
            if interactive {
                reader.exercise_payload(&mut s, n)?;
            }
            s.push_str("</body></html>\n");
            let path = format!("content/{}", unit.path(n, fixed));
            reader.book.validate_size(s.len(), options)?;
            zip.add(&path, s, 9)?;
            sco.paths.push(path);
        }
        let launch = reader.launch(unit, &mut sco, &outline, passing)?;
        zip.add(&sco.launch, launch, 9)?;
        scos.push(sco);
        job.send(Stage::Export, scos.len(), Some(total))?
    }
    for (name, asset) in &plates {
        let path = format!("content/images/{name}");
        zip.add(&path, &asset.bytes, if asset.mime == "image/svg+xml" { 6 } else { 0 })?;
        shared.push(path);
    }
    let m = &reader.book.meta;
    let manifest = Manifest {
        version: cfg.version,
        title: &m.title,
        identifier: &m.identifier,
        units: &scos,
        shared: &shared,
        passing,
    };
    zip.add("imsmanifest.xml", manifest.write(&tree)?, 9)?;
    zip.finish(job.cancel)
}
