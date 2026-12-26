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
    pub explicit: BTreeSet<String>,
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
            explicit: BTreeSet::new(),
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
            && (s(&article["title"]).is_empty() || i.b.text.value.trim() == s(&article["title"]))
        {
            self.title = Some(i.id);
        }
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
                    let number = self
                        .book
                        .outline
                        .prefixes
                        .get(&i.id)
                        .map_or("", |x| x.trim().trim_end_matches(['.', ':']))
                        .to_owned();
                    self.heads.insert(i.id, Heading { xml_id, title: i.b.text.value.to_string(), number });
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
                    self.explicit.insert(key.to_string());
                }
                BlockKind::Begin(n) if &**n == "callout" && !key.is_empty() => {
                    self.anchors.entry(key.into()).or_insert_with(|| self.ids.fresh(key));
                }
                _ => (),
            }
            for mark in i.b.annotations.iter().filter(|a| &*a.name == "anchor") {
                let key = mark.attrs.get("id").map_or(&*mark.label, String::as_str);
                if !key.is_empty() && !self.heading_keys.contains_key(key) {
                    self.anchors.entry(key.into()).or_insert_with(|| self.ids.fresh(key));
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
