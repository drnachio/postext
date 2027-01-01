//! Office Open Packaging Conventions. Add a content type and relationship
//! together with the part that owns them. External targets are links only.
use super::{Metadata, Result, Writer, Xml, map};
use crate::{publication::container::Container, runtime::Job};
use std::fmt::Write;

const DECL: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const OPC: &str = "http://schemas.openxmlformats.org/package/2006";
pub(super) const WORD: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
pub(super) const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub(super) const MATH: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";
const CT: &str = "application/vnd.openxmlformats-officedocument";
const NS: &str = concat!(
    r#"xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" "#,
    r#"xmlns:wp14="http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing" "#,
    r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
    r#"xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture" "#,
    r#"xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" "#,
    r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" "#,
    r#"xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" "#,
    r#"xmlns:w15="http://schemas.microsoft.com/office/word/2012/wordml" "#,
    r#"xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" "#,
    r#"mc:Ignorable="w14 w15 wp14""#,
);
pub(super) fn word(root: &str, body: &str) -> String {
    format!(r#"{DECL}<w:{root} xmlns:w="{WORD}" xmlns:r="{REL}" xmlns:m="{MATH}" {NS}>{body}</w:{root}>"#)
}
#[derive(Default)]
struct Relationships(String);
impl Relationships {
    fn add(&mut self, key: &str, kind: &str, target: &str) -> Result<()> {
        let base = if kind == "metadata/core-properties" { format!("{OPC}/relationships") } else { REL.into() };
        let external = if kind == "hyperlink" { r#" TargetMode="External""# } else { "" };
        write!(self.0, r#"<Relationship Id="rId{key}" Type="{base}/{kind}" Target="{}"{external}/>"#, Xml(target))?;
        Ok(())
    }
    fn links(&mut self, links: &[String]) -> Result<()> {
        for (i, dest) in links.iter().enumerate() {
            self.add(&format!("Link{}", i + 1), "hyperlink", dest)?;
        }
        Ok(())
    }
    fn finish(self) -> String {
        format!(r#"{DECL}<Relationships xmlns="{OPC}/relationships">{}</Relationships>"#, self.0)
    }
}
struct Package {
    archive: Container,
    types: String,
    root: Relationships,
    main: Relationships,
}
impl Package {
    fn new(limit: usize) -> Result<Self> {
        let archive = Container::new(limit)?;
        let types = format!(
            r#"{DECL}<Types xmlns="{OPC}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>"#
        );
        Ok(Self { archive, types, root: Relationships::default(), main: Relationships::default() })
    }
    fn add(&mut self, path: &str, ty: &str, xml: &str) -> Result<()> {
        write!(self.types, r#"<Override PartName="/{path}" ContentType="{ty}+xml"/>"#)?;
        self.archive.add(path, xml, 6)
    }
    fn part(&mut self, id: &str, kind: &str, file: &str, root: &str, content: &str) -> Result<()> {
        self.main.add(id, kind, file)?;
        self.add(&format!("word/{file}"), &format!("{CT}.wordprocessingml.{kind}"), &word(root, content))
    }
    fn properties(&mut self, m: &Metadata) -> Result<()> {
        self.root.add("1", "officeDocument", "word/document.xml")?;
        self.root.add("2", "metadata/core-properties", "docProps/core.xml")?;
        self.root.add("3", "extended-properties", "docProps/app.xml")?;
        let date = &m.modified;
        let mut own = String::new();
        // A name can have a comma of its own.
        let creators = m.creators.join(if m.creators.iter().any(|c| c.contains(',')) { "; " } else { ", " });
        for (name, value) in [("title", &m.title), ("creator", &creators), ("language", &m.language)] {
            if !value.is_empty() {
                write!(own, "<dc:{name}>{}</dc:{name}>", Xml(value))?;
            }
        }
        let core = format!(
            r#"{DECL}<cp:coreProperties xmlns:cp="{OPC}/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">{own}<dcterms:created xsi:type="dcterms:W3CDTF">{date}</dcterms:created><dcterms:modified xsi:type="dcterms:W3CDTF">{date}</dcterms:modified></cp:coreProperties>"#
        );
        self.add("docProps/core.xml", "application/vnd.openxmlformats-package.core-properties", &core)?;
        self.add("docProps/app.xml",&format!("{CT}.extended-properties"),&format!(r#"{DECL}<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>Postext</Application><DocSecurity>0</DocSecurity></Properties>"#))
    }
    fn review(&mut self, part: map::MapPart) -> Result<()> {
        self.root.add("4", "custom-properties", "docProps/custom.xml")?;
        let mut props = format!(
            r#"{DECL}<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes">"#
        );
        let mut id = 2;
        let mut add = |name: &str, text: &str| -> Result<()> {
            write!(
                props,
                r#"<property fmtid="{{D5CDD505-2E9C-101B-9397-08002B2CF9AE}}" pid="{id}" name="postext.{name}"><vt:lpwstr>{}</vt:lpwstr></property>"#,
                Xml(text)
            )?;
            id += 1;
            Ok(())
        };
        for (k, v) in part.props {
            add(k, &v)?;
        }
        for (i, v) in part.batches.into_iter().enumerate() {
            add(&format!("chapters.{}", i + 1), &v)?;
        }
        props.push_str("</Properties>");
        self.add("docProps/custom.xml", &format!("{CT}.custom-properties"), &props)?;
        self.main.add("Map", "customXml", "../customXml/item1.xml")?;
        self.archive.add("customXml/item1.xml", format!("{DECL}{}", part.xml), 6)?;
        self.add("customXml/itemProps1.xml",&format!("{CT}.customXmlProperties"),&format!(r#"{DECL}<ds:datastoreItem ds:itemID="{}" xmlns:ds="http://schemas.openxmlformats.org/officeDocument/2006/customXml"><ds:schemaRefs><ds:schemaRef ds:uri="{}"/></ds:schemaRefs></ds:datastoreItem>"#,part.guid,map::NAMESPACE))?;
        let mut rels = Relationships::default();
        rels.add("1", "customXmlProps", "itemProps1.xml")?;
        self.archive.add("customXml/_rels/item1.xml.rels", rels.finish(), 6)
    }
    fn finish(mut self, job: &Job<'_>) -> Result<Vec<u8>> {
        self.types.push_str("</Types>");
        self.archive.add("[Content_Types].xml", self.types, 6)?;
        self.archive.add("_rels/.rels", self.root.finish(), 6)?;
        self.archive.add("word/_rels/document.xml.rels", self.main.finish(), 6)?;
        self.archive.finish(job.cancel)
    }
}
impl Writer<'_> {
    pub(super) fn pack(&mut self, chapters: &[&crate::Chapter], job: &Job<'_>) -> Result<Vec<u8>> {
        self.prepare_package(chapters, job)?.finish(job)
    }

    pub(super) fn prepare_package(&mut self, chapters: &[&crate::Chapter], job: &Job<'_>) -> Result<PreparedDocument> {
        job.cancel.check()?;
        let mut pkg = Package::new(self.options.max_bytes)?;
        pkg.properties(&self.meta)?;
        let styles = self.settle()?;
        self.body.push_str("</w:body>");
        // The colour of the paper, which a page of a fixed file paints itself.
        let ground = self.styles.page.background;
        let paper = (!self.fixed && !self.plain && ground.a > 0 && ground != crate::Color::WHITE)
            .then(|| format!(r#"<w:background w:color="{:02X}{:02X}{:02X}"/>"#, ground.r, ground.g, ground.b));
        if let Some(paper) = &paper {
            self.body.insert_str(0, paper);
        }
        let story = std::mem::take(&mut self.body);
        pkg.add("word/document.xml", &format!("{CT}.wordprocessingml.document.main"), &word("document", &story))?;
        pkg.part("Styles", "styles", "styles.xml", "styles", &styles)?;
        let mut settings = String::new();
        if paper.is_some() {
            settings.push_str("<w:displayBackgroundShape/>");
        }
        if !self.fonts.empty() {
            settings.push_str("<w:embedTrueTypeFonts/>");
        }
        if !self.fixed && !self.plain && self.styles.page.mirror {
            settings.push_str("<w:mirrorMargins/>");
        }
        // Paragraphs that do not divide words say so in their style.
        let hyphenate = !self.plain && !self.fixed && self.divides();
        write!(settings, r#"<w:defaultTabStop w:val="720"/><w:autoHyphenation w:val="{hyphenate}"/>"#)?;
        if !self.fixed && !self.plain && self.slots.parity {
            settings.push_str("<w:evenAndOddHeaders/>");
        }
        settings.push_str(r#"<w:characterSpacingControl w:val="doNotCompress"/>"#);
        // Word fills the pages of the contents and the index when it opens
        // the file.
        if [r#"w:val="ptx:toc""#, r#"w:val="ptx:index""#].iter().any(|tag| story.contains(tag)) {
            settings.push_str(r#"<w:updateFields w:val="true"/>"#);
        }
        if !self.notes.is_empty() {
            settings.push_str(&super::flow::notes(&self.styles, None));
        }
        settings.push_str(r#"<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/>"#);
        for name in [
            "overrideTableStyleFontSizeAndJustification",
            "enableOpenTypeFeatures",
            "doNotFlipMirrorIndents",
            "differentiateMultirowTableHeaders",
        ] {
            if name == "enableOpenTypeFeatures" && !self.fixed {
                continue;
            }
            write!(
                settings,
                r#"<w:compatSetting w:name="{name}" w:uri="http://schemas.microsoft.com/office/word" w:val="1"/>"#
            )?;
        }
        settings.push_str("</w:compat><w:doNotAutoCompressPictures/>");
        pkg.part("Settings", "settings", "settings.xml", "settings", &settings)?;
        pkg.part(
            "WebSettings",
            "webSettings",
            "webSettings.xml",
            "webSettings",
            "<w:optimizeForBrowser/><w:allowPNG/>",
        )?;
        let mut font_rels = Relationships::default();
        let font_table = self.fonts.take_parts(job.cancel, |i, data| {
            let path = format!("fonts/font{i}.odttf");
            font_rels.add(&i.to_string(), "font", &path)?;
            pkg.archive.add(&format!("word/{path}"), data, 6)
        })?;
        if !font_table.is_empty() {
            pkg.types.push_str(r#"<Default Extension="odttf" ContentType="application/vnd.openxmlformats-officedocument.obfuscatedFont"/>"#);
            pkg.archive.add("word/_rels/fontTable.xml.rels", font_rels.finish(), 6)?;
        }
        pkg.part("FontTable", "fontTable", "fontTable.xml", "fonts", &font_table)?;
        if !self.list_starts.is_empty() {
            pkg.part("Numbering", "numbering", "numbering.xml", "numbering", &self.numbering()?)?;
        }
        if !self.notes.is_empty() {
            let prefix = self.separators();
            pkg.part("Footnotes", "footnotes", "footnotes.xml", "footnotes", &format!("{prefix}{}", self.notes))?;
            if !self.note_links.is_empty() {
                let mut rels = Relationships::default();
                rels.links(&self.note_links)?;
                pkg.archive.add("word/_rels/footnotes.xml.rels", rels.finish(), 6)?;
            }
        }
        if self.plain {
            pkg.part("Ftr1", "footer", "footer1.xml", "ftr", super::styles::PAGE_FIELD)?;
        }
        // Every drawing resolves relationship ids relative to its own
        // part, including rules on a margin note drawn in a header.
        let mut running_images = vec![];
        for (prefix, kind, tag, stories) in
            [("Hdr", "header", "hdr", &self.headers), ("Ftr", "footer", "ftr", &self.footers)]
        {
            for (n, story) in stories.iter().enumerate() {
                let i = n + 1;
                let file = format!("{kind}{i}.xml");
                pkg.part(&format!("{prefix}{i}"), kind, &file, tag, story)?;
                let mut known = std::collections::BTreeSet::new();
                for embedded in story.split("r:embed=\"rIdImg").skip(1) {
                    let Some((id, _)) = embedded.split_once('"') else { continue };
                    let n = id
                        .parse::<usize>()
                        .ok()
                        .filter(|n| (1..=self.media.parts.len()).contains(n))
                        .ok_or_else(|| crate::Error::Export("missing Word running image".into()))?;
                    known.insert(n);
                }
                if !known.is_empty() {
                    running_images.push((file, known));
                }
            }
        }
        let format = if self.fixed {
            super::Format::DocxFacsimile
        } else if self.plain {
            super::Format::DocxSemantic
        } else {
            super::Format::Docx
        };
        Ok(PreparedDocument {
            pkg,
            format,
            media: std::mem::take(&mut self.media),
            running_images,
            links: std::mem::take(&mut self.links),
            review: self.map_part(chapters, job)?,
            diagnostics: vec![],
            max_bytes: self.options.max_bytes,
            #[cfg(feature = "raster")]
            max_pixels: self.options.max_pixels,
        })
    }
}

/// A Word document awaiting optional host-rendered previews. Its text,
/// fonts and review map are already written. No chapter will be parsed again.
pub struct PreparedDocument {
    pkg: Package,
    format: super::Format,
    media: super::media::Catalog,
    running_images: Vec<(String, std::collections::BTreeSet<usize>)>,
    links: Vec<String>,
    review: Option<map::MapPart>,
    pub(super) diagnostics: Vec<crate::Diagnostic>,
    max_bytes: usize,
    #[cfg(feature = "raster")]
    max_pixels: u64,
}
impl PreparedDocument {
    /// Distinct vector drawings and requested raster dimensions in pixels,
    /// ordered by first use. Supply previews by zero-based position.
    #[cfg(feature = "raster")]
    pub fn previews(&self) -> impl Iterator<Item = (&[u8], u32, u32)> {
        self.media.previews()
    }

    /// Supply one PNG computed by the application. Unsupplied images use
    /// the built-in renderer. A failed submission leaves the slot open.
    #[cfg(feature = "raster")]
    pub fn supply(&mut self, index: usize, png: &[u8]) -> Result<()> {
        self.media.supply(index, png, self.max_bytes, self.max_pixels)
    }

    /// Render any missing previews and finish the DOCX package.
    pub fn write(mut self, cancel: &crate::CancellationToken) -> Result<super::Publication> {
        let job = Job { cancel, report: &mut |_| {}, pass: 1 };
        let format = self.format;
        let diagnostics = std::mem::take(&mut self.diagnostics);
        let max_bytes = self.max_bytes;
        let result = super::Publication {
            format,
            bytes: self.finish(&job)?,
            files: vec![],
            diagnostics,
            weight: None,
            names: Default::default(),
        };
        result.check_size(max_bytes)?;
        Ok(result)
    }

    fn finish(self, job: &Job<'_>) -> Result<Vec<u8>> {
        let mut pkg = self.pkg;
        let media = self.media;
        #[cfg(feature = "raster")]
        let media = {
            let mut media = media;
            media.settle(self.max_pixels, self.max_bytes, job.cancel)?;
            media
        };
        // Preview bytes can share a part with another image. Resolve
        // both body and running relationships after that choice.
        let target = |n: usize| {
            let part = &media.parts[n - 1];
            format!("media/image{}.{}", part.target, part.ext)
        };
        for (file, images) in self.running_images {
            let mut rels = Relationships::default();
            for id in images {
                rels.add(&format!("Img{id}"), "image", &target(id))?;
            }
            pkg.archive.add(&format!("word/_rels/{file}.rels"), rels.finish(), 6)?;
        }
        let mut types = std::collections::BTreeSet::new();
        for (i, part) in media.parts.iter().enumerate() {
            job.cancel.check()?;
            let n = i + 1;
            let file = target(n);
            if types.insert(part.ext) {
                write!(pkg.types, r#"<Default Extension="{}" ContentType="{}"/>"#, part.ext, part.mime)?;
            }
            pkg.main.add(&format!("Img{n}"), "image", &file)?;
            if part.target == n {
                pkg.archive.add(&format!("word/{file}"), &part.data, 0)?;
            }
        }
        pkg.main.links(&self.links)?;
        if let Some(part) = self.review {
            pkg.review(part)?;
        }
        pkg.finish(job)
    }
}
