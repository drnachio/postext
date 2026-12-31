//! Resolve anchors once before writing either vocabulary. Logical blocks
//! remain borrowed, including blocks grouped into a BITS book part.
use super::{
    Finding, Options, Profile, Record, TagSet, check,
    front::{self, Parts},
    metadata::{article_metadata, s},
    references::Citations,
    xml::{self, Ids, group, tag},
};
use crate::{
    Block, BlockId, BlockKind, CancellationToken, Companion, Error, ExportOptions, Format, Inline, Manuscript, Result,
    Stage, citations, math::numbering, runtime::Job,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub(super) struct Item<'a> {
    pub id: BlockId,
    pub b: &'a Block,
}
impl Item<'_> {
    pub fn attr(&self, k: &str) -> &str {
        self.b.attrs.get(k).map_or("", String::as_str)
    }
}
pub(super) struct Heading {
    pub xml_id: String,
    pub number: String,
    pub title: String,
}
pub(super) struct Footnote {
    pub id: String,
    pub label: String,
    pub content: String,
}
pub(super) struct Writer<'a> {
    pub book: &'a Manuscript<'a>,
    pub pictures: Option<&'a super::prepared::Pictures>,
    pub settings: &'a Options,
    #[cfg(feature = "raster")]
    pub options: &'a ExportOptions,
    pub cancel: &'a CancellationToken,
    pub lang: String,
    pub authoring: bool,
    pub bits: bool,
    pub ids: Ids,
    pub findings: Vec<Finding>,
    pub heads: BTreeMap<BlockId, Heading>,
    pub heading_keys: BTreeMap<String, BlockId>,
    pub anchors: BTreeMap<String, String>,
    /// Keys of the anchors that stand at the start of a text.
    pub marks: BTreeMap<BlockId, Vec<String>>,
    /// Boxes without any text, which are their own anchor.
    pub boxes: BTreeMap<String, String>,
    /// Anchors that a reference or a link names.
    pub cited: BTreeSet<String>,
    pub formulas: BTreeMap<String, String>,
    pub formula_count: usize,
    pub macros: crate::math::Macros,
    pub citations: Citations<'a>,
    pub notes: Vec<Footnote>,
    pub note_keys: BTreeMap<BlockId, usize>,
    pub note_base: usize,
    pub chapter: usize,
    pub assets: Vec<Companion>,
    pub asset_keys: Vec<String>,
    pub asset_budget: usize,
    pub placed: BTreeSet<String>,
    pub requested: BTreeSet<String>,
    pub pending: Vec<String>,
    /// Explicit placement and, for resources defined by the block itself,
    /// its JATS cross-reference type. No diagram rendering in the prepass.
    pub explicit: BTreeMap<String, Option<&'static str>>,
    pub index: BTreeMap<BlockId, String>,
    pub terms: BTreeMap<String, (String, Value)>,
    pub recursion: usize,
    pub title: Option<BlockId>,
}
fn source(book: &Manuscript<'_>, options: &ExportOptions, bits: bool) -> Value {
    let mut fm = book.chapters.first().map_or_else(|| json!({}), |c| c.front.metadata.clone());
    if !fm.is_object() {
        fm = json!({});
    }
    let m = &options.metadata;
    for (key, t) in [
        ("title", &m.title),
        ("subtitle", &m.subtitle),
        ("publisher", &m.publisher),
        ("publishDate", &m.date),
        ("copyright", &m.rights),
        ("description", &m.description),
        ("lang", &m.language),
    ] {
        if !t.is_empty() {
            fm[key] = t.clone().into();
        }
    }
    if !m.creators.is_empty() {
        fm["author"] = json!(m.creators);
    }
    if !m.subjects.is_empty() {
        fm["keywords"] = json!(m.subjects);
    }
    if !m.identifier.is_empty() {
        fm[if bits { "isbn" } else { "doi" }] = m.identifier.clone().into();
    }
    if !bits && fm["article"].is_object() {
        let a = &mut fm["article"];
        for (k, v) in [
            ("title", &m.title),
            ("subtitle", &m.subtitle),
            ("doi", &m.identifier),
            ("lang", &m.language),
            ("abstract", &m.description),
        ] {
            if !v.is_empty() {
                a[k] = v.clone().into();
            }
        }
        if !m.creators.is_empty() {
            a["authors"] = json!(m.creators);
        }
        if !m.date.is_empty() && (a["dates"].is_null() || a["dates"].is_object()) {
            a["dates"]["published"] = m.date.clone().into();
        }
    }
    fm
}
fn body_items<'a>(book: &'a Manuscript<'_>) -> Vec<Item<'a>> {
    book.chapters
        .iter()
        .enumerate()
        .flat_map(|(chapter, c)| {
            c.blocks().enumerate().map(move |(index, b)| Item { id: BlockId { chapter, index }, b })
        })
        .collect()
}
impl<'a> Writer<'a> {
    fn new(
        book: &'a Manuscript<'a>,
        options: &'a ExportOptions,
        bits: bool,
        lang: String,
        cancel: &'a CancellationToken,
        mut findings: Vec<Finding>,
    ) -> Result<Self> {
        let settings = &options.scholarly;
        let dir = settings.asset_dir.trim_end_matches('/');
        if !settings.asset_dir.is_empty() {
            super::validate_path(dir)?;
        }
        let citations = match settings.reference_style {
            super::ReferenceStyle::Numbered => {
                Citations::new(citations::References::from_chapters(book.chapters.iter().map(AsRef::as_ref))?)
            }
            super::ReferenceStyle::Configured => Citations::configured(book.citations_with(cancel)?),
        };
        for d in citations.data().diagnostics() {
            findings.push(Finding { code: d.code, message: d.message.clone(), path: None });
        }
        Ok(Self {
            book,
            pictures: None,
            settings,
            #[cfg(feature = "raster")]
            options,
            cancel,
            lang,
            authoring: !bits && settings.tag_set == TagSet::Authoring,
            bits,
            ids: Ids::default(),
            findings,
            heads: BTreeMap::new(),
            heading_keys: BTreeMap::new(),
            anchors: BTreeMap::new(),
            marks: BTreeMap::new(),
            boxes: BTreeMap::new(),
            cited: BTreeSet::new(),
            formulas: BTreeMap::new(),
            macros: crate::math::Macros::from_settings(&book.document().config()["math"]["macros"]),
            formula_count: 0,
            citations,
            notes: vec![],
            note_keys: BTreeMap::new(),
            note_base: 0,
            chapter: 0,
            assets: vec![],
            asset_keys: vec![],
            asset_budget: options.max_bytes,
            placed: BTreeSet::new(),
            requested: BTreeSet::new(),
            pending: vec![],
            explicit: BTreeMap::new(),
            index: BTreeMap::new(),
            terms: BTreeMap::new(),
            recursion: 0,
            title: None,
        })
    }
    pub fn warn(&mut self, code: &'static str, message: impl Into<String>, path: Option<&str>) {
        if self.findings.len() < 16384 {
            self.findings.push(Finding { code, message: message.into(), path: path.map(str::to_owned) });
        }
    }
    pub fn guard(&self, n: usize) -> Result<()> {
        if self.findings.len() >= 16384 {
            return Err(Error::Limit("scholarly diagnostics"));
        }
        if n > self.asset_budget {
            return Err(Error::Limit("publication bytes"));
        }
        self.cancel.check()
    }
    fn plan(&mut self, items: &[Item<'_>], article: &Value) -> Result<()> {
        if !self.bits
            && let Some(i) = items.iter().find(|i| i.id.chapter == 0 && !matches!(i.b.kind, BlockKind::Directive(_)))
            && matches!(i.b.kind, BlockKind::Heading(1))
            && (s(&article["title"]).is_empty() || plain(&i.b.text.value) == s(&article["title"]).trim())
        {
            self.title = Some(i.id);
        }
        self.collect_marks(items);
        let mut sec = 0;
        for i in items {
            self.cancel.check()?;
            if self.title == Some(i.id) {
                continue;
            }
            let key = i.attr("id");
            match &i.b.kind {
                BlockKind::Heading(_) => {
                    let xml_id = if key.is_empty() {
                        sec += 1;
                        self.ids.fresh(&format!("sec{sec}"))
                    } else {
                        self.heading_keys.entry(key.into()).or_insert(i.id);
                        self.ids.fresh(key)
                    };
                    let outline = &self.book.outline;
                    let printed = outline.title(i.id, i.b);
                    // A number can stand for the title on the page.
                    let own = (!std::ptr::eq(printed, &i.b.text)).then_some(&*printed.value);
                    let number = own.or_else(|| outline.prefixes.get(&i.id).map(String::as_str)).unwrap_or("").trim();
                    let number = number.strip_suffix(['.', ':']).unwrap_or(number).to_owned();
                    self.heads.insert(i.id, Heading { xml_id, title: plain(&i.b.text.value), number });
                }
                BlockKind::Math(tex) => {
                    let mut id = None;
                    for (_, label) in numbering::labels(tex) {
                        if self.book.outline.numbering.get(label).is_none() {
                            continue;
                        }
                        let value = id.get_or_insert_with(|| self.ids.fresh(label));
                        self.formulas.entry(label.into()).or_insert_with(|| value.clone());
                    }
                }
                BlockKind::Resource(key) => {
                    let ty = i.b.model.as_deref().and_then(|model| match s(&model["kind"]) {
                        "diagram" => Some("fig"),
                        "table" => Some("table"),
                        "image" => self.book.document.picture(s(&model["file"])).map(|_| "fig"),
                        _ => None,
                    });
                    self.explicit.entry(key.to_string()).or_insert(ty);
                }
                _ => (),
            }
            for key in self.marks.get(&i.id).into_iter().flatten() {
                if !self.heading_keys.contains_key(key) && !self.anchors.contains_key(key) {
                    // A heading is already the target of its section.
                    let section = self.heads.get(&i.id).map(|h| h.xml_id.clone());
                    self.anchors.insert(key.clone(), section.unwrap_or_else(|| self.ids.fresh(key)));
                }
            }
            for span in i.b.text.spans.iter() {
                if let Inline::Citation(raw) = &span.role {
                    self.citations.scan(raw);
                }
            }
        }
        Ok(())
    }
    /// Where the anchors stand. The one of a container is on its first text.
    fn collect_marks(&mut self, items: &[Item<'_>]) {
        for (n, i) in items.iter().enumerate() {
            let own = i.b.annotations.iter().filter(|a| &*a.name == "anchor");
            let own = own.map(|a| a.attrs.get("id").map_or(&*a.label, String::as_str).to_owned());
            self.marks.entry(i.id).or_default().extend(own.filter(|key| !key.is_empty()));
            for span in i.b.text.spans.iter() {
                let key = match &span.role {
                    Inline::Reference(key) => Some(&**key),
                    Inline::Citation(raw) => self.sole_key(raw),
                    _ => None,
                };
                if let Some(key) = key.map(str::to_owned) {
                    self.cited.extend(crate::vdt::reference::unprefixed(&key).map(str::to_owned));
                    self.cited.insert(key);
                }
                self.cited.extend(span.hyperlink().and_then(|h| h.strip_prefix('#')).map(str::to_owned));
            }
            let BlockKind::Begin(name) = &i.b.kind else { continue };
            let key = i.attr("id").trim();
            if key.is_empty() {
                continue;
            }
            let end = if matches!(&**name, "page" | "composedPage") {
                super::flow::end_of_group(items, n)
            } else {
                items.len()
            };
            let host = items[n + 1..end].iter().take_while(|h| h.id.chapter == i.id.chapter).find(|h| {
                matches!(
                    h.b.kind,
                    BlockKind::Heading(_) | BlockKind::Paragraph | BlockKind::Quote | BlockKind::ListItem(..)
                )
            });
            if let Some(host) = host {
                self.marks.entry(host.id).or_default().insert(0, key.into());
            } else if &**name == "callout" {
                let id = self.ids.fresh(key);
                self.boxes.insert(key.into(), id.clone());
                self.anchors.insert(key.into(), id);
            }
        }
        self.marks.retain(|_, keys| !keys.is_empty());
    }
    fn article(&mut self, items: &[Item<'a>], meta: &Value) -> Result<(String, Vec<String>)> {
        let mut parts = Parts::default();
        let body = self.flow(items, &mut parts)?;
        self.citations.finish();
        let front = front::front(meta, &self.lang, &parts, self.settings, &mut self.ids, &mut self.findings);
        let mut back = parts.back;
        if !self.authoring {
            back += &parts.sections;
            back += &self.footnotes(0);
        }
        back += &self.citations.xml(
            &mut self.ids,
            &self.lang,
            self.settings.references,
            self.authoring,
            &mut self.findings,
        );
        let xml = front + &group("body", body) + &group("back", back);
        let inner = if !parts.summary.is_empty() { parts.summary } else { xml::text("p", s(&meta["abstract"])) };
        let paragraphs = abstract_paragraphs(&inner);
        Ok((xml, paragraphs))
    }
}
/// The words of a title on one line, whatever its breaks on the page.
fn plain(value: &str) -> String {
    value.replace(['\u{2028}', '\u{fffc}'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}
fn abstract_paragraphs(inner: &str) -> Vec<String> {
    if inner.is_empty() {
        return vec![];
    }
    let raw = format!(
        "<abstract xmlns:mml=\"http://www.w3.org/1998/Math/MathML\" xmlns:xlink=\"http://www.w3.org/1999/xlink\">{inner}</abstract>"
    );
    let Ok(doc) = roxmltree::Document::parse(&raw) else { return vec![] };
    doc.descendants()
        .filter(|n| n.has_tag_name("p"))
        .map(|p| {
            p.descendants()
                .filter(|n| n.is_text())
                .filter_map(|n| n.text())
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|v| !v.is_empty())
        .collect()
}
impl Manuscript<'_> {
    /// Figure files to request from a host, once per resource, in order
    /// of first mention. A reference can precede the figure it names.
    pub fn scholarly_figures(&self) -> Vec<String> {
        let mut ids = Vec::new();
        let mut seen = BTreeSet::new();
        let mut add = |key: &str| {
            let bare = crate::vdt::reference::unprefixed(key).unwrap_or(key);
            if let Some(r) = self.document.resource(key).or_else(|| self.document.resource(bare))
                && matches!(s(&r.metadata()["kind"]), "bitmap" | "svg")
                && seen.insert(r.id().to_owned())
            {
                ids.push(r.id().to_owned());
            }
        };
        for block in self.chapters.iter().flat_map(|ch| ch.blocks()) {
            if let BlockKind::Resource(key) = &block.kind {
                add(self.document.markdown_picture(block).map_or(key.as_ref(), |picture| picture.id()));
            }
            for span in block.text.spans.iter() {
                match &span.role {
                    Inline::Reference(key) => add(key),
                    Inline::Citation(raw) => {
                        let mut keys = crate::citations::keys(raw);
                        if let Some(key) = keys.next()
                            && keys.next().is_none()
                        {
                            add(key);
                        }
                    }
                    _ => {}
                }
            }
        }
        ids
    }

    /// Generate JATS or BITS XML with its companion assets, scholarly
    /// metadata, structured references and profile-specific findings.
    pub fn scholarly(&self, format: Format, options: &ExportOptions) -> Result<Record> {
        self.scholarly_with(format, options, &CancellationToken::new(), |_| {})
    }
    /// Generate an inspectable scholarly record with cancellation and
    /// progress. Use Record::package to choose a delivery archive.
    pub fn scholarly_with(
        &self,
        format: Format,
        options: &ExportOptions,
        cancel: &CancellationToken,
        mut report: impl FnMut(crate::Progress<'_>),
    ) -> Result<Record> {
        let mut job = Job { cancel, report: &mut report, pass: 1 };
        job.send(Stage::Export, 0, Some(3))?;
        let output = self.write_scholarly(format, options, &mut job)?;
        job.send(Stage::Complete, 1, Some(1))?;
        Ok(output)
    }
    pub(in crate::publication) fn write_scholarly(
        &self,
        format: Format,
        options: &ExportOptions,
        job: &mut Job<'_>,
    ) -> Result<Record> {
        self.write_scholarly_with_pictures(format, options, job, None)
    }
    pub(super) fn write_scholarly_with_pictures(
        &self,
        format: Format,
        options: &ExportOptions,
        job: &mut Job<'_>,
        pictures: Option<&super::prepared::Pictures>,
    ) -> Result<Record> {
        job.cancel.check()?;
        let settings = &options.scholarly;
        let doctype = settings.doctype(format)?;
        let bits = format == Format::Bits;
        let fm = source(self, options, bits);
        let (article, mut findings) = article_metadata(&fm);
        if bits {
            findings.retain(|d| d.code != "noArticleMetadata");
        }
        let lang = [
            settings.language.as_deref().unwrap_or_default(),
            options.metadata.language.as_str(),
            s(&article["lang"]),
            s(&self.document.config()["locale"]),
            self.document.locale(),
            "en",
        ]
        .into_iter()
        .find(|lang| !lang.is_empty())
        .unwrap_or("en")
        .to_owned();
        let mut w = Writer::new(self, options, bits, lang, job.cancel, findings)?;
        w.pictures = pictures;
        let items = body_items(self);
        w.plan(&items, &article)?;
        job.send(Stage::Export, 1, Some(3))?;
        let (name, version, inner, metadata, abstract_text) = if bits {
            let (inner, meta) = w.bits_document(&items, &fm, &article)?;
            ("book", settings.bits_version.version(), inner, meta, vec![])
        } else {
            let (inner, summary) = w.article(&items, &article)?;
            ("article", settings.jats_version.version(), inner, article, summary)
        };
        w.guard(inner.len())?;
        let root = tag(
            name,
            &[
                ("article-type", if bits { "" } else { s(&metadata["type"]) }),
                ("dtd-version", version),
                ("xml:lang", &w.lang),
                ("xmlns:mml", "http://www.w3.org/1998/Math/MathML"),
                ("xmlns:xlink", "http://www.w3.org/1999/xlink"),
                ("xmlns:ali", "http://www.niso.org/schemas/ali/1.0/"),
            ],
            inner,
        );
        let xml = xml::document(&doctype, &root, w.asset_budget)?;
        job.send(Stage::Export, 2, Some(3))?;
        w.findings.extend(check(&xml, if bits { Profile::General } else { settings.profile })?);
        w.guard(xml.len())?;
        Ok(Record {
            format,
            xml,
            metadata,
            assets: w.assets,
            asset_ids: w.asset_keys,
            findings: w.findings,
            references: w.citations.works(),
            abstract_text,
        })
    }
}
