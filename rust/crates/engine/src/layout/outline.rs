//! Counters and destinations are resolved in logical order before line
//! measurement. Page labels are supplied by the previous pass.
mod ends;
mod pictures;
mod reads;
use crate::utf16::Utf16 as _;
pub(crate) use pictures::BodyBlock;
pub(super) use reads::{Changes, lists as lists_book};

use crate::book_context::{Listed, Named};
use crate::math::numbering::{self, Numbering};
use crate::vdt::{ReferenceKind, ReferenceTarget, reference};
use crate::{
    Block, BlockId, BlockKind, Diagnostic, Document, Inline, ParsedChapter, Styles, markup::Text, style::text_locale,
};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub(crate) use crate::format_numeral as number;
fn heading_anchor(title: &str) -> String {
    title
        .to_lowercase()
        .split_whitespace()
        .map(|word| word.chars().filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_')).collect::<String>())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}
/// The words of a title, without the brackets of a book mark.
fn plain_title(title: &Text, styles: &Styles) -> Arc<str> {
    let printed = crate::markup::part::printable(title);
    let brackets = crate::paragraph::titled(&printed, &styles.body);
    crate::markup::part::continuous(&printed.with(&brackets))
}

/// A title in the letters of its heading, as the running heads repeat it.
fn title_as_set(title: &Arc<str>, b: &Block, styles: &Styles) -> Arc<str> {
    let first = |v: &&Value| v["level"] == 1;
    let level = styles.settings["headings"]["levels"].as_array().and_then(|a| a.iter().find(first));
    let named = numbering::heading_style(b, &styles.settings).map(|(_, style)| style);
    let case = |v: &'_ Value| v["textTransform"].as_str().map(str::to_owned);
    if named.and_then(case).or_else(|| level.and_then(case)).as_deref() != Some("uppercase") {
        return title.clone();
    }
    crate::paragraph::capitalized(title).map_or_else(|_| title.clone(), Arc::from)
}

/// Whether a run of a title has its words from another place.
fn cites(s: &crate::markup::Span) -> bool {
    matches!(s.role, Inline::Reference(_) | Inline::Citation(_))
}

#[derive(Clone, PartialEq)]
pub(crate) struct ResourceLabel {
    pub caption: String,
    full: String,
    short: String,
    pub(crate) number: String,
    known: bool,
    #[cfg(feature = "publication")]
    pub(crate) ordinal: u32,
    gap: String,
}
impl ResourceLabel {
    /// A named, unnumbered caption supplies its own punctuation.
    pub(crate) fn separator<'a>(&self, settings: &'a Value) -> &'a str {
        if self.number.is_empty() {
            if self.caption.ends_with(['.', ':', '!', '?', '…', '。', '．', '：', '！', '？']) {
                " "
            } else {
                ". "
            }
        } else {
            settings["labelSeparator"].as_str().unwrap_or(". ")
        }
    }

    /// The words that name it inside another caption.
    pub(super) fn brief(&self) -> String {
        if self.number.is_empty() { self.short.clone() } else { format!("{} {}", self.short, self.number) }
    }

    pub(crate) fn reference(&self, attrs: &crate::markup::Attributes) -> String {
        if let Some(text) = attrs.get("text").filter(|s| !s.is_empty()) {
            return text.clone();
        }
        if !self.known {
            return "?".into();
        }
        let label = match attrs.get("style").map(String::as_str) {
            Some("number") => return self.number.clone(),
            Some("full") => &self.full,
            _ => &self.short,
        };
        let label = reference::letter_case(label, attrs.get("case").map(String::as_str));
        if label.is_empty() {
            return self.number.clone();
        }
        if self.number.is_empty() {
            return label;
        }
        format!("{}{}{}", label, self.gap, self.number)
    }
}

pub(super) fn needs_math_lookup(tex: &str) -> bool {
    tex.contains("\\ref") || tex.contains("\\eqref")
}

pub(super) fn note_label(n: usize, styles: &Styles) -> String {
    let cfg = &styles.settings["footnotes"];
    let format = cfg["numberFormat"].as_str().unwrap_or("decimal");
    let label = if matches!(format, "symbols" | "*") {
        let mut seq: Vec<_> = cfg["symbols"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|s| !s.is_empty())
            .collect();
        if seq.is_empty() {
            seq.extend(["*", "†", "‡", "§", "‖", "¶"]);
        }
        let count = (n - 1) / seq.len() + 1;
        let s = seq[(n - 1) % seq.len()];
        if count.saturating_mul(s.len()) <= 1024 { s.repeat(count) } else { n.to_string() }
    } else {
        let style = crate::parse_number_format(format, &styles.locale).unwrap_or("decimal");
        let printed = styles.numerals.format(n as i64, style);
        if printed.is_empty() { n.to_string() } else { printed }
    };
    match cfg["markerTemplate"].as_str().filter(|v| v.contains("{n}") && v.len() <= 1024) {
        Some(t) => t.replace("{n}", &label),
        None => label,
    }
}

struct ResourceCounters<'a> {
    styles: &'a Styles,
    // The last numbered occurrence of each type carries its own heading context.
    counts: BTreeMap<String, (u32, [u32; 6])>,
}

/// What a book is read with, one block after another.
struct Reader<'a> {
    /// What the text itself makes: tables, images and diagrams in fences.
    made: BTreeMap<&'a str, &'a Block>,
    resources: ResourceCounters<'a>,
    /// References whose destinations are still to be known.
    refs: Vec<(&'a str, &'a BTreeMap<String, String>)>,
    /// Where the book first names each resource that floats.
    cited: BTreeMap<Arc<str>, (BlockId, usize)>,
    /// The notes stand after the text of the chapter.
    gathered: bool,
    groups: Option<pictures::Groups>,
    in_notes: pictures::InNotes,
    next_note: usize,
}

/// The marks of a longer book, with the page of each.
type GivenMarks = (Vec<super::book_index::Mark>, Vec<Option<super::places::Folio>>);

pub(crate) type Labels = BTreeMap<BlockId, Arc<str>>;

#[derive(Default)]
pub(crate) struct Outline {
    pub targets: Arc<reference::Targets>,
    pub numbering: Numbering,
    defaults: Value,
    caption_gap: Arc<str>,
    literal_math: bool,
    through_document: bool,
    pub prefixes: BTreeMap<BlockId, String>,
    /// Numbering at the start of a fence handed to another chapter.
    pub(super) before_fence: BTreeMap<BlockId, ([u32; 6], usize)>,
    /// Prefixes with more than one space together, as written.
    spaced: BTreeMap<BlockId, String>,
    /// Headings whose number stands for the title.
    pub(super) titles: BTreeMap<BlockId, Text>,
    // Read the ordinal before applying any numbering template.
    pub(super) heading_values: BTreeMap<BlockId, u32>,
    pub(super) sections: BTreeMap<BlockId, Arc<crate::HeadingSection>>,
    pub chapters: BTreeMap<BlockId, super::furniture::RunningChapter>,
    /// Those whose title has references, citations or chips.
    citing: Vec<BlockId>,
    pub(super) contents: Vec<super::contents::Target>,
    /// Numbered resources in book order, each after so many headings and parts.
    pub(super) numbered: Vec<(usize, BlockId, Arc<str>)>,
    pub(super) needs: super::places::Needs,
    pub(super) parts: BTreeMap<BlockId, usize>,
    pub(super) fences: super::leaves::Fences,
    pub notes: BTreeMap<(usize, Arc<str>), BlockId>,
    pub note_numbers: BTreeMap<(usize, Arc<str>), String>,
    /// Those of a composition that starts from the numbers of another one,
    /// before it does. A note that no page shows has this number.
    unshown: BTreeMap<(usize, Arc<str>), String>,
    /// The figures and tables that nothing counts: only a note in a column,
    /// a caption or a cell names them.
    uncounted: BTreeMap<Arc<str>, ResourceLabel>,
    /// The notes stand at the end of their chapter.
    pub endnotes: bool,
    pub resources: BTreeMap<Arc<str>, ResourceLabel>,
    pub strip_labels: BTreeMap<BlockId, ResourceLabel>,
    pictures: pictures::Pictures,
    pub explicit: BTreeSet<Arc<str>>,
    // Text block to subsequent declarations and inline reference order.
    pub(super) cited_declarations: BTreeMap<BlockId, Vec<(BlockId, usize)>>,
    /// The marks of all the indexes, in the order of the text.
    pub(super) marks: Vec<super::book_index::Mark>,
    pub(super) indexes: BTreeMap<Arc<str>, super::book_index::Index>,
    pub(super) glossary: Option<Box<super::glossary::Glossary>>,
    /// What the longer book lists and names, for a part of it that is printed.
    pub(super) given: Option<Arc<Listed>>,
    /// The marks of that book, where an index or a glossary prints them.
    given_marks: Option<Box<GivenMarks>>,
    pub dependent: bool,
    pub diagnostics: Vec<Diagnostic>,
    #[cfg(feature = "csl")]
    pub(crate) citations: std::sync::OnceLock<Arc<crate::citations::csl::Edition>>,
    /// The citations of the longer book, for a part of it that is printed.
    #[cfg(feature = "csl")]
    pub(super) cited: Option<Arc<crate::citations::csl::Given>>,
    #[cfg(feature = "csl")]
    pub(super) citation_pages: Option<Box<super::cited::Citations>>,
    #[cfg(feature = "csl")]
    pub(super) needs_citations: bool,
    pub(super) links: super::links::Links,
}
impl Outline {
    /// Whether a part starts here. One inside another part does not count.
    #[cfg(feature = "publication")]
    pub(crate) fn is_part(&self, id: BlockId) -> bool {
        self.parts.contains_key(&id)
    }
    /// Reserve a distinct generated identity after the citation paragraphs.
    fn statement_ordinal(&self, ordinal: usize) -> usize {
        #[cfg(feature = "csl")]
        let ordinal = self.citation_pages.as_ref().map_or(0, |pages| pages.seq) + ordinal;
        ordinal
    }

    pub(super) fn detached_statement(&self, id: BlockId) -> Option<(usize, &numbering::CountedStatement)> {
        let statement = self.numbering.counted(id)?;
        Some((self.statement_ordinal(statement.detached?), statement))
    }

    pub(super) fn closing_statement(&self, id: BlockId) -> Option<(usize, &numbering::EndMark)> {
        let (ordinal, mark) = self.numbering.closing_rows.get(&id)?;
        Some((self.statement_ordinal(*ordinal), mark))
    }

    /// Targets are appended in source order. A logical writer can query
    /// the same decision without walking the contents for each heading.
    #[cfg(feature = "publication")]
    pub(crate) fn listed_heading(&self, id: BlockId) -> bool {
        self.contents.binary_search_by_key(&id, |target| target.id).is_ok_and(|i| self.contents[i].listed)
    }

    #[cfg(feature = "csl")]
    pub fn citations(
        &self,
        doc: &Document,
        chapters: &[Arc<ParsedChapter>],
        cancel: &crate::CancellationToken,
    ) -> crate::Result<&Arc<crate::citations::csl::Edition>> {
        cancel.check()?;
        if let Some(edition) = self.citations.get() {
            return Ok(edition);
        }
        let own = chapters.iter().map(AsRef::as_ref);
        let edition = match &self.cited {
            Some(book) => crate::citations::csl::Edition::of_book(doc, own, book, cancel)?,
            None => crate::citations::csl::Edition::from_chapters(doc, own, cancel)?,
        };
        cancel.check()?;
        Ok(self.citations.get_or_init(|| Arc::new(edition)))
    }
    #[cfg(feature = "publication")]
    pub fn build(doc: &Document, chapters: &[Arc<ParsedChapter>], styles: &Styles) -> Self {
        Self::build_with(doc, chapters, styles, |_| styles, false)
    }

    /// `local` gives the styles of a chapter set in its own. A page that
    /// is `printed` also shows the addresses of its links.
    pub(super) fn build_with<'a>(
        doc: &Document,
        chapters: &[Arc<ParsedChapter>],
        styles: &'a Styles,
        local: impl Fn(usize) -> &'a Styles,
        printed: bool,
    ) -> Self {
        let mut out = Self {
            defaults: styles.settings["crossRefs"].clone(),
            caption_gap: styles.settings["captionStyle"]["labelNumberGap"].as_str().unwrap_or("\u{a0}").into(),
            literal_math: !styles.body.math.enabled,
            endnotes: styles.settings["footnotes"]["placement"] == "chapterEnd",
            ..Default::default()
        };
        let scope = doc.config()["numbering"]["scope"].as_str();
        // An article counts through all of it, though only its first chapter
        // says that it is one.
        let article = |front: &Value| !front["article"].is_null() && front["article"] != false;
        out.through_document = scope == Some("document")
            || scope != Some("chapter") && (styles.start.through || article(&doc.metadata()["front"]));
        let mut aliases = Vec::new();
        let start = &styles.start;
        let mut counters = start.headings.unwrap_or_default();
        out.numbering = Numbering::from_start(start);
        // The decoration of a template can print the counter of any title.
        let templates = styles.settings["pageTemplates"].as_array().is_some_and(|t| !t.is_empty());
        let resources = ResourceCounters {
            styles,
            counts: start.resources.iter().map(|(k, c)| (k.to_string(), (c.value, c.headings))).collect(),
        };
        out.inherit(doc, styles);
        #[cfg(feature = "csl")]
        if printed {
            out.cited = doc.context().and_then(|c| c.cited());
        }
        if let Some(book) = doc.context().filter(|_| printed).and_then(|c| c.outline.clone()) {
            out.numbering.elsewhere = book.counted().collect();
            out.given = Some(book);
        }
        let mut citing = vec![];
        let mut indexes = BTreeMap::<Arc<str>, BlockId>::new();
        let mut glossaries = vec![];
        // What the text itself makes: tables, images and diagrams in fences.
        let made: BTreeMap<&str, &Block> = chapters
            .iter()
            .flat_map(|chapter| chapter.blocks())
            .filter(|b| b.model.as_ref().is_some_and(|m| m["kind"] != "figure"))
            .filter_map(|b| if let BlockKind::Resource(key) = &b.kind { Some((key.as_ref(), b)) } else { None })
            .collect();
        let mut reader = Reader {
            made,
            resources,
            refs: vec![],
            cited: BTreeMap::new(),
            gathered: false,
            groups: None,
            in_notes: pictures::InNotes::default(),
            next_note: start.note.unwrap_or(0) as usize,
        };
        for (c, chapter) in chapters.iter().enumerate() {
            if scope != Some("chapter") && article(&chapter.front.metadata) {
                out.through_document = true;
            }
            let styles = local(c);
            reader.resources.styles = styles;
            out.numbering.advance(c, chapter, styles);
            let notes = &styles.settings["footnotes"];
            let continuous = matches!(notes["numbering"].as_str(), Some("document" | "book"));
            if !continuous {
                reader.next_note = 0
            }
            // The chapter that receives a story has advanced its own
            // counters. An imported fence starts from the sender's values.
            if let Some(entry) = c.checked_sub(1).and_then(|i| doc.context()?.arrivals.get(i)) {
                if let Some(levels) = entry["native"]["headings"].as_array() {
                    for (n, v) in counters.iter_mut().zip(levels) {
                        *n = v.as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or_default();
                    }
                }
                reader.next_note =
                    entry["native"]["note"].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0) as usize;
            }
            reader.gathered = notes["placement"] == "chapterEnd";
            let mut ends = reader.gathered.then(|| ends::Ends::new(chapter));
            let mut part_depth = 0usize;
            let mut outer_part = None;
            reader.groups = None;
            out.fences.chapter(c);
            for (index, b, title_only) in crate::markup::part::outline(chapter, Some(&styles.settings)) {
                if b.footnote.is_some() {
                    reader.note(doc, chapter, index);
                }
                if out.pictures.drop_directive(b) {
                    continue;
                }
                let id = BlockId { chapter: c, index };
                if matches!(&b.kind,BlockKind::Begin(n) if &**n == "composedPage")
                    && doc.context().is_some_and(|b| !b.later.is_empty())
                {
                    out.before_fence.insert(id, (counters, reader.next_note));
                }
                if !title_only
                    && matches!(b.kind, BlockKind::Heading(1))
                    && let Some(ends) = &mut ends
                {
                    out.read_ends(doc, chapter, ends, &mut reader, &counters);
                }
                // A strip id is a resource citation only when a valid
                // type and caption assign a number. It never creates an
                // anonymous text destination or shadows a project image.
                let explicit = b.attrs.get("id").filter(|s| {
                    !title_only
                        && !s.is_empty()
                        && !matches!(&b.kind,BlockKind::Directive(name) if name.as_ref()=="strip")
                });
                if let Some(key) = explicit {
                    // A citation of what the block makes has numbered it.
                    let cited = |name: &str| name == key && !out.explicit.contains(name) && b.model.is_some();
                    let known = matches!(&b.kind, BlockKind::Resource(name) if cited(name));
                    if known {
                        // Its place is set below.
                    } else if out.targets.contains_key(key.as_str()) {
                        out.diagnostics.push(
                            Diagnostic::warning("duplicate-anchor", format!("duplicate anchor {key}"))
                                .at(chapter.range(index).unwrap()),
                        );
                    } else if !matches!(b.kind, BlockKind::Heading(_) | BlockKind::Resource(_))
                        // Neither is a poem, whose stanzas are paragraphs.
                        && !matches!(b.kind, BlockKind::Paragraph)
                        // A listing is a destination by its callouts only.
                        && (!matches!(b.kind, BlockKind::Code(_)) || super::measure::explained::numbers(b).next().is_some())
                    {
                        out.insert_anchor(key, id, b.attrs.get("title").map_or("", String::as_str));
                        for n in super::measure::explained::numbers(b) {
                            // A callout of a listing is a place of its own.
                            let n = n.to_string();
                            out.insert_anchor(&format!("{key}-{n}"), id, &n);
                        }
                    }
                }
                if let Some(key) = &b.footnote {
                    out.notes.entry((c, key.clone())).or_insert(id);
                }
                for a in b.annotations.iter() {
                    if !title_only && a.name.as_ref() == "anchor" {
                        let key = a.attrs.get("id").map_or(a.label.as_ref(), String::as_str);
                        let title = a.attrs.get("title").cloned();
                        out.insert_anchor(key, id, &title.unwrap_or_else(|| super::book_index::words(a, doc.config())));
                    }
                }
                match &b.kind {
                    BlockKind::Begin(name) if &**name == "part" => {
                        if part_depth == 0 {
                            outer_part = Some(id);
                            out.contents.push(super::contents::Target::part(id, b));
                        }
                        part_depth += 1;
                    }
                    kind if super::leaves::Fences::is_fence(kind) => {
                        out.fences.read(id, b, chapter.range(index), styles)
                    }
                    BlockKind::End(name) if &**name == "part" => {
                        part_depth = part_depth.saturating_sub(1);
                        if part_depth == 0
                            && let Some(start) = outer_part.take()
                        {
                            out.parts.insert(start, index);
                        }
                    }
                    BlockKind::Heading(level) => {
                        let k = usize::from(level.saturating_sub(1)).min(5);
                        let counted = numbering::advance_heading(&mut counters, *level, b, &styles.settings);
                        if !title_only && k == 0 && counted && !continuous {
                            reader.next_note = 0;
                        }
                        let levels = &styles.settings["headings"]["levels"];
                        let level_style = levels
                            .as_array()
                            .and_then(|a| a.iter().find(|v| v["level"] == *level))
                            .unwrap_or(&Value::Null);
                        let named = if let Some((index, style)) = numbering::heading_style(b, &styles.settings) {
                            if !title_only {
                                out.section(id, *level, index, style);
                            }
                            style
                        } else {
                            &Value::Null
                        };
                        if counted
                            && (templates
                                || named["advancedDesign"]["enabled"] == true
                                || level_style["advancedDesign"]["enabled"] == true)
                        {
                            out.heading_values.insert(id, counters[k]);
                        }
                        let prop = |key: &str| named[key].as_str().or_else(|| level_style[key].as_str());
                        let mut number: Arc<str> = "".into();
                        if counted && let Some(s) = prop("numberingTemplate").filter(|s| !s.is_empty()) {
                            let n = numbering::render(s, &counters, None, "decimal", styles);
                            number = n.trim().into();
                            if prop("numberPosition") == Some("replace") {
                                let at = b.text.original(0).unwrap_or_default();
                                out.titles.insert(id, Text::counter(&n, at));
                            } else {
                                let prefix = n + prop("numberSeparator").unwrap_or(" ");
                                let set = collapsed(&prefix);
                                if set.len() != prefix.len() {
                                    out.spaced.insert(id, prefix);
                                }
                                out.prefixes.insert(id, set);
                            }
                        }
                        let title = plain_title(out.title(id, b), styles);
                        if k == 0 {
                            if counted && number.is_empty() && named["numberingTemplate"] != "" {
                                number = styles.numerals.format(counters[0].into(), "decimal").into();
                            }
                            if !title_only && named["runningChapter"] != false {
                                // Running heads repeat the title as it is printed.
                                let title_as_read = out.title(id, b);
                                if title_as_read.spans.iter().any(cites) || title_as_read.value.contains('\u{e1a0}') {
                                    citing.push((id, b, styles));
                                }
                                let title = title_as_set(&title, b, styles);
                                out.chapters.insert(
                                    id,
                                    super::furniture::RunningChapter {
                                        title,
                                        number: number.clone(),
                                        attrs: if b.attrs.is_empty() { Arc::default() } else { b.attrs.clone().into() },
                                    },
                                );
                            }
                        }
                        // It is already in the title's place.
                        let number = if out.titles.contains_key(&id) { "".into() } else { number };
                        out.contents.push(super::contents::Target {
                            id,
                            level: *level,
                            number: number.clone(),
                            numbered: counted,
                            listed: super::contents::listed(b, named),
                        });
                        if title_only {
                            continue;
                        }
                        let dest = ReferenceTarget {
                            block: id,
                            kind: ReferenceKind::Heading(*level),
                            label: number.clone(),
                            number,
                            title: title.clone(),
                        };
                        if let Some(key) = explicit {
                            Arc::make_mut(&mut out.targets).entry(key.as_str().into()).or_insert_with(|| dest.clone());
                        }
                        aliases.push(dest);
                    }
                    BlockKind::Resource(key) => {
                        let spec = doc.block_resource(b);
                        // An earlier chapter already queued this float. Leave
                        // its destination at the first citation, as when the
                        // preceding chapters arrive as a continuation.
                        let earlier = reader.cited.get(key).is_some_and(|(at, _)| at.chapter < c)
                            && out.cited_float(doc, key).is_some();
                        if (out.elsewhere(key) || earlier)
                            && spec.as_deref().is_some_and(|v| !super::objects::inline(doc, key, v))
                        {
                            continue;
                        }
                        // Only the first declaration can supersede an earlier
                        // citation. Keep its assigned number in either order.
                        if out.explicit.insert(key.clone())
                            && let Some(dest) = Arc::make_mut(&mut out.targets).get_mut(key)
                            && matches!(dest.kind, ReferenceKind::Resource(_))
                        {
                            if let Some(first) = reader.cited.remove(key.as_ref()) {
                                let (block, n) = first;
                                out.cited_declarations.entry(block).or_default().push((id, n));
                            }
                            dest.block = id;
                        }
                        out.register_resource(id, key, doc, spec.as_deref(), &mut reader.resources, &counters);
                    }
                    BlockKind::Directive(name) if name.as_ref() == "strip" => {
                        if let Some(spec) = chapter.comic(index).and_then(|s| s.strip()) {
                            out.register_strip(id, spec, doc, &mut reader.resources, &counters);
                        }
                    }
                    BlockKind::Directive(name)
                        if matches!(
                            name.as_ref(),
                            "toc" | "index" | "references" | "bibliography" | "terms" | "glossary"
                        ) =>
                    {
                        #[cfg(feature = "csl")]
                        if matches!(name.as_ref(), "references" | "bibliography") {
                            out.needs_citations = true;
                        }
                        out.needs.resources |= name.as_ref() == "toc" && b.attrs.contains_key("of");
                        if name.as_ref() == "index" {
                            out.needs.marks = true;
                            let which = b.attrs.get("index").map_or("", |s| s.trim());
                            indexes.entry(which.into()).or_insert(id);
                        }
                        if name.as_ref() == "glossary" {
                            out.needs.marks = true;
                            glossaries.push(id);
                        }
                        out.dependent = true
                    }
                    _ => (),
                }
                // Words a number replaces are not printed, nor what they cite.
                if out.titles.contains_key(&id) {
                    continue;
                }
                if printed {
                    out.links.read(id, b, styles);
                }
                if let Some(at) = &mut ends {
                    if b.footnote.is_some() {
                        // It is read where it is printed.
                        continue;
                    }
                    at.call(b);
                }
                out.read_spans(doc, chapter, id, &mut reader, &counters);
            }
            if let Some(ends) = &mut ends {
                out.read_ends(doc, chapter, ends, &mut reader, &counters);
            }
        }
        let Reader { mut refs, in_notes, .. } = reader;
        in_notes.finish(&mut out);
        // A caption or a cell can name a figure that the text never names.
        for resource in doc.resources().iter().filter(|r| !r.id().is_empty()) {
            if !out.targets.contains_key(resource.id()) {
                let group = resource.metadata()["typeId"].as_str().unwrap_or("figure");
                out.name_uncounted(doc, (resource.id().into(), group.into()));
            }
        }
        for chapter in chapters.iter().filter(|c| c.labels.is_some() && !out.dependent) {
            let labels = chapter.blocks().filter_map(|b| b.figure.as_ref()).flat_map(|f| f.labels.iter());
            refs.extend(labels.flat_map(|l| l.text.spans.iter()).filter_map(|s| match &s.role {
                Inline::Reference(key) => Some((key.as_ref(), &s.attrs)),
                _ => None,
            }));
        }
        let beside = super::glossary::margin::settings(doc).is_some();
        if out.needs.marks || beside {
            if let Some(book) = out.given.as_deref().filter(|_| out.needs.marks) {
                out.given_marks = Some(Box::new(super::book_index::given(&book.marks)));
            }
            out.read_marks(doc, chapters, indexes);
            if !glossaries.is_empty() || beside {
                out.read_glossary(doc, chapters, &glossaries);
            }
        }
        // Project the numbered destinations into the same index used for
        // anchors, page references, editor navigation and preflight.
        for (key, t) in out.numbering.targets() {
            if out.targets.get(key).is_some_and(|prior| prior.block != t.block && prior.block < t.block) {
                continue;
            }
            let title = out.numbering.statement(t.block).map_or("", |stmt| stmt.note.as_str());
            Arc::make_mut(&mut out.targets).insert(
                key.into(),
                ReferenceTarget {
                    block: t.block,
                    kind: ReferenceKind::Anchor,
                    number: t.number.as_str().into(),
                    title: title.into(),
                    label: t.label.as_str().into(),
                },
            );
        }
        // Title slugs are navigation conveniences. Only destinations
        // explicitly assigned by the author compete for a name. An
        // earlier convenience alias must not shadow a later destination.
        for dest in aliases {
            let key = heading_anchor(&dest.title);
            if !key.is_empty() {
                Arc::make_mut(&mut out.targets).entry(key.into()).or_insert(dest);
            }
        }
        // The references of a title have their numbers now.
        for &(id, b, styles) in &citing {
            out.name_chapter(id, b, styles, &Labels::new());
        }
        out.citing = citing.into_iter().map(|(id, ..)| id).collect();
        out.diagnostics.append(&mut out.fences.warnings);
        // Forward references can name numbered statements or inline tables.
        // Wait for their kinds to be known before scheduling a feedback pass.
        if out.given.is_some() {
            // The book has the folio of all that it lists and names.
            out.needs = Default::default();
            out.dependent = false;
            return out;
        }
        out.dependent = out.dependent
            || refs.into_iter().any(|(key, attrs)| {
                reference::find(&out.targets, key).is_some_and(|dest| dest.needs_folio(attrs, &out.defaults))
            });
        out
    }

    /// Number and place what the words of a block name.
    fn read_spans<'a>(
        &mut self,
        doc: &Document,
        chapter: &'a ParsedChapter,
        id: BlockId,
        reader: &mut Reader<'a>,
        headings: &[u32; 6],
    ) {
        let Some(b) = chapter.block(id.index) else { return };
        let styles = reader.resources.styles;
        for (n, span) in b.text.spans.iter().enumerate() {
            if let Some(key) = self.links.call(id, n).cloned() {
                self.notes.entry((id.chapter, key.clone())).or_insert(id);
                self.note_numbers.entry((id.chapter, key)).or_insert_with(|| {
                    reader.next_note += 1;
                    note_label(reader.next_note, styles)
                });
            }
            match &span.role {
                Inline::Reference(key) => {
                    let raw = key.trim_start_matches('#');
                    // A note in a column counts and places nothing.
                    if b.footnote.is_some()
                        && !reader.gathered
                        && let Some(named) = reader.names(doc, raw)
                    {
                        self.name_uncounted(doc, named);
                        continue;
                    }
                    if let Some(resource) = doc.resource(raw).or_else(|| doc.resource(reference::unprefixed(raw)?)) {
                        let resolved = if resource.id() == key.as_ref() { key.clone() } else { resource.id().into() };
                        let mut destination = id;
                        if self.elsewhere(&resolved) {
                            // The book before this one shows it.
                        } else if !self.explicit.contains(&resolved)
                            && resource.placement(doc, "position") == "paragraph"
                        {
                            // Only a body reference can consume a paragraph placement.
                            if key.starts_with('#') {
                                continue;
                            }
                            // It is counted in a note, and a paragraph can still show it.
                            if b.footnote.is_none() {
                                let Some(site) = self.pictures.add(&resolved, || {
                                    reader
                                        .groups
                                        .get_or_insert_with(|| pictures::Groups::new(chapter))
                                        .anchor(chapter, id.index)
                                }) else {
                                    continue;
                                };
                                if let Some(known) = Arc::make_mut(&mut self.targets).get_mut(&resolved)
                                    && matches!(known.kind, ReferenceKind::Resource(_))
                                {
                                    known.block = site;
                                }
                                destination = site;
                            }
                        } else if !key.starts_with('#') && !self.explicit.contains(&resolved) {
                            reader.cited.entry(resolved.clone()).or_insert((id, n));
                        }
                        self.register_resource(
                            destination,
                            &resolved,
                            doc,
                            Some(&resource.with_figure_words(chapter.figure_words(resource.id()))),
                            &mut reader.resources,
                            headings,
                        );
                    } else if let Some((name, block)) = reader
                        .made
                        .get_key_value(raw)
                        .or_else(|| reader.made.get_key_value(reference::unprefixed(raw)?))
                        && !self.explicit.contains(*name)
                    {
                        // It is numbered where it is first cited.
                        if !key.starts_with('#') {
                            reader.cited.entry(Arc::from(*name)).or_insert((id, n));
                        }
                        let model = doc.block_resource(block);
                        let name = Arc::from(*name);
                        self.register_resource(id, &name, doc, model.as_deref(), &mut reader.resources, headings);
                    }
                    if !self.dependent && self.resource_key(key).is_none() {
                        reader.refs.push((key.as_ref(), &span.attrs));
                    }
                }
                #[cfg(feature = "csl")]
                Inline::Citation(_) => self.needs_citations = true,
                // A note that only another note calls is printed nowhere.
                Inline::Footnote(key) if b.footnote.is_none() => {
                    self.note_numbers.entry((id.chapter, key.clone())).or_insert_with(|| {
                        reader.next_note += 1;
                        note_label(reader.next_note, styles)
                    });
                }
                _ => (),
            }
        }
    }

    fn read_marks(&mut self, doc: &Document, chapters: &[Arc<ParsedChapter>], indexes: BTreeMap<Arc<str>, BlockId>) {
        use super::book_index::{Index, Mark};
        for (c, chapter) in chapters.iter().enumerate() {
            for (index, b) in chapter.blocks().enumerate() {
                let marks = b.annotations.iter().filter(|a| a.name.as_ref() == "index");
                let id = BlockId { chapter: c, index };
                let mut base = None;
                for (number, a) in marks.enumerate() {
                    let base = *base.get_or_insert_with(|| chapter.range(index).unwrap().start.utf16 as i64);
                    let mark = Mark::read((id, number), base, a, doc.config());
                    self.insert_anchor(&mark.target(), id, "");
                    self.marks.push(mark);
                }
            }
        }
        for (name, at) in indexes {
            let index =
                Index::build(self.book_marks(), &name, &doc.config()["index"], text_locale(doc.config(), doc.locale()));
            // They are told where the index is printed.
            let range = chapters[at.chapter].range(at.index);
            self.diagnostics.extend(index.warnings.iter().cloned().map(|d| match range {
                Some(range) => d.at(range),
                None => d,
            }));
            self.indexes.insert(name, index);
        }
    }

    fn read_glossary(&mut self, doc: &Document, chapters: &[Arc<ParsedChapter>], lists: &[BlockId]) {
        use super::glossary::{Glossary, anchor};
        let mut warnings = vec![];
        let glossary = Glossary::build(doc, chapters, self.book_marks(), lists, &mut warnings);
        self.diagnostics.append(&mut warnings);
        for (block, id, head) in glossary.printed() {
            self.insert_anchor(&anchor(id), block, head);
        }
        self.glossary = Some(Box::new(glossary));
    }

    /// The marks that the indexes and the glossaries print.
    fn book_marks(&self) -> &[super::book_index::Mark] {
        self.given_marks.as_ref().map_or(&self.marks, |given| &given.0)
    }

    /// The same with their folios, which are those of `places` where the
    /// document is the whole book.
    pub(super) fn located<'a>(
        &'a self,
        places: &'a super::places::Places,
    ) -> (&'a [super::book_index::Mark], &'a super::book_index::Folios) {
        self.given_marks.as_ref().map_or((&self.marks, &places.marks), |given| (&given.0, &given.1))
    }

    /// Whether anything in the contents of the book is a part.
    pub(super) fn parted(&self) -> bool {
        self.given.as_ref().map_or(!self.parts.is_empty(), |book| book.parted())
    }

    fn insert_anchor(&mut self, key: &str, block: BlockId, title: &str) {
        Arc::make_mut(&mut self.targets).entry(key.into()).or_insert_with(|| ReferenceTarget {
            block,
            kind: ReferenceKind::Anchor,
            title: title.into(),
            number: "".into(),
            label: "".into(),
        });
    }
    // A reference can place a float once, but it never replaces a
    // declared placement block or invents a position for "here".
    pub(crate) fn cited_float<'a>(
        &'a self,
        doc: &'a Document,
        key: &str,
    ) -> Option<(&'a Arc<str>, &'a crate::Resource)> {
        if key.starts_with('#') {
            return None;
        }
        let key = self.resource_key(key)?;
        if self.explicit.contains(key) || self.elsewhere(key) {
            return None;
        }
        let resource = doc.resource(key)?;
        if matches!(resource.placement(doc, "position").as_str(), Some("here" | "paragraph")) {
            return None;
        }
        Some((key, resource))
    }
    /// Whether the pages before this book show a resource.
    pub(crate) fn elsewhere(&self, key: &str) -> bool {
        self.targets.get(key).is_some_and(|t| t.block == BlockId::ELSEWHERE)
    }
    pub(crate) fn resource_key(&self, key: &str) -> Option<&Arc<str>> {
        let (key, d) = reference::find_entry(&self.targets, key)?;
        matches!(d.kind, ReferenceKind::Resource(_)).then_some(key)
    }

    /// The same, also for one that only a note names.
    #[cfg(feature = "publication")]
    pub(crate) fn named_resource(&self, key: &str) -> Option<&Arc<str>> {
        self.resource_key(key).or_else(|| reference::find_entry(&self.uncounted, key).map(|(key, _)| key))
    }

    // Only the two built-in chapter formats follow the publication scope.
    // An authored reset policy or a custom template takes precedence.
    fn continuous_resource(&self, kind: &Value) -> bool {
        self.through_document
            && kind["resetOn"] == "h1"
            && matches!(kind["numberingTemplate"].as_str(), Some("{h1}.{n}" | "{h1}-{n}"))
    }

    fn register_resource(
        &mut self,
        id: BlockId,
        key: &Arc<str>,
        doc: &Document,
        model: Option<&Value>,
        counters: &mut ResourceCounters<'_>,
        headings: &[u32; 6],
    ) {
        if self.resources.contains_key(key) {
            return;
        }
        let Some(resource) = model.or_else(|| doc.resource(key).map(|r| r.metadata())) else { return };
        let group = resource["typeId"].as_str().unwrap_or("figure");
        let kind = if doc.resource(key).is_some()
            || doc.config().get("resourceTypes").is_some()
            || group == "table" && resource["table"].is_object()
        {
            doc.type_for_resource(group).unwrap_or(&Value::Null)
        } else {
            &Value::Null
        };
        let label = self.next_label(group, kind, counters, headings);
        self.numbered.push((self.contents.len(), id, key.clone()));
        self.destination(id, key, group, super::objects::text(&resource["caption"]), label);
    }

    fn destination(&mut self, id: BlockId, key: &Arc<str>, group: &str, title: &str, label: ResourceLabel) {
        Arc::make_mut(&mut self.targets).insert(
            key.clone(),
            ReferenceTarget {
                block: id,
                kind: ReferenceKind::Resource(group.into()),
                title: title.into(),
                number: label.number.as_str().into(),
                label: label.caption.replace('\u{a0}', " ").into(),
            },
        );
        self.resources.insert(key.clone(), label);
    }

    // Strips are counted at the fence. A reference preceding the fence
    // must not move this occurrence ahead of another figure. Unnamed
    // strips take a number but introduce no synthetic reference key.
    fn register_strip(
        &mut self,
        id: BlockId,
        spec: crate::comics::Strip<'_>,
        doc: &Document,
        counters: &mut ResourceCounters<'_>,
        headings: &[u32; 6],
    ) {
        let Some(caption) = spec.caption.map(str::trim).filter(|s| !s.is_empty()) else { return };
        let Some(group) = spec.kind.map(str::trim).filter(|s| !s.is_empty()) else { return };
        let Some(kind) = doc.type_for_resource(group) else { return };
        let key = spec.id.map(str::trim).filter(|s| !s.is_empty());
        if key.is_some_and(|k| doc.resource(k).is_some() || self.resources.contains_key(k)) {
            return;
        }
        let label = self.next_label(group, kind, counters, headings);
        if let Some(key) = key {
            self.destination(id, &Arc::from(key), group, caption, label.clone());
        }
        self.strip_labels.insert(id, label);
    }

    fn next_label(
        &self,
        group: &str,
        kind: &Value,
        counters: &mut ResourceCounters<'_>,
        headings: &[u32; 6],
    ) -> ResourceLabel {
        let styles = counters.styles;
        let through = self.continuous_resource(kind);
        let reset = if through || kind["resetOn"] == "never" {
            0
        } else {
            kind["resetOn"]
                .as_str()
                .and_then(|v| v.strip_prefix('h')?.parse::<usize>().ok())
                .filter(|&n| (1..=headings.len()).contains(&n))
                .unwrap_or(1)
        };
        let (count, previous) = counters.counts.entry(group.to_owned()).or_default();
        if previous[..reset] != headings[..reset] {
            *count = 0;
        }
        *previous = *headings;
        *count += 1;
        let template = if through { "{n}" } else { kind["numberingTemplate"].as_str().unwrap_or("") };
        let format = kind["counterFormat"]
            .as_str()
            .and_then(|s| crate::parse_number_format(s, &styles.locale))
            .unwrap_or("decimal");
        let label = numbering::render(template, headings, Some(*count), format, styles);
        let ordinal = *count;
        self.name_number(kind, label, ordinal)
    }

    /// The figures and tables that the pages before this book show.
    fn inherit(&mut self, doc: &Document, styles: &Styles) {
        for (key, known) in &styles.start.known {
            let kind = doc.type_for_resource(&known.kind).unwrap_or(&Value::Null);
            let label = self.name_number(kind, known.number.to_string(), 0);
            let title = doc.resource(key).map(|r| super::objects::text(&r.metadata()["caption"])).unwrap_or_default();
            self.destination(BlockId::ELSEWHERE, key, &known.kind, title, label);
        }
    }

    /// The label of a number of a resource type.
    #[cfg_attr(not(feature = "publication"), allow(unused_variables))]
    fn name_number(&self, kind: &Value, label: String, ordinal: u32) -> ResourceLabel {
        let full = kind["name"].as_str().unwrap_or_default();
        let short = kind["shortLabel"].as_str().unwrap_or(full);
        let name = kind["captionPrefix"].as_str().unwrap_or_default();
        let gap = kind["captionStyle"]["labelNumberGap"].as_str().unwrap_or(&self.caption_gap);
        let caption = if name.is_empty() {
            String::new()
        } else if label.is_empty() {
            name.trim_end().to_owned()
        } else {
            format!("{name}{gap}{label}")
        };
        ResourceLabel {
            caption,
            full: full.into(),
            short: short.into(),
            number: label,
            known: !kind.is_null(),
            #[cfg(feature = "publication")]
            ordinal,
            gap: gap.into(),
        }
    }

    /// Whether the numbers of the notes start again on some page.
    pub fn counts_by_page(&self, styles: &Styles) -> bool {
        let mode = styles.settings["footnotes"]["numbering"].as_str();
        !self.note_numbers.is_empty() && matches!(mode, Some("page" | "column" | "spread"))
    }

    /// Start from the numbers that the pages of `other` gave to the notes.
    pub fn recall_numbers(&mut self, other: &Self, styles: &Styles) {
        if self.counts_by_page(styles) && self.note_numbers.keys().eq(other.note_numbers.keys()) {
            self.unshown = std::mem::replace(&mut self.note_numbers, other.note_numbers.clone());
            #[cfg(feature = "csl")]
            if let Some(pages) = self.citation_pages.as_mut() {
                pages.refresh(&self.note_numbers);
            }
        }
    }

    /// Whether the notes of these pages, which no spread shares with
    /// others, keep their numbers.
    pub fn keeps_numbers(&self, pages: &[Arc<crate::Page>], styles: &Styles) -> bool {
        let mode = styles.settings["footnotes"]["numbering"].as_str();
        if self.note_numbers.is_empty() || !matches!(mode, Some("page" | "column")) {
            return true;
        }
        pages.iter().all(|page| {
            let mut counts = BTreeMap::<usize, usize>::new();
            page.notes().filter(|f| f.first_line == 0).all(|note| {
                let crate::vdt::Role::Note(id) = &note.role else { return true };
                let n = counts.entry(if mode == Some("page") { 0 } else { note.column }).or_default();
                *n += 1;
                let known = self.note_numbers.get(&(note.block.chapter, id.clone()));
                known.is_none_or(|v| *v == note_label(*n, styles))
            })
        })
    }

    pub fn renumber(&mut self, pages: &[Arc<crate::Page>], styles: &Styles) -> bool {
        if self.note_numbers.is_empty() {
            return false;
        }
        let settings = &styles.settings["footnotes"];
        let Some(mode @ ("page" | "column" | "spread")) = settings["numbering"].as_str() else { return false };
        let mut counts = BTreeMap::<(usize, usize), usize>::new();
        let mut changed = false;
        let mut unshown = self.unshown.clone();
        for page in pages {
            for note in page.notes().filter(|f| f.first_line == 0) {
                let crate::vdt::Role::Note(id) = &note.role else { continue };
                unshown.remove(&(note.block.chapter, id.clone()));
                let key = match mode {
                    "spread" => ((page.index + styles.page.before).div_ceil(2), 0),
                    "page" => (page.index, 0),
                    _ => (page.index, note.column),
                };
                let n = counts.entry(key).or_default();
                *n += 1;
                if let Some(previous) = self.note_numbers.get_mut(&(note.block.chapter, id.clone())) {
                    let value = note_label(*n, styles);
                    if *previous != value {
                        *previous = value;
                        changed = true;
                    }
                }
            }
        }
        for (note, number) in unshown {
            if self.note_numbers.get(&note).is_some_and(|n| *n != number) {
                self.note_numbers.insert(note, number);
                changed = true;
            }
        }
        #[cfg(feature = "csl")]
        if changed && let Some(pages) = self.citation_pages.as_mut() {
            pages.refresh(&self.note_numbers);
        }
        changed
    }

    /// The templates and the usual style of cross-references.
    #[cfg(feature = "publication")]
    pub(crate) fn defaults(&self) -> &Value {
        &self.defaults
    }

    /// What the longer book says of a name. A resource that these chapters
    /// number goes first, and so do the words before a colon.
    pub(super) fn given_name(&self, key: &str) -> Option<&Named> {
        let book = self.given.as_deref()?;
        let exact = self.resources.contains_key(key.trim_start_matches('#'));
        if exact { None } else { book.named(key).map(|(_, named)| named) }
    }

    /// Whether a name leads to no place of the book.
    fn nowhere(&self, key: &str) -> bool {
        match &self.given {
            Some(_) => self.given_name(key).is_none() && self.resource_key(key).is_none(),
            None => reference::find(&self.targets, key).is_none(),
        }
    }

    pub(crate) fn reference_text<'a>(
        &self,
        key: &str,
        attrs: &crate::markup::Attributes,
        folio: impl FnOnce(BlockId) -> Option<&'a str>,
    ) -> Option<String> {
        if let Some(named) = self.given_name(key) {
            return Some(named.target.render(attrs, &self.defaults, named.place.label.as_deref()));
        }
        if self.nowhere(key) {
            return reference::find(&self.uncounted, key).map(|label| label.reference(attrs));
        }
        let (key, dest) = reference::find_entry(&self.targets, key)?;
        if matches!(dest.kind, ReferenceKind::Resource(_))
            && let Some(s) = self.resources.get(key)
        {
            return Some(s.reference(attrs));
        }
        Some(dest.render(attrs, &self.defaults, folio(dest.block)))
    }

    /// Words of a caption, a closing note or a table cell with their
    /// references and formula numbers written out.
    pub(super) fn described(&self, text: Text, labels: &Labels) -> Text {
        let mut changes = BTreeMap::new();
        for (i, (span, words)) in text.runs().enumerate() {
            match &span.role {
                // A citation that nothing resolved prints as written.
                Inline::Citation(raw) if words == "\u{e1a9}" => _ = changes.insert(i, raw.to_string()),
                Inline::Reference(key) => {
                    let own = span.attrs.get("text").filter(|s| !s.is_empty());
                    let label = self.reference_text(key, &span.attrs, |id| labels.get(&id).map(AsRef::as_ref));
                    changes.insert(i, label.or_else(|| own.cloned()).unwrap_or_else(|| "?".to_owned()));
                }
                Inline::Math(tex) if !self.literal_math && needs_math_lookup(tex) => {
                    changes.insert(i, self.numbering.resolve(tex));
                }
                _ => (),
            }
        }
        if changes.is_empty() {
            return text;
        }
        let mut text = text.decorated("", &changes, None, None, None);
        self.keep_labels(&mut text);
        text
    }

    fn name_chapter(&mut self, id: BlockId, b: &Block, styles: &Styles, labels: &Labels) {
        let heading = self.resolved_heading(self.title(id, b), Some(labels));
        let title = plain_title(&crate::markup::part::without_chips(&heading), styles);
        if let Some(chapter) = self.chapters.get_mut(&id) {
            chapter.title = title_as_set(&title, b, styles);
        }
    }

    /// Give the running heads the folios that the titles refer to.
    pub(super) fn name_folios<'a>(
        &mut self,
        chapters: &[Arc<ParsedChapter>],
        local: impl Fn(usize) -> &'a Styles,
        labels: &Labels,
    ) {
        for id in std::mem::take(&mut self.citing) {
            if let Some(b) = chapters.get(id.chapter).and_then(|c| c.block(id.index)) {
                self.name_chapter(id, b, local(id.chapter), labels);
            }
            self.citing.push(id);
        }
    }

    /// Resolve a title's citations and references before deciding which
    /// inline objects its destination can display.
    pub(super) fn resolved_heading<'a>(&self, title: &'a Text, labels: Option<&Labels>) -> Cow<'a, Text> {
        if !title.spans.iter().any(cites) {
            return Cow::Borrowed(title);
        }
        Cow::Owned(self.described(title.clone(), labels.unwrap_or(&Labels::new())))
    }

    /// Only the author's words and the title of a destination divide at
    /// their spaces, and not even these under `crossRefs.breakLabels: false`.
    fn keep_labels(&self, text: &mut Text) {
        let divides = self.defaults["breakLabels"] != false;
        text.keep_labels(|key, attrs, label| {
            let own = || attrs.get("text").is_some_and(|s| !s.is_empty());
            let title = || {
                self.given_name(key)
                    .map(|named| &named.target)
                    .or_else(|| reference::find(&self.targets, key))
                    .is_some_and(|d| !matches!(d.kind, ReferenceKind::Resource(_)) && d.title.as_ref() == label)
            };
            divides && (own() || title())
        });
    }

    /// The words of a heading, or the number that stands for them.
    pub(crate) fn title<'a>(&'a self, id: BlockId, b: &'a Block) -> &'a Text {
        self.titles.get(&id).unwrap_or(&b.text)
    }

    /// The number of a heading and its separator, as the settings write them.
    #[cfg(feature = "publication")]
    pub(crate) fn number(&self, id: BlockId) -> Option<&str> {
        self.spaced.get(&id).or_else(|| self.prefixes.get(&id)).map(String::as_str)
    }

    /// Text of a block as measured in `style`. A heading set as formatted
    /// text keeps every space of its number separator.
    pub(super) fn styled(
        &self,
        id: BlockId,
        b: &Block,
        labels: &Labels,
        style: &crate::ParagraphStyle,
        worker: &mut crate::Composer,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> crate::Result<Text> {
        if let Some(prefix) = self.spaced.get(&id) {
            let text = self.prefixed(id, b, labels, None, Some(prefix), &mut vec![]);
            if !crate::paragraph::plain_words(&text, style) || worker.reads_script(&text.value, style)? {
                return Ok(text);
            }
        }
        Ok(self.printed(id, b, labels, diagnostics))
    }

    pub fn text(
        &self,
        id: BlockId,
        b: &Block,
        labels: &Labels,
        exercises: &crate::exercises::Exercises,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Text {
        self.set(id, b, labels, exercises.blocks.get(&id), diagnostics)
    }
    /// Text of a block without the marks of a digital exercise.
    pub fn printed(&self, id: BlockId, b: &Block, labels: &Labels, diagnostics: &mut Vec<Diagnostic>) -> Text {
        self.set(id, b, labels, None, diagnostics)
    }
    fn set(
        &self,
        id: BlockId,
        b: &Block,
        labels: &Labels,
        local: Option<&crate::exercises::BlockSettings>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Text {
        self.prefixed(id, b, labels, local, None, diagnostics)
    }
    fn prefixed(
        &self,
        id: BlockId,
        b: &Block,
        labels: &Labels,
        local: Option<&crate::exercises::BlockSettings>,
        prefix: Option<&str>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Text {
        if let Some(title) = self.titles.get(&id) {
            return title.clone();
        }
        let prefix = local
            .map(|v| v.prefix.as_str())
            .filter(|p| !p.is_empty())
            .or(prefix)
            .or_else(|| self.prefixes.get(&id).map(String::as_str))
            .unwrap_or("");
        if let Some(replacement) = local.and_then(|v| v.replacement.as_ref()) {
            return b.text.substitute(prefix, replacement);
        }
        let mut changes = local.map_or_else(BTreeMap::new, |v| v.changes.clone());
        for (i, span) in b.text.spans.iter().enumerate() {
            match &span.role {
                Inline::Reference(key) => {
                    let label = self.reference_text(key, &span.attrs, |id| labels.get(&id).map(AsRef::as_ref));
                    if label.is_some() && self.nowhere(key) {
                        let told = format!("only a note names {key}, which is not placed");
                        diagnostics.push(Diagnostic::warning("unresolved-reference", told));
                    }
                    let value = label.unwrap_or_else(|| {
                        diagnostics
                            .push(Diagnostic::warning("unresolved-reference", format!("unresolved reference {key}")));
                        // The author's own words need no number.
                        span.attrs.get("text").filter(|s| !s.is_empty()).cloned().unwrap_or_else(|| "?".to_owned())
                    });
                    changes.insert(i, value);
                }
                Inline::Footnote(key) => {
                    let k = (id.chapter, key.clone());
                    let label = self.note_numbers.get(&k).cloned().unwrap_or_else(|| "?".to_string());
                    if !self.notes.contains_key(&k) {
                        diagnostics.push(Diagnostic::warning("unresolved-note", format!("undefined note {key}")))
                    }
                    changes.insert(i, label);
                }
                Inline::Math(tex) => {
                    if !self.literal_math && needs_math_lookup(tex) {
                        changes.insert(i, self.numbering.resolve(tex));
                    }
                }
                Inline::Citation(c) => {
                    changes.insert(i, c.to_string());
                }
                _ => (),
            }
        }
        let statement = self.numbering.run_ins.get(&id).and_then(|key| self.numbering.counted(*key));
        let end = self.numbering.end_marks.get(&id).map(|mark| (mark, b.length.utf16));
        #[cfg(feature = "csl")]
        let replacements = self.citation_pages.as_ref().and_then(|c| c.changes.get(&id));
        #[cfg(not(feature = "csl"))]
        let replacements = None;
        let after = self.links.after(id, &self.note_numbers);
        let mut text = b.text.annotated(prefix, &changes, statement, end, replacements, after.as_ref());
        self.keep_labels(&mut text);
        if matches!(b.kind, BlockKind::Heading(_)) && prefix.ends_with(['、', '・']) {
            text.label = prefix.utf16_len();
        }
        if matches!(b.kind, BlockKind::Heading(_)) && text.value.contains('\u{2028}') {
            if let std::borrow::Cow::Owned(compact) = crate::markup::part::printable(&text) {
                text = compact;
            }
            text.value = crate::markup::part::continuous(&text.value);
        }
        if self.literal_math && text.spans.iter().any(|s| matches!(s.role, Inline::Math(_))) {
            text.literal_math()
        } else {
            text
        }
    }
    #[cfg(not(feature = "csl"))]
    pub(super) fn note_key<'a>(&'a self, _id: BlockId, _span: usize, role: &'a Inline) -> Option<&'a Arc<str>> {
        if let Inline::Footnote(key) = role { Some(key) } else { None }
    }
}

/// A heading's number is text: a run of white space in it is one space.
/// Wide and no-break spaces stay.
pub(crate) fn collapsed(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        let blank = matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}');
        if !blank {
            out.push(c);
        } else if !space {
            out.push(' ');
        }
        space = blank;
    }
    out
}
