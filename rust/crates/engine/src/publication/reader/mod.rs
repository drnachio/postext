//! Fixed and reflowable reading formats share destinations, text marks,
//! publication metadata, assets and navigation.
mod apparatus;
mod assets;
mod boxes;
mod comic;
mod controls;
#[cfg(feature = "course")]
pub(super) mod course;
mod css;
mod date;
mod diagrams;
mod directives;
mod epub;
mod fields;
mod figures;
mod fixed;
mod flow;
mod formulas;
mod frames;
mod heading;
mod inline;
mod kindle;
mod labels;
pub(super) mod lighten;
mod lists;
#[cfg(feature = "pdf")]
pub(super) mod live;
mod marks;
mod nav;
mod nest;
mod numbered;
mod objects;
mod opening;
mod opf;
mod outline;
mod parted;
mod pull;
mod running;
mod section;
mod symbols;
mod text;
mod verse;
pub(super) mod versions;
mod video;
mod web;
pub(super) mod weight;

use super::{
    ExportOptions, Format, Publication,
    book::Book,
    files::FileNames,
    svg,
    xml::{Number as N, Xml},
};
use crate::{Diagnostic, Medium, Result, Snapshot, Stage, runtime::Job, style::rtl};
use assets::Assets;
pub(super) use assets::suffix;
pub(super) use diagrams::stepped;
use lighten::Lighter;
use std::fmt::Write;
use std::sync::Arc;

pub(super) struct Reader<'a> {
    book: Book<'a>,
    options: &'a ExportOptions,
    assets: Assets,
    formulas: formulas::Formulas<'a>,
    fixed: bool,
    epub: bool,
    medium: Medium,
    /// The exercises are answered in the publication.
    practice: bool,
    /// The structure of the pages in HTML.
    web: Option<web::Web>,
    /// Writes the pictures of an EPUB again.
    lighter: Option<Arc<Lighter>>,
    /// The faces that set the pages.
    #[cfg(feature = "pdf")]
    live: Option<Arc<live::Live>>,
    #[cfg(feature = "course")]
    unit: Option<course::Unit>,
}
impl Reader<'_> {
    fn count(&self) -> usize {
        if self.fixed { self.book.view.page_count() } else { self.book.chapters.len() }
    }
    fn included(&self, _item: usize) -> bool {
        #[cfg(feature = "course")]
        if let Some(unit) = &self.unit {
            if self.fixed {
                return unit.pages.contains(&self.book.first_page(_item));
            }
            return unit.included.contains(&_item);
        }
        true
    }
    fn path(&self, n: usize) -> String {
        #[cfg(feature = "course")]
        if let Some(unit) = &self.unit {
            return unit.path(n, self.fixed);
        }
        if self.fixed { format!("pages/page-{:04}.xhtml", n + 1) } else { format!("text/chapter-{:03}.xhtml", n + 1) }
    }
    fn href(&self, to: usize, id: &str) -> String {
        if self.epub {
            let path = self.path(to);
            format!("{}#{id}", path.rsplit('/').next().unwrap())
        } else {
            format!("#{}", web::encoded(id))
        }
    }
    fn part(&self, item: usize) -> usize {
        if self.fixed { self.book.first_page(item) } else { self.book.items[item].read.id.chapter }
    }
    // Generated titles retain emphasis but cannot contain authored
    // anchors. Keep one link around all the fragments on this page.
    fn contents_link(&self, out: &mut String, i: usize) -> Result<bool> {
        if let Some(part) = self.part_link(i) {
            write!(out, r#"<a class="pt-toc-link" href="{}">"#, Xml(&part))?;
            return Ok(true);
        }
        let Some(target) = self.book.contents_target(i).filter(|&t| self.included(t)) else {
            return Ok(false);
        };
        write!(out, r#"<a class="pt-toc-link" href="{}">"#, Xml(&self.link(target)))?;
        Ok(true)
    }
    fn link(&self, item: usize) -> String {
        self.href(self.part(item), &self.book.items[item].key)
    }
    fn nav_link(&self, part: usize, id: &str) -> String {
        if self.epub { format!("{}#{id}", self.path(part)) } else { self.href(part, id) }
    }
    fn direction(&self) -> &'static str {
        if rtl(&self.book.meta.language) { "rtl" } else { "ltr" }
    }
    fn kind(&self, name: &str) -> String {
        if self.epub { format!(" epub:type=\"{name}\"") } else { String::new() }
    }
    fn root(&self, title: &str) -> String {
        let lang = Xml(&self.book.meta.language);
        let direction = self.direction();
        let start = if self.epub {
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\""
        } else {
            "<!doctype html>\n<html"
        };
        format!(
            r#"{start} lang="{lang}" xml:lang="{lang}" dir="{direction}"><head><meta charset="utf-8"/><title>{}</title>"#,
            Xml(title)
        )
    }
    fn body(&self, n: usize, out: &mut String, job: &mut Job<'_>, paths: &mut svg::Definitions) -> Result<()> {
        if self.fixed {
            self.sheet(n, out, job, paths)?
        } else {
            self.chapter(n, out, job)?
        }
        self.book.validate_size(out.len(), self.options)
    }
    fn html(&self, job: &mut Job<'_>, files: &mut FileNames) -> Result<Vec<u8>> {
        let mut s = String::new();
        self.open(&mut s, &self.assets.css, self.practice)?;
        s.push_str(self.around().0);
        self.inside(&mut s, job, files)?;
        s.push_str(self.around().1);
        if self.practice {
            s.push_str(&controls::element(&controls::script(false), self.fixed));
        }
        s.push_str("</body></html>\n");
        Ok(s.into_bytes())
    }
    /// The element that has all of a version of the book.
    fn around(&self) -> (&'static str, &'static str) {
        if self.fixed { ("<main class=\"postext-book\">", "</main>") } else { ("", "") }
    }
    /// The start of an HTML page, up to what a version of the book has.
    fn open(&self, s: &mut String, css: &str, practice: bool) -> Result<()> {
        let m = &self.book.meta;
        // The pages have the name of the project, as in 1.x.
        let own = self.fixed && self.options.metadata.title.trim().is_empty();
        s.push_str(&self.root(if own { self.book.view.document().name() } else { &m.title }));
        s.push_str(r#"<meta name="viewport" content="width=device-width, initial-scale=1"/><meta name="generator" content="Postext"/>"#);
        for creator in &m.creators {
            write!(s, "<meta name=\"author\" content=\"{}\"/>", Xml(creator))?
        }
        if !m.description.is_empty() {
            write!(s, "<meta name=\"description\" content=\"{}\"/>", Xml(&m.description))?
        }
        write!(s, "<style>{css}")?;
        if self.fixed {
            s.push_str("body{background:#e8e8e8}main{display:grid;justify-items:center;row-gap:1.2em;margin:1.2em auto}.pt-doc{display:contents}.sheet{width:min(100%,var(--width));background:white;box-shadow:0 2px 6px #0002}main>details{box-sizing:border-box;width:100%;padding:1em max(1em,50% - 22em);font:1rem/1.5 system-ui,sans-serif}@media print{body{background:white}details{display:none}main,.pt-doc{display:block;margin:0}.sheet{width:100%;box-shadow:none}}");
            if self.options.side_by_side {
                // A book bound on the right runs to the left.
                let turned = self.book.view.styles().page.right_binding != (self.direction() == "rtl");
                let run = if turned { "row-reverse" } else { "row" };
                write!(
                    s,
                    "@media screen{{main{{display:flex;flex-flow:{run} wrap;justify-content:center;align-items:flex-start;column-gap:1.5rem}}}}"
                )?;
            }
        }
        if practice {
            s.push_str(controls::CSS);
        }
        if practice && !self.fixed {
            s.push_str(".pt-doc{display:contents}@media print{.pt-doc{display:block}}");
        }
        s.push_str("</style></head><body>");
        if !self.fixed {
            write!(s, "<header><h1>{}</h1>", Xml(&m.title))?;
            if !m.subtitle.is_empty() {
                write!(s, "<p>{}</p>", Xml(&m.subtitle))?
            }
            for c in &m.creators {
                write!(s, "<p>{}</p>", Xml(c))?
            }
            s.push_str("</header>")
        }
        Ok(())
    }
    /// The navigation and the pages of the book.
    fn inside(&self, s: &mut String, job: &mut Job<'_>, files: &mut FileNames) -> Result<()> {
        if self.fixed {
            write!(s, "<details><summary>{}</summary>", Xml(&self.book.meta.title))?
        }
        self.navigation(s, false)?;
        if self.fixed {
            s.push_str("</details>")
        } else {
            s.push_str("<main>");
        }
        let mut paths = svg::Definitions::default();
        // The exercises of a chapter answer to the records beside them.
        let divided = self.practice || self.fixed;
        let mut open = None;
        for n in 0..self.count() {
            let chapter = if self.fixed { self.page_chapter(n) } else { n };
            if divided && open.is_none_or(|(c, _)| c != chapter) {
                if let Some((_, from)) = open.replace((chapter, n)) {
                    self.records(s, from, n)?;
                    s.push_str("</div>");
                }
                if self.fixed {
                    self.web_chapter(s)?;
                } else {
                    s.push_str("<div class=\"pt-doc\">");
                }
            }
            self.body(n, s, job, &mut paths)?;
            job.send(Stage::Export, n + 1, Some(self.count()))?
        }
        if let Some((_, from)) = open {
            self.records(s, from, self.count())?;
            s.push_str("</div>");
        }
        if !self.fixed {
            s.push_str("</main>");
            for file in &self.assets.files {
                files.add(&file.asset, file.asset.file.as_deref());
            }
        }
        files.merge(paths.files);
        Ok(())
    }
    fn records(&self, s: &mut String, from: usize, to: usize) -> Result<()> {
        if self.practice {
            self.exercise_records(s, from, from..to)?;
        }
        Ok(())
    }
}
pub(super) fn export(view: &Snapshot, options: &ExportOptions, job: &mut Job<'_>, out: &mut Publication) -> Result<()> {
    let writer = reader(view, out.format, options, job, &mut out.diagnostics)?;
    if !writer.epub {
        let mut writers = [writer];
        web::dress(&mut writers, options, &mut out.names);
        out.bytes = writers[0].html(job, &mut out.names)?;
        return Ok(());
    }
    let (bytes, pictures) = writer.package(job)?;
    let settings = &view.document().config()["epubGeneration"]["delivery"];
    out.weight = Some(Box::new(weight::EpubWeight::new(&bytes, settings, pictures, &mut out.diagnostics)?));
    out.bytes = bytes;
    Ok(())
}
fn reader<'a>(
    view: &'a Snapshot,
    format: Format,
    options: &'a ExportOptions,
    job: &Job<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<Reader<'a>> {
    let fixed = matches!(format, Format::EpubFixed | Format::Html);
    let epub = matches!(format, Format::Epub | Format::EpubFixed);
    let mut book = Book::new(view, options, job.cancel)?;
    let web = (fixed && !epub).then(|| web::Web::new(&mut book));
    if epub && book.chapters.is_empty() {
        return Err(crate::Error::Export("an EPUB needs a chapter".into()));
    }
    let medium = if epub { Medium::Epub } else { Medium::Html };
    let mut assets = Assets::new(&book, medium, fixed, options, diagnostics, job.cancel)?;
    let formulas = formulas::Formulas::new(view, medium);
    formulas.css(&mut assets.css, fixed);
    let lighter = if epub { Lighter::new(view.document().config(), options, diagnostics) } else { None };
    if let Some(lighter) = &lighter {
        assets.lighten(lighter)?;
    }
    #[cfg(feature = "pdf")]
    let live = if fixed && epub { live::Live::new(view, options, job.cancel)?.map(Arc::new) } else { None };
    #[cfg(feature = "pdf")]
    if let Some(live) = &live {
        assets.css.push_str(&live.css());
        if live.needs_styles() {
            let text = "the letters of the lines from right to left are shown by styles, which Kindle and readers \
                        based on old Adobe software do not have. A setting for Kindle, such as \
                        epubGeneration.delivery.marketplace, writes them as outlines";
            let severity = crate::Severity::Info;
            diagnostics.push(Diagnostic { severity, ..Diagnostic::warning("epub.lettersInStyles", text) });
        }
    }
    Ok(Reader {
        book,
        options,
        assets,
        formulas,
        fixed,
        epub,
        medium,
        practice: Reader::practice(view),
        web,
        lighter,
        #[cfg(feature = "pdf")]
        live,
        #[cfg(feature = "course")]
        unit: None,
    })
}
