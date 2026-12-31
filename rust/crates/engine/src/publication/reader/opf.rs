//! The package document of an EPUB: what the book is, its files and their
//! order, and how it can be read.
use super::super::media::Asset;
use super::{Reader, Xml, assets::suffix};
use crate::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// What a package has besides the pages and the pictures of the text.
pub(super) struct Files<'a> {
    pub cover: Option<&'a Asset>,
    pub plates: &'a BTreeMap<String, Asset>,
    /// Pages with their drawing inside them.
    pub drawn: &'a BTreeSet<usize>,
    /// What each page or chapter has to declare.
    pub holds: &'a [Vec<&'static str>],
    pub regions: bool,
    /// There are exercises to answer.
    pub exercises: bool,
    pub films: &'a [super::video::Film],
    /// Some films stop the others.
    pub coordinated: bool,
}

const FIXED: &str = "Fixed-layout edition: each page reproduces the printed page with selectable text in reading order, a navigable table of contents and print page numbers. Text does not reflow; readers can zoom.";
const FLOW: &str = "Reflowable text with structured headings, a navigable table of contents, page numbers of the printed edition, text alternatives for pictures and formulas, and footnotes linked both ways.";
const UNDESCRIBED: &str = "Reflowable text with structured headings, a navigable table of contents, page numbers of the printed edition and footnotes linked both ways. Some pictures have no text alternative.";

impl Reader<'_> {
    /// The page with the picture of the cover, before the first of the book.
    pub(super) fn cover_page(&self, cover: &Asset) -> Result<String> {
        let title = Xml(&self.book.meta.title);
        let mut s = self.root(&self.book.meta.title);
        let size = self.book.view.page(0).filter(|_| self.fixed).map(|p| self.viewport(p));
        if let Some((w, h)) = size {
            write!(s, r#"<meta name="viewport" content="width={}, height={}"/>"#, super::N(w), super::N(h))?;
        }
        s.push_str(r#"<link rel="stylesheet" type="text/css" href="../styles/book.css"/></head>"#);
        let file = format!("../images/cover.{}", suffix(cover.mime)?);
        if self.fixed {
            write!(
                s,
                r#"<body epub:type="cover"><img role="doc-cover" src="{file}" alt="{title}" style="display:block;width:100%;height:100%;object-fit:contain"/></body></html>"#
            )?
        } else {
            write!(
                s,
                r#"<body><section epub:type="cover" style="text-align:center"><img role="doc-cover" src="{file}" alt="{title}" style="max-width:100%;max-height:98vh"/></section></body></html>"#
            )?
        }
        Ok(s)
    }
    pub(super) fn cover_path(&self) -> &'static str {
        if self.fixed { "pages/cover.xhtml" } else { "text/cover.xhtml" }
    }
    fn accessibility(&self, opf: &mut String, files: &Files<'_>) -> Result<()> {
        let mut prop = |k: &str, s: &str| writeln!(opf, "<meta property=\"schema:{k}\">{}</meta>", Xml(s));
        let visual = self.assets.has_pictures || files.cover.is_some();
        let described = self.assets.has_alt;
        prop("accessMode", "textual")?;
        if visual {
            prop("accessMode", "visual")?
        }
        if described {
            prop("accessModeSufficient", "textual")?
        }
        if visual && (self.fixed || !described) {
            prop("accessModeSufficient", "textual,visual")?
        }
        let numbered = self.numbered_pages().next().is_some();
        let indexed = self.landmark_items().any(|(kind, _)| kind == "index");
        let (mathml, spoken) = self.formulas.written(files.holds);
        for (kind, has) in [
            ("structuralNavigation", true),
            ("tableOfContents", true),
            ("readingOrder", true),
            ("displayTransformability", !self.fixed),
            ("alternativeText", visual && described),
            ("MathML", mathml),
            ("latex", mathml),
            ("describedMath", spoken),
            ("pageNavigation", numbered),
            ("printPageNumbers", numbered),
            ("index", indexed),
            ("ARIA", true),
        ] {
            if has {
                prop("accessibilityFeature", kind)?
            }
        }
        // Nobody has looked at the films of a book for flashes.
        prop("accessibilityHazard", if self.assets.has_films { "unknown" } else { "none" })?;
        let mut summary = match (self.fixed, described) {
            (true, _) => FIXED,
            (_, true) => FLOW,
            _ => UNDESCRIBED,
        }
        .to_owned();
        if self.fixed && (mathml || spoken) {
            summary.push_str(" Formulas are drawn as vector pictures.");
        }
        prop("accessibilitySummary", &summary)?;
        Ok(())
    }
    pub(super) fn opf(&self, files: &Files<'_>) -> Result<String> {
        let &Files { cover, plates, drawn, holds, regions, .. } = files;
        let m = &self.book.meta;
        let page = &self.book.view.styles().page;
        // A comic turns its pages the way it is read, in any language.
        let comic = if self.fixed { super::comic::direction(self.book.view) } else { None };
        let right = comic.map_or(page.right_binding, |d| d == crate::comics::Direction::Rtl);
        let progression = if right { "rtl" } else { "ltr" };
        let front = self.book.view.chapter(0).map(|c| &c.front.metadata["tdm"]);
        let mining = front.and_then(super::super::metadata::reservation);
        let prefix = if mining.is_some() { " prefix=\"tdm: http://www.w3.org/ns/tdmrep#\"" } else { "" };
        let mut opf = format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="book-id" xml:lang="{}" dir="{}"{prefix}>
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
        for (i, name) in m.creators.iter().filter(|s| !s.trim().is_empty()).enumerate() {
            let n = i + 1;
            writeln!(
                opf,
                r##"<dc:creator id="creator-{n}">{}</dc:creator><meta refines="#creator-{n}" property="role" scheme="marc:relators">aut</meta><meta refines="#creator-{n}" property="display-seq">{n}</meta>"##,
                Xml(name.trim())
            )?
        }
        for s in &m.subjects {
            writeln!(opf, "<dc:subject>{}</dc:subject>", Xml(s))?
        }
        let date = super::date::w3c(&m.date).unwrap_or_default();
        for (k, s) in
            [("description", &m.description), ("date", &date), ("publisher", &m.publisher), ("rights", &m.rights)]
        {
            if !s.is_empty() {
                writeln!(opf, "<dc:{k}>{}</dc:{k}>", Xml(s))?
            }
        }
        if let Some((reserved, policy)) = mining {
            writeln!(opf, "<meta property=\"tdm:reservation\">{}</meta>", u8::from(reserved))?;
            if !policy.is_empty() {
                writeln!(opf, "<meta property=\"tdm:policy\">{}</meta>", Xml(policy))?
            }
        }
        self.accessibility(&mut opf, files)?;
        if self.fixed {
            opf.push_str("<meta property=\"rendition:layout\">pre-paginated</meta>\n");
            opf.push_str("<meta property=\"rendition:spread\">landscape</meta>\n");
        }
        // Kindle and some readers of Japanese take the progression and the
        // writing mode from this.
        let mode = match page.writing {
            crate::WritingMode::VerticalRl if !self.fixed => "vertical-rl",
            crate::WritingMode::VerticalLr if !self.fixed => "vertical-lr",
            crate::WritingMode::Horizontal if comic.is_some() && right => "horizontal-rl",
            _ => "",
        };
        if !mode.is_empty() {
            write!(opf, "<meta name=\"primary-writing-mode\" content=\"{mode}\"/>")?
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
            )?;
            if self.separate_cover_page() {
                writeln!(opf, r#"<item id="cover" href="{}" media-type="application/xhtml+xml"/>"#, self.cover_path())?
            }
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
        for (i, film) in files.films.iter().enumerate() {
            writeln!(opf, r#"<item id="v{i}" href="{}" media-type="{}"/>"#, Xml(&film.href), film.mime)?
        }
        if files.coordinated {
            opf.push_str("<item id=\"films\" href=\"scripts/videos.js\" media-type=\"application/javascript\"/>\n");
        }
        if files.exercises {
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
        if cover.is_some() && self.separate_cover_page() {
            let place = if self.fixed { " properties=\"rendition:page-spread-center\"" } else { "" };
            writeln!(opf, "<itemref idref=\"cover\"{place}/>")?
        }
        for i in 0..self.count() {
            if self.fixed {
                let side = if page.recto(i) != right { "right" } else { "left" };
                // The halves of a design for two pages go together on any screen.
                let both = self.book.view.page(i).and_then(|p| p.composed.as_ref()?.half);
                let both = if both.is_some() { " rendition:spread-both" } else { "" };
                writeln!(opf, "<itemref idref=\"s{i}\" properties=\"page-spread-{side}{both}\"/>")?
            } else {
                writeln!(opf, "<itemref idref=\"s{i}\"/>")?
            }
        }
        opf.push_str("</spine></package>\n");
        Ok(opf)
    }
}
