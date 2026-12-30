//! Citation Style Language processing over ordered CSL-JSON references.
//!
//! A processor is immutable. It can be shared across editions and threads.
//! The mutable numbering, name disambiguation and note position state belongs
//! to one call. Neither bibliographic data nor style XML can resolve a file.
mod ambiguity;
mod case;
mod catalog;
mod cluster;
mod context;
pub use context::{Context, Occurrence};
mod date;
mod edition;
pub use edition::{Edition, bibliography_title};
mod evaluate;
mod finish;
mod given;
pub(crate) use given::Given;
mod locale;
mod mark;
mod names;
mod number;
mod order;
mod particle;
mod process;
mod rich;
use crate::{CancellationToken, Result, format_numeral};
pub use catalog::{CLDR_LICENSE, locales, notices, pick_locale, styles};
use catalog::{Locale, Node, Style};
pub use rich::{Formatting, Rich, Run, Vertical};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

/// A reference in a citation cluster. Empty strings omit the corresponding
/// element. The default locator label is a page.
#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub struct Cite {
    /// Identifier in the supplied CSL-JSON records.
    pub id: String,
    /// Page number, chapter number or another locator.
    pub locator: String,
    /// CSL locator label, e.g. page, chapter or section.
    pub label: String,
    /// Text before this reference, with optional simple emphasis.
    pub prefix: String,
    /// Text after this reference, with optional simple emphasis.
    pub suffix: String,
    /// Omit the author where it has already been named.
    pub suppress_author: bool,
}
impl Cite {
    /// A citation without a locator or surrounding wording.
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into(), ..Default::default() }
    }
    /// Rich text before the marker, including any Markdown emphasis.
    pub fn prefix_runs(&self) -> Rich {
        Rich::words(&self.prefix)
    }
    /// Rich text following the marker, including any Markdown emphasis.
    pub fn suffix_runs(&self) -> Rich {
        Rich::words(&self.suffix)
    }
    fn label(&self) -> &str {
        if self.label.is_empty() { "page" } else { &self.label }
    }
}
/// A group of citations at one location in the text.
#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub struct Cluster {
    /// References in source order.
    pub items: Vec<Cite>,
    /// Name the author in the running text.
    pub narrative: bool,
    /// Note position, one-based. Zero means no note number.
    pub note_index: usize,
}
/// Options which change rendering, independently of locale and content.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub struct Options {
    /// Override the style's consecutive citation number policy.
    pub collapse_ranges: Option<bool>,
    /// Do not refer back to a note by its number.
    pub unnumbered_notes: bool,
}
/// An entry in a formatted publication bibliography.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    /// Original reference identifier.
    pub id: String,
    /// First field when the style aligns labels separately.
    pub label: Rich,
    /// Formatted entry body.
    pub body: Rich,
    /// Whether this style explicitly opens a new block.
    pub block: bool,
}
impl Entry {
    /// Encode the formatted entry body for the existing CSL HTML API.
    pub fn html(&self) -> String {
        let text = self.body.html();
        if self.block { format!("<div class=\"csl-block\">{text}</div>") } else { text }
    }
}
/// Bibliography content and the style's paragraph layout instructions.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Bibliography {
    /// Ordered, rendered works.
    pub entries: Vec<Entry>,
    /// Indent continuation lines.
    pub hanging_indent: bool,
    /// Align the entries on a separate first field.
    pub label_column: bool,
    /// Empty lines between successive entries.
    pub entry_spacing: usize,
}
/// Formatted results for one edition's references.
#[derive(Clone, Debug, Default)]
pub struct Output {
    /// One citation per input cluster, in the same order.
    pub citations: Vec<Rich>,
    /// The selected bibliography in style order.
    pub bibliography: Bibliography,
    /// Stable mapping from reference identifiers to this edition's sequence.
    pub numbers: BTreeMap<String, usize>,
    /// Unknown keys in order of first use.
    pub unresolved: Vec<String>,
    /// Zero-based clusters where a note referred to a missing first number.
    /// HTML consumers receive the legacy CSL error marker in these clusters.
    pub empty_forms: Vec<usize>,
}

/// A parsed style with reusable locale data. The bundled documents are
/// decompressed lazily. Custom styles are retained only by their owners.
#[derive(Clone)]
pub struct Processor {
    style: Arc<Style>,
    locale: Arc<Locale>,
    /// The main locale of the language, for what a regional one leaves out.
    base: Option<Arc<Locale>>,
    fallback: Arc<Locale>,
    pub(crate) tag: &'static str,
    options: Options,
    /// The marks around a quotation and around one inside it.
    marks: Arc<[String; 4]>,
    /// Those that a reference is written with.
    read: Arc<[String; 4]>,
    /// The language of each layout that names its own.
    layouts: Arc<BTreeMap<String, Processor>>,
}
impl Processor {
    /// Compile a catalog identifier or a complete independent CSL XML style.
    pub fn new(style: &str, locale: &str) -> Result<Self> {
        Self::with_locale(style, locale, None)
    }
    /// Use a caller's CSL locale XML for the selected language. Styles
    /// may still override terms and select other catalog languages.
    pub fn with_locale(style: &str, locale: &str, xml: Option<&str>) -> Result<Self> {
        let style = Style::load(style)?;
        let tag = pick_locale(locale);
        let mut out = Self::with_style(style.clone(), tag, xml)?;
        let areas = ["citation", "bibliography"].into_iter().filter_map(|area| style.root.child(area));
        let mut layouts = BTreeMap::new();
        for tag in areas.flat_map(|area| area.elements("layout")).flat_map(|n| n.get("locale").split_whitespace()) {
            if !layouts.contains_key(tag) {
                let lang = if tag == "en" { "en-US" } else { pick_locale(tag) };
                let mut layout = Self::with_style(style.clone(), lang, xml.filter(|_| lang == out.tag))?;
                layout.read = out.marks.clone();
                layouts.insert(tag.to_owned(), layout);
            }
        }
        out.layouts = Arc::new(layouts);
        Ok(out)
    }
    fn with_style(style: Arc<Style>, tag: &'static str, xml: Option<&str>) -> Result<Self> {
        let mut out = Self {
            style,
            locale: match xml {
                Some(xml) => Locale::from_xml(xml)?,
                None => Locale::load(tag)?,
            },
            base: match tag {
                "pt-BR" => Some(Locale::load("pt-PT")?),
                "zh-TW" => Some(Locale::load("zh-CN")?),
                _ => None,
            },
            fallback: Locale::load("en-US")?,
            tag,
            options: Options::default(),
            marks: Default::default(),
            read: Default::default(),
            layouts: Default::default(),
        };
        out.marks = ["open-quote", "close-quote", "open-inner-quote", "close-inner-quote"]
            .map(|name| out.term(name, "", false).to_owned())
            .into();
        out.read = out.marks.clone();
        Ok(out)
    }
    /// Configure an edition while sharing the same immutable style and locale.
    pub fn with_options(mut self, options: Options) -> Self {
        self.options = options;
        self
    }
    fn quotes(&self) -> [&str; 4] {
        std::array::from_fn(|i| self.marks[i].as_str())
    }
    /// The processor in the language of a layout.
    fn within(&self, layout: &Node) -> &Self {
        layout.get("locale").split_whitespace().next().and_then(|tag| self.layouts.get(tag)).unwrap_or(self)
    }
    /// Resolved locale identifier.
    pub fn locale(&self) -> &'static str {
        self.tag
    }
    /// Whether this style renders citations in notes.
    pub fn is_note(&self) -> bool {
        self.style.note
    }
    /// 1 for a citation that a note style prints outside of the notes. Those
    /// refer back to each other, and the notes to the notes.
    fn outside(&self, note: usize) -> usize {
        usize::from(self.style.note && note == 0)
    }
    /// Whether this style uses numeric markers.
    pub fn is_numeric(&self) -> bool {
        self.style.numeric
    }
    /// Render citations and a bibliography. An explicit selection may
    /// include uncited records and limits which entries are emitted.
    pub fn process(&self, items: &[Value], clusters: &[Cluster], selection: Option<&[String]>) -> Result<Output> {
        self.process_with(items, clusters, selection, &CancellationToken::new())
    }
    /// Format with cooperative cancellation between clusters and works.
    pub fn process_with(
        &self,
        items: &[Value],
        clusters: &[Cluster],
        selection: Option<&[String]>,
        cancel: &CancellationToken,
    ) -> Result<Output> {
        process::render(self, &mark::plain_items(items), &mark::plain_clusters(clusters), selection, cancel)
    }
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("").trim()
}
fn scalar(v: &Value) -> String {
    if v.is_number() { v.to_string() } else { s(v).to_owned() }
}
fn list(v: &Value) -> &[Value] {
    match v {
        Value::Array(a) => a,
        Value::Null => &[],
        _ => std::slice::from_ref(v),
    }
}
/// A field of a work or a person. They have few, so that a look at each one
/// is faster than the hash of its name.
fn field<'a>(v: &'a Value, name: &str) -> &'a Value {
    v.as_object().and_then(|fields| fields.iter().find(|(key, _)| *key == name)).map_or(&Value::Null, |(_, v)| v)
}
fn present(v: &Value) -> bool {
    match v {
        Value::Array(a) => !a.is_empty(),
        Value::String(x) => !x.trim().is_empty(),
        Value::Null | Value::Bool(false) => false,
        _ => true,
    }
}
