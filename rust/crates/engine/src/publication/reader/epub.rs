use super::super::{
    container::Container,
    media::{Asset, identify},
    svg,
};
use super::{N, Reader, Xml, assets::suffix, controls, lighten::change, weight::EpubPicture};
use crate::{CancellationToken, Error, Result, Stage, parallel, runtime::Job};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::sync::Mutex;

const CONTAINER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#;
impl Reader<'_> {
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
    fn opf(
        &self,
        cover: Option<&Asset>,
        plates: &BTreeMap<String, Asset>,
        drawn: &BTreeSet<usize>,
        holds: &[Vec<&str>],
        regions: bool,
    ) -> Result<String> {
        let m = &self.book.meta;
        // A comic turns its pages the way it is read, in any language.
        let comic = if self.fixed { super::comic::direction(self.book.view) } else { None };
        let right = self.book.view.styles().page.right_binding;
        let right = comic.map_or(right, |d| d == crate::comics::Direction::Rtl);
        let progression = if right { "rtl" } else { "ltr" };
        let mut opf = format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="book-id" xml:lang="{}" dir="{}">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:identifier id="book-id">{}</dc:identifier>
<dc:title id="title">{}</dc:title><meta refines="#title" property="title-type">main</meta>
<dc:language>{}</dc:language><meta property="dcterms:modified">{}</meta>
"##,
            Xml(&m.language),
            self.direction(),
            Xml(&m.identifier),
            Xml(&m.title),
            Xml(&m.language),
            m.modified
        );
        if !m.subtitle.is_empty() {
            write!(
                opf,
                r##"<dc:title id="subtitle">{}</dc:title><meta refines="#subtitle" property="title-type">subtitle</meta>"##,
                Xml(&m.subtitle)
            )?
        }
        for (k, v) in [("creator", &m.creators), ("subject", &m.subjects)] {
            for s in v {
                writeln!(opf, "<dc:{k}>{}</dc:{k}>", Xml(s))?
            }
        }
        let date = super::date::w3c(&m.date).unwrap_or_default();
        for (k, s) in
            [("description", &m.description), ("date", &date), ("publisher", &m.publisher), ("rights", &m.rights)]
        {
            if !s.is_empty() {
                writeln!(opf, "<dc:{k}>{}</dc:{k}>", Xml(s))?
            }
        }
        let mut prop = |k: &str, s: &str| writeln!(opf, "<meta property=\"{k}\">{}</meta>", Xml(s));
        prop("schema:accessMode", "textual")?;
        if self.fixed || self.assets.has_pictures {
            prop("schema:accessMode", "visual")?
        }
        if self.assets.has_alt {
            prop("schema:accessModeSufficient", "textual")?
        }
        for kind in
            ["structuralNavigation", "tableOfContents", "readingOrder", "pageNavigation", "printPageNumbers", "ARIA"]
        {
            prop("schema:accessibilityFeature", kind)?
        }
        if self.assets.has_pictures && self.assets.has_alt {
            prop("schema:accessibilityFeature", "alternativeText")?
        }
        let (mathml, described) = self.formulas.written(holds);
        for kind in [("MathML", mathml), ("latex", mathml), ("describedMath", described)] {
            if kind.1 {
                prop("schema:accessibilityFeature", kind.0)?
            }
        }
        if self.fixed {
            prop("rendition:layout", "pre-paginated")?;
            prop("rendition:orientation", "auto")?;
            prop("rendition:spread", "auto")?;
        } else {
            prop("schema:accessibilityFeature", "displayTransformability")?
        }
        prop("schema:accessibilityHazard", "unknown")?;
        prop(
            "schema:accessibilitySummary",
            if self.fixed {
                "Fixed pages with a separate text layer, logical reading order and navigation by page and heading."
            } else {
                "Reflowable chapters with navigation by heading and print page."
            },
        )?;
        if comic.is_some() && right && !self.book.view.styles().page.writing.vertical() {
            // Kindle takes the progression from this.
            opf.push_str("<meta name=\"primary-writing-mode\" content=\"horizontal-rl\"/>")
        }
        self.comic_metadata(&mut opf)?;
        if cover.is_some() {
            opf.push_str("<meta name=\"cover\" content=\"cover-image\"/>")
        }
        opf.push_str(
            r#"</metadata><manifest>
<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
<item id="style" href="styles/book.css" media-type="text/css"/>
"#,
        );
        if regions {
            opf.push_str(
                "<item id=\"regions\" href=\"regions.xhtml\" media-type=\"application/xhtml+xml\" properties=\"data-nav\"/>\n",
            )
        }
        if let Some(img) = cover {
            writeln!(
                opf,
                r#"<item id="cover-image" href="images/cover.{}" media-type="{}" properties="cover-image"/>"#,
                suffix(img.mime)?,
                img.mime
            )?
        }
        for (i, r) in self.assets.files.iter().enumerate() {
            writeln!(opf, r#"<item id="a{i}" href="{}" media-type="{}"/>"#, r.path, r.asset.mime)?
        }
        #[cfg(feature = "pdf")]
        for (i, (path, mime, _)) in self.live.iter().flat_map(|l| l.files()).enumerate() {
            writeln!(opf, r#"<item id="f{i}" href="{path}" media-type="{mime}"/>"#)?
        }
        for (i, (name, asset)) in plates.iter().enumerate() {
            writeln!(opf, r#"<item id="p{i}" href="images/{name}" media-type="{}"/>"#, asset.mime)?
        }
        if holds.iter().flatten().any(|name| *name == "scripted") {
            opf.push_str(
                "<item id=\"exercises\" href=\"scripts/exercises.js\" media-type=\"application/javascript\"/>\n",
            );
        }
        for (i, names) in holds.iter().enumerate() {
            let properties =
                if names.is_empty() { String::new() } else { format!(r#" properties="{}""#, names.join(" ")) };
            writeln!(
                opf,
                r#"<item id="s{i}" href="{}" media-type="application/xhtml+xml"{properties}/>"#,
                self.path(i)
            )?;
            if self.fixed && !drawn.contains(&i) {
                writeln!(opf, r#"<item id="g{i}" href="art/page-{}.svg" media-type="image/svg+xml"/>"#, i + 1)?
            }
        }
        writeln!(opf, "</manifest><spine toc=\"ncx\" page-progression-direction=\"{progression}\">")?;
        for i in 0..self.count() {
            if self.fixed {
                let side =
                    if self.book.view.styles().page.recto(i) == (progression == "ltr") { "right" } else { "left" };
                writeln!(opf, "<itemref idref=\"s{i}\" properties=\"page-spread-{side}\"/>")?
            } else {
                writeln!(opf, "<itemref idref=\"s{i}\"/>")?
            }
        }
        opf.push_str("</spine></package>\n");
        Ok(opf)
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
        self.navigation(&mut nav)?;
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
            )?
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
        let mut scripted = false;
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
        let regions = if self.fixed { self.regions()? } else { None };
        if let Some(regions) = &regions {
            zip.add("OEBPS/regions.xhtml", regions.as_bytes(), 9)?
        }
        zip.add(
            "OEBPS/content.opf",
            self.opf(cover.as_ref(), &plates, &drawn, &holds, regions.is_some())?.into_bytes(),
            9,
        )?;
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
}
