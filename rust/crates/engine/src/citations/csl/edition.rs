//! The document's own citation settings, applied once to a sequence of
//! parsed chapters. Output paths borrow this representation.
use super::{Cluster, Context, Entry, Given, Options, Output, Processor, Rich, Vertical, list, names, present, s};
use crate::{BlockId, CancellationToken, Document, Error, ParsedChapter, Result, citations::east};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
mod supplied;

/// A document's citation markers, source addresses and bibliography.
#[derive(Debug)]
pub struct Edition {
    context: Context,
    formatted: Arc<Formatted>,
    address: BTreeMap<(BlockId, usize), usize>,
    /// By resource, field and span, for each chapter that prints the words.
    captions: BTreeMap<(String, String, usize), Vec<(usize, usize)>>,
}

/// All that a style prints of the citations of a book, wherever they are.
#[derive(Debug)]
pub(crate) struct Formatted {
    output: Output,
    numbered: bool,
    note: bool,
    narrative: BTreeMap<usize, String>,
    entry: BTreeMap<String, usize>,
    sections: BTreeMap<usize, Vec<Entry>>,
    title: String,
}
impl Edition {
    /// Resolve configuration, footnote ordering and references from the
    /// selected chapters. The input chapters must belong to this edition.
    pub fn from_chapters<'a>(
        doc: &Document,
        chapters: impl IntoIterator<Item = &'a ParsedChapter>,
        cancel: &CancellationToken,
    ) -> Result<Self> {
        cancel.check()?;
        let ctx = Context::for_document(doc, chapters)?;
        let language = crate::style::text_locale(doc.config(), doc.locale());
        Self::prepare(ctx, &doc.config()["citations"], language, cancel)
    }
    /// The citations of chapters of a longer book, as all of it cites. The
    /// book is formatted once for each of its settings.
    pub(crate) fn of_book<'a>(
        doc: &Document,
        chapters: impl IntoIterator<Item = &'a ParsedChapter>,
        book: &Given,
        cancel: &CancellationToken,
    ) -> Result<Self> {
        cancel.check()?;
        let ctx = Context::of_book(doc, chapters, book)?;
        let config = &doc.config()["citations"];
        let language = crate::style::text_locale(doc.config(), doc.locale());
        let mut kept = book.formatted.lock().unwrap_or_else(|e| e.into_inner());
        let formatted = match &*kept {
            Some((settings, tag, formatted)) if settings == config && tag == language => formatted.clone(),
            _ => {
                let formatted = Arc::new(match &book.supplied {
                    Some(v) => Formatted::supplied(v, &ctx, config, language, cancel)?,
                    None => Formatted::prepare(&ctx, config, language, cancel)?,
                });
                *kept = Some((config.clone(), language.to_owned(), formatted.clone()));
                formatted
            }
        };
        Ok(Self::placed(ctx, formatted))
    }
    /// Format a collected context with the project's citations object.
    pub fn prepare(ctx: Context, config: &Value, language: &str, cancel: &CancellationToken) -> Result<Self> {
        let formatted = Formatted::prepare(&ctx, config, language, cancel)?;
        Ok(Self::placed(ctx, formatted.into()))
    }
    fn placed(context: Context, formatted: Arc<Formatted>) -> Self {
        let mut address = BTreeMap::new();
        let mut captions = BTreeMap::<_, Vec<_>>::new();
        for (i, occurrence) in context.occurrences().iter().enumerate() {
            if occurrence.block == BlockId::ELSEWHERE {
                continue;
            }
            if let Some((id, part)) = &occurrence.caption {
                let words = captions.entry((id.to_string(), part.to_string(), occurrence.span)).or_default();
                words.push((occurrence.block.chapter, i));
            } else {
                address.insert((occurrence.block, occurrence.span), i);
            }
        }
        Self { context, formatted, address, captions }
    }
}
impl Formatted {
    fn prepare(ctx: &Context, config: &Value, language: &str, cancel: &CancellationToken) -> Result<Self> {
        cancel.check()?;
        let bib = &config["bibliography"];
        let style = match s(&config["style"]) {
            "" => "apa",
            "custom" => config["customStyle"]
                .as_str()
                .filter(|v| !v.trim().is_empty())
                .ok_or_else(|| Error::Configuration("missing custom citation style".into()))?,
            other => other,
        };
        let locale = match s(&config["locale"]) {
            "" if language.is_empty()
                || language.eq_ignore_ascii_case("en")
                || language.eq_ignore_ascii_case("en-us") =>
            {
                "en-US"
            }
            "" => language,
            other => other,
        };
        let processor = Processor::new(style, locale)?.with_options(Options {
            collapse_ranges: Some(config["collapseRanges"] != false),
            unnumbered_notes: config["notes"] == "warichu",
        });
        let mut hidden = Vec::new();
        let data = ctx.references();
        let items = if bib["doi"] == "hide" {
            hidden.extend(data.items().iter().cloned());
            for v in &mut hidden {
                if let Some(row) = v.as_object_mut() {
                    row.remove("URL");
                    row.remove("DOI");
                }
            }
            hidden.as_slice()
        } else {
            data.items()
        };
        let ids = ctx.selection(bib["includeUncited"] == true);
        let mut output = processor.process_with(items, ctx.clusters(), Some(&ids), cancel)?;
        let marker = s(&config["marker"]);
        let override_marker = processor.is_numeric() && !processor.is_note() && !matches!(marker, "" | "style");
        let shape = |entries: &mut [Entry]| {
            if bib["groupByLanguage"] == true && !processor.is_numeric() {
                entries.sort_by_key(|e| {
                    !data.get(&e.id).is_some_and(|item| {
                        matches!(super::catalog::language(s(&item["language"])), "zh" | "ja" | "ko")
                            || s(&item["title"]).contains(east)
                    })
                });
            }
            if bib["doi"] == "text" {
                for e in entries {
                    for run in &mut e.body.0 {
                        run.href = None;
                    }
                }
            }
        };
        shape(&mut output.bibliography.entries);
        let mut sections = BTreeMap::new();
        if config["numbering"] == "chapter" && ctx.divided {
            let mut grouped = BTreeMap::<usize, Vec<usize>>::new();
            for (i, addr) in ctx.occurrences().iter().enumerate() {
                grouped.entry(addr.section).or_default().push(i);
            }
            let mut all = vec![];
            let mut seen = BTreeSet::new();
            for (section, indices) in grouped {
                cancel.check()?;
                let group = indices.iter().map(|&i| ctx.clusters()[i].clone()).collect::<Vec<_>>();
                let mut local = processor.process_with(items, &group, None, cancel)?;
                for (&index, rendered) in indices.iter().zip(local.citations) {
                    output.citations[index] = if override_marker {
                        numeric(&processor, &ctx.clusters()[index], ctx, &local.numbers, marker)
                    } else {
                        rendered
                    };
                }
                shape(&mut local.bibliography.entries);
                for e in &local.bibliography.entries {
                    if seen.insert(e.id.clone()) {
                        all.push(e.clone());
                    }
                }
                sections.insert(section, local.bibliography.entries);
            }
            all.extend(output.bibliography.entries.into_iter().filter(|e| !seen.contains(&e.id)));
            output.bibliography.entries = all;
        } else if override_marker {
            for (cluster, value) in ctx.clusters().iter().zip(&mut output.citations) {
                *value = numeric(&processor, cluster, ctx, &output.numbers, marker);
            }
        }
        let mut narrative = BTreeMap::new();
        if processor.is_note() {
            for (i, c) in ctx.clusters().iter().enumerate().filter(|(_, c)| c.narrative) {
                let who = c
                    .items
                    .iter()
                    .filter_map(|cite| data.get(&cite.id))
                    .map(|r| narrative_name(&processor, r))
                    .filter(|n| !n.is_empty())
                    .collect::<Vec<_>>()
                    .join("; ");
                narrative.insert(i, who);
            }
        }
        Ok(Self::finish(output, processor.is_numeric(), processor.is_note(), narrative, sections, bib, language))
    }

    fn finish(
        output: Output,
        numbered: bool,
        note: bool,
        narrative: BTreeMap<usize, String>,
        sections: BTreeMap<usize, Vec<Entry>>,
        bib: &Value,
        language: &str,
    ) -> Self {
        let entry = output.bibliography.entries.iter().enumerate().map(|(i, e)| (e.id.clone(), i)).collect();
        let title = bib["title"].as_str().unwrap_or_else(|| bibliography_title(language)).to_owned();
        Self { output, numbered, note, narrative, entry, sections, title }
    }
}
impl Edition {
    /// Authors that precede an automatic note call in a narrative citation.
    pub fn narrative(&self, ordinal: usize) -> &str {
        self.formatted.narrative.get(&ordinal).map_or("", String::as_str)
    }
    /// Collected works and input positions.
    pub fn context(&self) -> &Context {
        &self.context
    }
    /// Borrow the complete result in reading order.
    pub fn output(&self) -> &Output {
        &self.formatted.output
    }
    /// Whether this edition uses numbered citations.
    pub fn numeric(&self) -> bool {
        self.formatted.numbered
    }
    /// Whether a citation in body text creates a note.
    pub fn notes(&self) -> bool {
        self.formatted.note
    }
    /// Localized, possibly customized bibliography heading.
    pub fn title(&self) -> &str {
        &self.formatted.title
    }
    /// Look up the edition-local ordinal of a citation.
    pub fn index(&self, block: BlockId, span: usize) -> Option<usize> {
        self.address.get(&(block, span)).copied()
    }
    /// Bibliography entry for a known, listed work.
    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.formatted.output.bibliography.entries.get(*self.formatted.entry.get(id)?)
    }
    /// Entries numbered separately in a citation chapter, if enabled.
    pub fn section(&self, number: usize) -> Option<&[Entry]> {
        self.formatted.sections.get(&number).map(Vec::as_slice)
    }
    /// The formatted text of a citation. It is empty where the style says
    /// nothing, such as MLA of a work without its author and with no page.
    /// None if no work is known, so that the author's spelling stays.
    pub(crate) fn printed(&self, index: usize) -> Option<&Rich> {
        let known = |c: &Cluster| c.items.iter().any(|cite| self.context.references().get(&cite.id).is_some());
        self.formatted.output.citations.get(index).filter(|_| self.context.clusters().get(index).is_some_and(known))
    }
    /// Look up the formatted text in the source block. Unresolved citations
    /// return None so the consumer can keep the author's spelling.
    pub fn marker(&self, block: BlockId, span: usize) -> Option<&Rich> {
        self.printed(self.index(block, span)?)
    }
    /// Retrieve a citation in a resource caption or note at its span ordinal.
    pub fn caption(&self, resource: &str, part: &str, span: usize) -> Option<&Rich> {
        let (_, index) = self.captions.get(&(resource.into(), part.into(), span))?.first()?;
        self.printed(*index)
    }
    /// The ordinal of such a citation in the words that a chapter prints, or
    /// in those of the first chapter that prints them.
    pub(crate) fn worded(&self, chapter: usize, resource: &str, part: &str, span: usize) -> Option<usize> {
        let words = self.captions.get(&(resource.into(), part.into(), span))?;
        words.iter().find(|(own, _)| *own == chapter).or(words.first()).map(|&(_, index)| index)
    }
}

/// Bibliography title in a supported document language.
pub fn bibliography_title(tag: &str) -> &'static str {
    let tag = tag.to_lowercase();
    match super::catalog::language(&tag) {
        "es" => "Referencias",
        "pt" => "Referências",
        "fr" => "Références",
        "de" => "Literatur",
        "it" => "Bibliografia",
        "ca" => "Referències",
        "nl" => "Literatuur",
        "zh" if super::pick_locale(&tag) == "zh-TW" => "參考文獻",
        "zh" | "ja" => "参考文献",
        "ko" => "참고 문헌",
        "ar" => "المراجع",
        "el" => "Βιβλιογραφία",
        "sr" if tag.starts_with("sr-latn") || tag.starts_with("sr_latn") => "Literatura",
        "ru" | "bg" | "sr" | "mk" => "Литература",
        "uk" => "Література",
        "be" => "Літаратура",
        "kk" => "Әдебиет",
        "ky" => "Адабият",
        "tt" => "Әдәбият",
        "ba" => "Әҙәбиәт",
        "tg" => "Адабиёт",
        "mn" => "Ном зүй",
        "hi" => "संदर्भ ग्रंथ सूची",
        "bn" => "গ্রন্থপঞ্জি",
        "pa" => "ਪੁਸਤਕ ਸੂਚੀ",
        "gu" => "સંદર્ભ ગ્રંથસૂચિ",
        "ta" => "நூற்பட்டியல்",
        "te" => "గ్రంథసూచి",
        "kn" => "ಗ್ರಂಥಸೂಚಿ",
        "ml" => "ഗ്രന്ഥസൂചി",
        "th" => "บรรณานุกรม",
        "lo" => "ບັນນານຸກົມ",
        "km" => "គន្ថនិទ្ទេស",
        "my" => "ကျမ်းကိုးစာရင်း",
        "pl" | "eu" => "Bibliografia",
        "cs" | "hr" | "sl" => "Literatura",
        "sk" => "Literatúra",
        "hu" => "Irodalom",
        "sv" | "da" | "nb" | "nn" => "Litteratur",
        "fi" => "Lähteet",
        "is" => "Heimildir",
        "et" => "Kirjandus",
        "lt" | "lv" => "Literatūra",
        "ro" | "af" => "Bibliografie",
        "tr" => "Kaynakça",
        "cy" => "Llyfryddiaeth",
        "ga" => "Leabharliosta",
        "gl" => "Bibliografía",
        "la" => "Bibliographia",
        _ => "References",
    }
}

/// The authors before a number, in the letters of the first one and not in
/// the language of the book.
fn narrative_name(p: &Processor, record: &Value) -> String {
    let listed = list(if present(&record["author"]) { &record["author"] } else { &record["editor"] });
    let mut people = listed.iter().filter(|person| !names::truncated(person)).map(names::family);
    let Some(mut name) = people.next() else {
        return String::new();
    };
    let (second, more) = (people.next(), people.next().is_some());
    let japanese = p.tag.starts_with("ja");
    let (and, others) = if name.contains(east) {
        if japanese { (p.term("and", "", false), p.term("et-al", "", false)) } else { ("、", "等") }
    } else if name.contains(|c| matches!(c, '\u{0600}'..='\u{06ff}' | '\u{0750}'..='\u{077f}')) {
        (" و", " وآخرون")
    } else {
        (" & ", " et al.")
    };
    if more || second.as_ref().map_or(0, |_| 1) + 1 < listed.len() {
        name += others;
    } else if let Some(second) = second {
        name += and;
        name += &second;
    }
    name
}
fn locator_word(label: &str, arabic: bool) -> &'static str {
    let (en, ar) = match label {
        "page" => ("p.", "ص"),
        "chapter" => ("chap.", "فصل"),
        "section" => ("§", "§"),
        "figure" => ("fig.", "شكل"),
        "volume" => ("vol.", "مج"),
        "note" => ("n.", "ملاحظة"),
        "line" => ("l.", "سطر"),
        "paragraph" => ("¶", "¶"),
        "column" => ("col.", "عمود"),
        "verse" => ("v.", "بيت"),
        _ => ("", ""),
    };
    if arabic { ar } else { en }
}
fn numeric(p: &Processor, cluster: &Cluster, ctx: &Context, numbers: &BTreeMap<String, usize>, marker: &str) -> Rich {
    let mut out = Rich::default();
    let known = cluster.items.iter().filter(|v| numbers.contains_key(&v.id)).collect::<Vec<_>>();
    let Some(first) = known.first() else {
        return out;
    };
    let arabic = p.tag == "ar";
    let chinese = p.tag.starts_with("zh");
    let comma = if arabic { "،" } else { "," };
    let sep = if marker == "superscript" { comma.to_owned() } else { format!("{comma} ") };
    let mut data = known.iter().map(|v| numbers[&v.id]).collect::<Vec<_>>();
    data.sort_unstable();
    data.dedup();
    let mut parts = vec![];
    let mut start = 0;
    while start < data.len() {
        let mut stop = start;
        if p.options.collapse_ranges != Some(false) {
            while stop + 1 < data.len() && data[stop + 1] == data[stop] + 1 {
                stop += 1;
            }
        }
        if stop - start >= 2 {
            parts.push(format!("{}–{}", data[start], data[stop]));
        } else {
            parts.extend(data[start..=stop].iter().map(usize::to_string));
        }
        start = stop + 1;
    }
    let list = parts.join(&sep);
    let mut loc = String::new();
    if known.len() == 1 && !first.locator.is_empty() {
        let word = if chinese && first.label() == "page" { "" } else { locator_word(first.label(), arabic) };
        if !word.is_empty() {
            loc += word;
            loc.push('\u{a0}');
        }
        loc += &first.locator;
    }
    if cluster.narrative {
        for cite in &known {
            if let Some(record) = ctx.references().get(&cite.id) {
                out.append(Rich::text(narrative_name(p, record)), "; ");
            }
        }
        if !out.is_empty() && !matches!(marker, "superscript" | "corner") {
            out.literal("\u{a0}");
        }
    } else if !first.prefix.is_empty() {
        out = first.prefix_runs();
        if !out.last().is_some_and(|c| c.is_whitespace() || "([{".contains(c)) {
            out.literal(" ");
        }
    }
    match marker {
        "superscript" => {
            let mut up = Rich::text(if loc.is_empty() { list } else { format!("{list}({loc})") });
            up.0[0].format.vertical = Vertical::Superscript;
            out.push(up);
        }
        "corner" => out.literal(&format!("〔{list}〕{loc}")),
        _ => {
            let (left, right) = if marker == "parentheses" { ('(', ')') } else { ('[', ']') };
            let more = if loc.is_empty() { String::new() } else { format!("{comma} {loc}") };
            out.literal(&format!("{left}{list}{more}{right}"));
        }
    }
    if let Some(last) = known.last() {
        super::finish::suffix(p, last, &mut out, super::finish::apart);
        out.resolve(p);
    }
    out
}
