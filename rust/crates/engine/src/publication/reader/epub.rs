use super::super::{
    container::Container,
    media::{Asset, identify},
    svg,
};
use super::{N, Reader, assets::suffix, controls, lighten::change, opf::Files, weight::EpubPicture};
use crate::{CancellationToken, Error, Result, Stage, parallel, runtime::Job};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::sync::Mutex;

const CONTAINER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#;
impl Reader<'_> {
    pub(super) fn separate_cover_page(&self) -> bool {
        !self.fixed || !self.options.cover_shows_first_page
    }

    pub(super) fn cover(&self) -> Result<Option<Asset>> {
        let bytes = if let Some(v) = &self.options.cover {
            v.clone()
        } else if let doc = self.book.view.document()
            && let Some(path) = doc.manifest()["thumbnail"].as_str().filter(|s| !s.is_empty() && !doc.lacks(s))
        {
            doc.file(path)?
        } else {
            return Ok(None);
        };
        let mime = identify(&bytes).ok_or_else(|| Error::Unsupported("EPUB cover image".into()))?;
        let asset = Asset::new(mime, bytes);
        asset.check_standalone()?;
        Ok(Some(asset))
    }
    pub(super) fn package(&self, job: &mut Job<'_>) -> Result<(Vec<u8>, Vec<EpubPicture>)> {
        let mut zip = Container::new(self.options.max_bytes)?;
        zip.add("mimetype", &b"application/epub+zip"[..], 0)?;
        zip.add("META-INF/container.xml", CONTAINER.as_bytes(), 9)?;
        let mut cover = self.cover()?;
        let mut changes = vec![];
        if let (Some(lighter), Some(own)) = (&self.lighter, &mut cover)
            && let Some(made) = lighter.cover(own)
        {
            changes.push(change(own, &made, Some("cover")));
            *own = made;
        }
        let mut nav = self.root(&self.book.meta.title);
        nav.push_str("</head><body>");
        self.navigation(&mut nav, cover.is_some() && self.separate_cover_page())?;
        nav.push_str("</body></html>");
        zip.add("OEBPS/nav.xhtml", nav.into_bytes(), 9)?;
        zip.add("OEBPS/toc.ncx", self.ncx()?.into_bytes(), 9)?;
        let mut css = self.assets.css.clone();
        if self.practice {
            write!(css, "\n{}", controls::CSS)?;
        }
        if self.enlarges() {
            css.push_str(super::kindle::CSS);
        }
        zip.add("OEBPS/styles/book.css", css.as_bytes(), 9)?;
        if let Some(asset) = &cover {
            zip.add(
                &format!("OEBPS/images/cover.{}", suffix(asset.mime)?),
                &asset.bytes,
                if asset.mime == "image/svg+xml" { 6 } else { 0 },
            )?;
            if self.separate_cover_page() {
                zip.add(&format!("OEBPS/{}", self.cover_path()), self.cover_page(asset)?.into_bytes(), 9)?
            }
        }
        for r in &self.assets.files {
            job.cancel.check()?;
            let level = if r.asset.mime.starts_with("font/") || r.asset.mime == "image/svg+xml" { 6 } else { 0 };
            zip.add(&format!("OEBPS/{}", r.path), &r.asset.bytes, level)?
        }
        #[cfg(feature = "pdf")]
        for (path, _, bytes) in self.live.iter().flat_map(|l| l.files()) {
            zip.add(&format!("OEBPS/{path}"), bytes, 6)?
        }
        // Pages are independent of one another. A few at a time are written
        // by several workers and go into the book in their order.
        let mut plates = BTreeMap::new();
        let mut drawn = BTreeSet::new();
        let mut holds = vec![];
        let (mut scripted, mut coordinated) = (false, false);
        let pages: Vec<_> = (0..self.count()).collect();
        let workers = parallel::workers();
        let cancel = job.cancel;
        // The outlines and the names of the pictures serve every page.
        let tool = || svg::Definitions::sharing("../images/", self.lighter.clone());
        let tools: Vec<_> = (0..workers).map(|_| Mutex::new(tool())).collect();
        for some in pages.chunks(16 * workers) {
            let written = parallel::map(
                some,
                workers,
                || (),
                |(), &i| match tools.iter().find_map(|t| t.try_lock().ok()) {
                    Some(mut shared) => self.write(i, cancel, &mut shared),
                    None => self.write(i, cancel, &mut tool()),
                },
            );
            for (&i, part) in some.iter().zip(written) {
                let part = part?;
                if let Some(svg) = part.drawing {
                    zip.add(&format!("OEBPS/art/page-{}.svg", i + 1), svg, 6)?;
                } else if self.fixed {
                    drawn.insert(i);
                }
                scripted |= part.scripted;
                coordinated |= part.coordinated;
                holds.push(properties(&part.text));
                svg::gather(&mut plates, part.plates)?;
                zip.add(&format!("OEBPS/{}", self.path(i)), part.text, 9)?;
                job.send(Stage::Export, i + 1, Some(self.count()))?
            }
        }
        for (name, asset) in &plates {
            let level = if asset.mime == "image/svg+xml" { 6 } else { 0 };
            zip.add(&format!("OEBPS/images/{name}"), &asset.bytes, level)?
        }
        if scripted {
            zip.add("OEBPS/scripts/exercises.js", controls::script(false), 9)?
        }
        if coordinated {
            zip.add("OEBPS/scripts/videos.js", super::video::SCRIPT, 9)?
        }
        let films = self.films();
        for film in &films {
            if let Some(id) = &film.file {
                zip.add(&format!("OEBPS/{}", film.href), &self.book.view.document().file(id)?, 0)?
            }
        }
        let regions = if self.fixed { self.regions()? } else { None };
        if let Some(regions) = &regions {
            zip.add("OEBPS/regions.xhtml", regions.as_bytes(), 9)?
        }
        let files = Files {
            cover: cover.as_ref(),
            plates: &plates,
            drawn: &drawn,
            holds: &holds,
            regions: regions.is_some(),
            exercises: scripted,
            films: &films,
            coordinated,
        };
        zip.add("OEBPS/content.opf", self.opf(&files)?.into_bytes(), 9)?;
        changes.extend(self.lighter.iter().flat_map(|l| l.changes()));
        Ok((zip.finish(job.cancel)?, changes))
    }
    /// Writes a page or a chapter.
    fn write(&self, i: usize, cancel: &CancellationToken, shared: &mut svg::Definitions) -> Result<Part> {
        #[cfg(feature = "pdf")]
        if let Some(live) = &self.live {
            shared.left = Some((live.clone(), Default::default()));
            let part = self.write_page(i, cancel, shared)?;
            // With something over its letters, the page is drawn whole.
            if shared.left.take().is_some_and(|(_, left)| !left.spoiled()) {
                return Ok(part);
            }
        }
        self.write_page(i, cancel, shared)
    }
    fn write_page(&self, i: usize, cancel: &CancellationToken, shared: &mut svg::Definitions) -> Result<Part> {
        let job = &mut Job { cancel, report: &mut |_| {}, pass: 1 };
        cancel.check()?;
        let mut part = Part::default();
        let mut s = if self.fixed {
            let p = self.book.view.page(i).ok_or(Error::InvalidPosition)?;
            let (w, h) = self.viewport(p);
            let mut s = self.root(&format!("{} ({})", self.book.meta.title, p.label));
            write!(s, r#"<meta name="viewport" content="width={}, height={}"/>"#, N(w), N(h))?;
            let svg = self.svg(i, job, shared)?;
            part.plates = shared.close_page();
            // A drawing in a file of its own cannot show other files.
            if part.plates.is_empty() {
                part.drawing = Some(svg);
            } else {
                shared.drawn = Some(svg);
            }
            s
        } else {
            self.root(&self.book.titles[i])
        };
        s.push_str(r#"<link rel="stylesheet" type="text/css" href="../styles/book.css"/>"#);
        let mut records = String::new();
        if self.practice && self.exercise_payload(&mut records, i)? {
            s.push_str(r#"<script src="../scripts/exercises.js" defer="defer"></script>"#);
            part.scripted = true;
        }
        let head = s.len();
        s.push_str("</head><body");
        self.enlarged_body(&mut s, i)?;
        s.push('>');
        self.body(i, &mut s, job, shared)?;
        if self.fixed {
            self.enlarged_panels(&mut s, i, shared, cancel)?;
            part.plates.extend(shared.close_page());
        }
        s.push_str(&records);
        s.push_str("</body></html>\n");
        if super::video::coordinated(&s) {
            s.insert_str(head, r#"<script src="../scripts/videos.js"></script>"#);
            part.coordinated = true;
        }
        part.text = s;
        Ok(part)
    }
}

/// What the package has to declare of a document: just what its markup has,
/// whoever wrote it.
fn properties(text: &str) -> Vec<&'static str> {
    // `<` is an entity in the words. A prefix can come before the name.
    let has = |name: &str| {
        text.match_indices(name).any(|(at, _)| {
            let ends = text[at + name.len()..].starts_with([' ', '\n', '\t', '\r', '>', '/']);
            let before = text[..at].trim_end_matches(|c: char| c == ':' || c.is_ascii_alphanumeric());
            ends && before.ends_with('<') && (before.len() == at || text[..at].ends_with(':'))
        })
    };
    [("svg", "svg"), ("math", "mathml"), ("script", "scripted")]
        .into_iter()
        .filter(|(name, _)| has(name))
        .map(|(_, declared)| declared)
        .chain(text.contains("<video src=\"http").then_some("remote-resources"))
        .collect()
}

/// A page or a chapter of the book.
#[derive(Default)]
struct Part {
    text: String,
    /// The drawing of a page, when it is a file.
    drawing: Option<String>,
    plates: Vec<(String, Asset)>,
    /// It has exercises to answer.
    scripted: bool,
    /// It has films that stop the others.
    coordinated: bool,
}
