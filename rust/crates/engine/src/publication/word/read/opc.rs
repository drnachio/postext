//! Follow internal OPC relationships relative to the owning part. A
//! relationship is data, never a request to the operating system.
use super::{
    Archive, CancellationToken, Error, Index, ReadOptions, Result, Value, WordDocument, invalid, map, props, story,
    trace::Trace,
};
use crate::{Diagnostic, ResourceProvider};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use roxmltree::{Document, ParsingOptions};
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::Arc;

#[cfg(test)]
mod tests;

const PKG: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
pub(super) struct Link {
    pub kind: String,
    pub target: String,
    pub external: bool,
}
pub(super) type Links = Index<Link>;
fn target(owner: &str, path: &str) -> Result<String> {
    if path.contains(['\\', ':', '\0']) {
        return Err(invalid("invalid internal relationship"));
    }
    let mut parts = if path.starts_with('/') {
        vec![]
    } else {
        owner.rsplit_once('/').map_or_else(Vec::new, |(dir, _)| dir.split('/').collect())
    };
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop().ok_or_else(|| invalid("relationship leaves package"))?;
            }
            _ => parts.push(seg),
        }
    }
    if parts.is_empty() {
        return Err(invalid("empty part name"));
    }
    Ok(parts.join("/"))
}
fn decode(bytes: &[u8]) -> Result<Cow<'_, str>> {
    if bytes.starts_with(&[0xfe, 0xff]) || bytes.starts_with(&[0xff, 0xfe]) {
        if !bytes.len().is_multiple_of(2) {
            return Err(invalid("truncated UTF-16 XML"));
        }
        let units = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| if bytes[0] == 0xfe { u16::from_be_bytes(*p) } else { u16::from_le_bytes(*p) });
        let mut text = String::with_capacity(bytes.len() / 2);
        for c in char::decode_utf16(units) {
            text.push(c.map_err(|_| invalid("invalid UTF-16 XML"))?);
        }
        return Ok(Cow::Owned(text));
    }
    Ok(Cow::Borrowed(
        std::str::from_utf8(bytes).map_err(|_| invalid("invalid UTF-8 XML"))?.trim_start_matches('\u{feff}'),
    ))
}

fn part(links: &Links, kind: &str) -> Option<String> {
    links.values().find(|r| !r.external && r.kind == kind).map(|r| r.target.clone())
}

pub(super) struct Parts<'a> {
    archive: Option<Archive>,
    names: BTreeSet<String>,
    options: &'a ReadOptions,
    stream_only: Option<String>,
    stream_nodes: u32,
    pub cancel: &'a CancellationToken,
    images: Index<Arc<[u8]>>,
    references_left: usize,
}
impl<'a> Parts<'a> {
    pub fn new(archive: Archive, options: &'a ReadOptions, cancel: &'a CancellationToken) -> Result<Self> {
        let names = archive.paths()?.into_iter().collect();
        Ok(Self { archive: Some(archive), names, ..Self::story_only(options, cancel) })
    }
    // The main part can be renamed. The package relationships select
    // it after indexing, before looking at styles, pictures or the map.
    pub(super) fn for_review(
        bytes: Arc<[u8]>,
        options: &'a ReadOptions,
        cancel: &'a CancellationToken,
    ) -> Result<Self> {
        Self::streaming(bytes, options, cancel, 512 << 20, 24_000_000)
    }
    fn streaming(
        bytes: Arc<[u8]>,
        options: &'a ReadOptions,
        cancel: &'a CancellationToken,
        file_bytes: usize,
        stream_nodes: u32,
    ) -> Result<Self> {
        cancel.check()?;
        let archive = Archive::container(bytes, crate::Limits { file_bytes, ..options.limits })?;
        let mut parts = Self::new(archive, options, cancel)?;
        parts.stream_nodes = stream_nodes;
        for path in &parts.names {
            if parts.archive()?.file_size(path)?.is_some_and(|size| size > options.limits.file_bytes) {
                if parts.stream_only.is_some() {
                    return Err(Error::Limit("file size"));
                }
                parts.stream_only = Some(path.clone());
            }
        }
        Ok(parts)
    }
    fn story_only(options: &'a ReadOptions, cancel: &'a CancellationToken) -> Self {
        Self {
            archive: None,
            names: BTreeSet::new(),
            options,
            stream_only: None,
            stream_nodes: options.xml_nodes,
            cancel,
            images: Index::new(),
            references_left: options.limits.total_bytes,
        }
    }
    fn archive(&self) -> Result<&Archive> {
        self.archive.as_ref().ok_or_else(|| invalid("an in-memory story has no package members"))
    }
    fn read_part(&self, path: &str) -> Result<Arc<[u8]>> {
        // A second relationship can name the main part as an image,
        // a styles part, or even the root relationship list itself.
        if self.stream_only.as_deref() == Some(path) {
            return Err(Error::Limit("file size"));
        }
        self.archive()?.read(path)
    }
    pub fn charge(&mut self, bytes: usize) -> Result<()> {
        self.references_left =
            self.references_left.checked_sub(bytes).ok_or(Error::Limit("Word reference expansion"))?;
        Ok(())
    }
    pub fn image(&mut self, path: &str) -> Result<Arc<[u8]>> {
        self.cancel.check()?;
        self.charge(path.len())?;
        if let Some(b) = self.images.get(path) {
            return Ok(b.clone());
        }
        let b = self.read_part(path)?;
        self.images.insert(path.to_owned(), b.clone());
        Ok(b)
    }
    fn xml<T>(&mut self, path: &str, f: impl FnOnce(&mut Self, &Document<'_>) -> Result<T>) -> Result<T> {
        self.cancel.check()?;
        let data = self.read_part(path)?;
        let text = decode(&data)?;
        let options = ParsingOptions { allow_dtd: false, nodes_limit: self.options.xml_nodes, ..Default::default() };
        let xml = Document::parse_with_options(&text, options).map_err(|e| invalid(format!("{path}: {e}")))?;
        self.cancel.check()?;
        f(self, &xml)
    }
    fn links(&mut self, owner: &str) -> Result<Links> {
        let path = owner
            .rsplit_once('/')
            .map_or_else(|| format!("_rels/{owner}.rels"), |(dir, name)| format!("{dir}/_rels/{name}.rels"));
        if !self.names.contains(&path) {
            return Ok(Links::new());
        }
        self.xml(&path, |_, doc| {
            let mut out = Links::new();
            for node in doc.root_element().children().filter(|n| n.has_tag_name((PKG, "Relationship"))) {
                let id = node.attribute("Id").ok_or_else(|| invalid("relationship lacks id"))?;
                let kind = node.attribute("Type").unwrap_or_default().rsplit('/').next().unwrap_or_default().to_owned();
                let external = node.attribute("TargetMode") == Some("External");
                let location = node.attribute("Target").ok_or_else(|| invalid("missing relationship target"))?;
                let target =
                    if external || kind == "hyperlink" { location.to_owned() } else { target(owner, location)? };
                if out.insert(id.to_owned(), Link { kind, target, external }).is_some() {
                    return Err(invalid("duplicate relationship id"));
                }
            }
            Ok(out)
        })
    }

    fn extensions(&mut self, out: &mut WordDocument, links: &Links) -> Result<()> {
        let mut visited = BTreeSet::new();
        for link in links.values().filter(|v| !v.external && v.kind == "customXml") {
            // An editor can drop the part and keep the relationship.
            if !self.names.contains(&link.target) || !visited.insert(&link.target) {
                continue;
            }
            self.xml(&link.target, |this, doc| {
                let root = doc.root_element();
                if root.has_tag_name((map::NAMESPACE, "postextExportMap")) {
                    if !this.options.review_map {
                        return Ok(());
                    }
                    if out.review.source.is_some() {
                        return Err(invalid("multiple export maps"));
                    }
                    let text: String =
                        root.children().filter_map(|n| if n.is_text() { n.text() } else { None }).collect();
                    let raw: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
                    let data = STANDARD.decode(raw).map_err(|_| invalid("invalid export map encoding"))?;
                    let bytes = postext_compress::inflate_raw(&data, this.options.map_bytes).map_err(|e| match e {
                        postext_compress::CompressError::OutputLimitExceeded => Error::Limit("Word review map"),
                        _ => invalid("invalid export map compression"),
                    })?;
                    this.cancel.check()?;
                    let map: Value = serde_json::from_slice(&bytes).map_err(|e| invalid(format!("review map: {e}")))?;
                    if map["version"] != 1 || root.attribute("v") != Some("1") {
                        return Err(Error::Version("Word review map".into()));
                    }
                    if !map["chapters"].is_array()
                        || !map["fragments"].is_array()
                        || map["exportId"].as_str().is_none()
                        || root.attribute("exportId") != map["exportId"].as_str()
                        || root.attribute("variant") != map["variant"].as_str()
                    {
                        return Err(invalid("inconsistent review map"));
                    }
                    out.review.source = Some(map);
                } else if root.has_tag_name(("https://postext.dev/word-template", "postextWordTemplate")) {
                    if let Ok(value) = serde_json::from_str::<Value>(root.text().unwrap_or_default())
                        && value["version"] == 1
                    {
                        out.template = Some(value);
                    } else {
                        out.diagnostics.push(Diagnostic::warning("docxTemplate", "ignored invalid embedded template"));
                    }
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    fn main_story(&mut self, path: &str, mut visit: impl FnMut(&mut Self, &Document<'_>) -> Result<()>) -> Result<()> {
        use super::batches;
        use std::io::BufRead;
        self.cancel.check()?;
        let (archive, member) = self.archive()?.member(path)?;
        if member.size() > batches::TARGET.min(self.options.xml_batch_bytes) {
            let mut reader = member.reader(&archive).map_err(|e| invalid(format!("main story: {e:?}")))?;
            let head = reader.fill_buf().map_err(|e| invalid(e.to_string()))?;
            if !head.starts_with(&[0xfe, 0xff]) && !head.starts_with(&[0xff, 0xfe]) {
                let options = ReadOptions { xml_nodes: self.stream_nodes, ..*self.options };
                batches::read(&mut reader, &options, self.cancel, |doc| visit(self, doc))?;
                return reader.finish().map_err(|e| invalid(format!("main story archive: {e:?}")));
            }
        }
        self.xml(path, visit)
    }

    /// The strings that an export left in the custom properties. A part that
    /// is no XML says nothing.
    fn trace(&mut self, path: &str) -> Result<Option<Trace>> {
        let read = self.xml(path, |_, doc| {
            let list = doc.root_element().children().filter(|n| n.tag_name().name() == "property");
            Ok(list
                .filter_map(|n| {
                    let name = n.attribute("name")?.strip_prefix("postext.")?;
                    let text = n.descendants().filter(|t| t.is_text()).filter_map(|t| t.text()).collect::<String>();
                    Some((name.to_owned(), text))
                })
                .collect::<Index<_>>())
        });
        match read {
            Ok(props) => Ok(Trace::read(&props)),
            Err(Error::Archive(_)) => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn review_parts(&mut self, root: &Links, links: &Links, out: &mut WordDocument) -> Result<()> {
        self.extensions(out, links)?;
        if self.options.review_map {
            // Some editors retain the standard part but lose its relationship.
            let props = part(root, "custom-properties")
                .filter(|p| self.names.contains(p))
                .or_else(|| self.names.get("docProps/custom.xml").cloned());
            if let Some(path) = props {
                out.review.trace = self.trace(&path)?;
            }
            if let (Some(trace), Some(id)) = (&out.review.trace, out.export_id())
                && trace.id != id.trim()
            {
                // A pasted map cannot identify these bookmarks. Keep the
                // surviving trace so recovery can check the original book.
                out.review.source = None;
            }
        }
        Ok(())
    }

    fn root(&mut self) -> Result<(Links, String)> {
        let root = self.links("")?;
        let main = part(&root, "officeDocument").ok_or_else(|| invalid("missing main story"))?;
        if self.stream_only.as_ref().is_some_and(|only| only != &main) {
            return Err(Error::Limit("file size"));
        }
        Ok((root, main))
    }
    pub(super) fn status(mut self) -> Result<super::ReviewStatus> {
        use super::ReviewStatus;
        let (root, main) = self.root()?;
        let links = self.links(&main)?;
        let mut out = WordDocument::default();
        self.review_parts(&root, &links, &mut out)?;
        if out.review.source.is_some() {
            return Ok(ReviewStatus::Embedded);
        }
        if out.review.trace.is_some() {
            return Ok(ReviewStatus::Lost);
        }
        // Only a file without either part needs a search for a surviving
        // bookmark. No styles, fonts, note stories or images are needed.
        let mut found = false;
        self.main_story(&main, |_, doc| {
            found |= doc.descendants().any(|n| {
                super::w(n, "bookmarkStart") && super::attr(n, "name").is_some_and(|s| s.starts_with("_ptx_"))
            });
            Ok(())
        })?;
        Ok(if found { ReviewStatus::Lost } else { ReviewStatus::Absent })
    }

    pub fn read(self) -> Result<WordDocument> {
        self.read_stories(false)
    }
    pub(super) fn review(self) -> Result<super::BookReview> {
        self.read_stories(true).map(super::BookReview)
    }
    fn read_stories(mut self, review_only: bool) -> Result<WordDocument> {
        let (root, main) = self.root()?;
        let mut out = WordDocument { output_limit: self.options.limits.total_bytes, ..Default::default() };
        if let Some(core) = part(&root, "core-properties").filter(|p| self.names.contains(p)) {
            self.xml(&core, |_, doc| {
                let property = |k: &str| {
                    doc.root_element()
                        .children()
                        .find(|n| n.has_tag_name(("http://purl.org/dc/elements/1.1/", k)))
                        .and_then(|n| n.text())
                        .map(str::to_owned)
                };
                out.title = property("title");
                out.author = property("creator");
                Ok(())
            })?;
        }
        let links = self.links(&main)?;
        self.review_parts(&root, &links, &mut out)?;
        if let Some(path) = part(&links, "styles") {
            self.xml(&path, |_, doc| {
                props::styles(&mut out, doc.root_element());
                Ok(())
            })?;
        }
        if let Some(path) = part(&links, "numbering") {
            self.xml(&path, |_, doc| {
                props::numbering(&mut out, doc.root_element());
                Ok(())
            })?;
        }
        self.main_story(&main, |this, doc| {
            story::main(this, &links, &mut out, doc.root_element())?;
            // A whole body child has been interpreted. Its bookmarks
            // and fields may span later batches, so retain Review.
            if review_only {
                out.blocks.clear();
                out.pictures.clear();
            }
            Ok(())
        })?;
        out.review.close();
        for kind in ["footnotes", "endnotes"] {
            if let Some(path) = part(&links, kind) {
                let related = self.links(&path)?;
                self.xml(&path, |this, doc| {
                    story::notes(this, &related, &mut out, doc.root_element(), kind == "endnotes")
                })?;
            }
        }
        if self.options.review_map
            && (out.review.source.is_some() || !out.review.records.is_empty())
            && let Some(path) = part(&links, "comments").or_else(|| {
                // Some editors preserve the standard part and its range
                // marks but omit the relationship. Never read a host path.
                (main == "word/document.xml" && self.names.contains("word/comments.xml"))
                    .then(|| "word/comments.xml".to_owned())
            })
        {
            self.xml(&path, |_, doc| {
                for n in doc.root_element().children().filter(|n| super::w(*n, "comment")) {
                    let Some(id) = super::attr(n, "id") else {
                        continue;
                    };
                    let author = super::attr(n, "author").map(str::to_owned);
                    let text = n
                        .children()
                        .filter(|p| super::w(*p, "p"))
                        .map(|p| {
                            p.descendants().filter(|t| super::w(*t, "t")).filter_map(|t| t.text()).collect::<String>()
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    if out.review.comments.insert(id.into(), (author, text)).is_some() {
                        return Err(invalid("duplicate comment id"));
                    }
                }
                Ok(())
            })?;
        }
        if !out.review.active.is_empty() {
            out.review.damaged = true;
        }
        self.cancel.check()?;
        if let Some(source) = out.review.source.take() {
            out.review.repair(super::review::array(&source["fragments"])?, None);
            out.review.source = Some(source);
        }
        if review_only {
            out.notes.clear();
            out.pictures.clear();
        }
        Ok(out)
    }
}

/// Read only the writer's stories and the trace. There is no need to
/// compress, inflate or even copy the manuscript and all of its media
/// into a second Word package to find out which bookmarks it would set.
pub(super) fn written(
    source: &crate::publication::Manuscript<'_>,
    format: crate::Format,
    options: &crate::ExportOptions,
    editor: Option<&super::super::Editor>,
    cancel: &CancellationToken,
) -> Result<WordDocument> {
    use super::{
        super::{editor::editable, package::word},
        batches,
    };
    use std::io::Read as _;
    let mut job = crate::runtime::Job { cancel, report: &mut |_| {}, pass: 1 };
    let mut writer = editable(source, format, options, &mut job, editor)?;
    let styles = writer.settle()?;
    let data = writer
        .map_data(&source.document().chapters().collect::<Vec<_>>(), &job)?
        .ok_or_else(|| invalid("missing Word proof map"))?;
    let mut props: Index<_> = data.props.into_iter().map(|(k, v)| (k.to_owned(), v)).collect();
    for (n, batch) in data.batches.into_iter().enumerate() {
        props.insert(format!("chapters.{}", n + 1), batch);
    }
    let body = std::mem::take(&mut writer.body);
    let notes = std::mem::take(&mut writer.notes);
    drop(writer);
    let limits = ReadOptions::default();
    let mut parts = Parts::story_only(&limits, cancel);
    let mut out = WordDocument::default();
    out.review.study = true;
    out.review.trace = Trace::read(&props);
    out.review.source = Some(data.map);
    let links = Links::new();
    let xml = word("styles", &styles);
    props::styles(&mut out, batches::tree(xml.as_bytes(), limits.xml_nodes)?.root_element());
    // Supply the same namespace context as the package. Chain the
    // envelope with the existing body so the XML reader can batch it.
    let wrapper = word("document", "");
    let (head, _) = wrapper.split_once("</w:document>").ok_or_else(|| invalid("missing document envelope"))?;
    let mut xml = head.as_bytes().chain(body.as_bytes()).chain(&b"</w:body></w:document>"[..]);
    batches::read(&mut xml, &limits, cancel, |doc| {
        story::main(&mut parts, &links, &mut out, doc.root_element())?;
        out.blocks.clear();
        Ok(())
    })?;
    out.review.close();
    if !notes.is_empty() {
        let xml = word("footnotes", &notes);
        let doc = batches::tree(xml.as_bytes(), limits.xml_nodes)?;
        story::notes(&mut parts, &links, &mut out, doc.root_element(), false)?;
        out.notes.clear();
    }
    Ok(out)
}
