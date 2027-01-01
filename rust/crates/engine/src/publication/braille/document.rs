use super::{
    BLANK, Edition, Grade, MathCode, Settings, nemeth,
    pager::Pager,
    placed::{self, Placed},
    translate::{Translator, Words},
    wrap,
};
use crate::{
    Block, BlockId, BlockKind, CancellationToken, Diagnostic, ExportOptions, Inline, Manuscript, Parser, Result, Stage,
    forms::{Field, Kind, NumberStyle},
    layout::Outline,
    markup::{Attributes, ListKind, Span, Text},
    paragraph::conum::LINES,
    runtime::Job,
    style::{Explain, Glyph, Styles},
    vdt::GeneratedKind,
};
use serde_json::Value;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    sync::Arc,
};

fn metadata(v: &Value, lang: &str) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(_) | Value::Bool(_) => Some(v.to_string()),
        Value::Array(values) => {
            let sep = if matches!(lang.split(['-', '_']).next(), Some("ar" | "fa" | "ur")) { "، " } else { ", " };
            let text =
                values.iter().filter_map(|x| metadata(x, lang)).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(sep);
            if text.is_empty() { None } else { Some(text) }
        }
        _ => None,
    }
}
fn raw(v: &Value) -> &str {
    v.as_str().or_else(|| v["text"].as_str()).unwrap_or_default()
}

impl Manuscript<'_> {
    /// Translate the logical edition once. Both BRF and PEF readers can then
    /// borrow the resulting cells. This operation never measures print text.
    pub fn braille(&self, options: &ExportOptions) -> Result<Edition> {
        self.braille_with(options, &mut Job { cancel: &CancellationToken::new(), report: &mut |_| {}, pass: 1 })
    }
    /// As [Self::braille], using the host's chapter ID for the metadata
    /// of an untitled book. Never print the ID on a title page.
    pub fn braille_with_source_id(&self, options: &ExportOptions, id: &str) -> Result<Edition> {
        let cancel = CancellationToken::new();
        self.translate(options, Some(id), &mut Job { cancel: &cancel, report: &mut |_| {}, pass: 1 })
    }
    pub(in crate::publication) fn braille_with(&self, options: &ExportOptions, job: &mut Job<'_>) -> Result<Edition> {
        self.translate(options, None, job)
    }
    fn translate(&self, options: &ExportOptions, id: Option<&str>, job: &mut Job<'_>) -> Result<Edition> {
        let meta = &options.metadata;
        let document = self.document;
        let cfg = document.config();
        let lang =
            if meta.language.is_empty() { cfg["locale"].as_str().unwrap_or(document.locale()) } else { &meta.language };
        let (settings, diagnostics) = options.braille.resolve(&cfg["braille"], lang);
        let styles = document.resolved_styles()?;
        let printed = self.outline.printing_citations(document, &self.chapters, &styles, job.cancel)?;
        let outline = printed.as_ref().unwrap_or(&self.outline);
        let mut writer = Writer {
            book: self,
            placed: Placed::read(self, outline, &styles, job)?,
            outline,
            styles: &styles,
            numbers: NumberStyle::resolve(&cfg["pdfGeneration"]["forms"], lang),
            settings,
            diagnostics,
            pager: Pager::new(settings, options.max_bytes),
            translator: Translator::new(settings.code),
            warned: BTreeSet::new(),
            formulas: BTreeMap::new(),
            macros: crate::math::Macros::from_settings(&cfg["math"]["macros"]),
            chapter: 0,
            last: Last::Other,
            counters: Vec::new(),
            order: Vec::new(),
            notes: BTreeMap::new(),
        };
        let none = Value::Null;
        let front = self.chapters.first().map_or(&none, |c| &c.front.metadata);
        let title = if !meta.title.is_empty() {
            meta.title.clone()
        } else {
            metadata(&front["title"], lang).unwrap_or_else(|| {
                if options.braille.omit_implicit_title { String::new() } else { document.name().to_owned() }
            })
        };
        if !title.is_empty() {
            writer.centered(&title);
            let author = if meta.creators.is_empty() {
                metadata(&front["author"], lang)
            } else {
                Some(meta.creators.join(", "))
            };
            if let Some(author) = author.filter(|s| !s.is_empty()) {
                writer.pager.push(String::new());
                writer.centered(&author);
            }
            writer.pager.new_page();
        }
        let count = self.chapters.len();
        for (c, chapter) in self.chapters.iter().enumerate() {
            job.send(Stage::Export, c, Some(count))?;
            writer.chapter = c;
            writer.pager.new_page();
            writer.order.clear();
            writer.notes.clear();
            writer.last = Last::Other;
            writer.counters.clear();
            let mut defs = BTreeMap::<Arc<str>, (BlockId, Cow<'_, Text>)>::new();
            for (index, b) in chapter.blocks().enumerate() {
                job.cancel.check()?;
                let id = BlockId { chapter: c, index };
                writer.works(id, true);
                if let Some(key) = &b.footnote {
                    defs.entry(key.clone()).or_insert_with(|| (id, writer.text(id, &b.text)));
                } else {
                    // A note of the style of the citations.
                    for (span, _) in
                        b.text.spans.iter().enumerate().filter(|(_, s)| matches!(s.role, Inline::Citation(_)))
                    {
                        if let Some((_, Some(note))) = writer.outline.cited(id, span)
                            && let GeneratedKind::CitationNote(key) = &note.kind
                        {
                            defs.insert(key.clone(), (id, Cow::Owned(note.text.generated())));
                        }
                    }
                    writer.block(b, id);
                    writer.placed(id);
                }
                writer.works(id, false);
                writer.pager.check()?;
            }
            if !writer.order.is_empty() {
                writer.enter(Last::Other);
                writer.pager.blank();
                writer.pager.push("⠤".repeat(6));
                // References occurring only in another note join the same
                // ordered queue. A cycle never adds a key a second time.
                let mut i = 0;
                while i < writer.order.len() {
                    job.cancel.check()?;
                    if let Some((id, def)) = defs.get(&writer.order[i]) {
                        let text = writer.spans(def, &format!("({}) ", i + 1));
                        writer.pager.block(&text, 1, 3);
                        if chapter.block(id.index).is_some_and(|b| b.footnote.is_some()) {
                            writer.placed(*id);
                        }
                    }
                    i += 1;
                }
            }
        }
        job.send(Stage::Export, count, Some(count))?;
        writer.translator.report(&mut writer.diagnostics);
        let title = if title.is_empty() {
            id.filter(|s| !s.is_empty())
                .map(str::to_owned)
                .or_else(|| document.chapter(0).map(|c| c.file.to_string()))
                .unwrap_or_else(|| "book".into())
        } else {
            title
        };
        Ok(Edition {
            title,
            language: lang.into(),
            pages: writer.pager.finish()?,
            settings,
            diagnostics: writer.diagnostics,
        })
    }
}
/// Whether a text has a chip or the number of a callout.
fn has_chip(text: &Text) -> bool {
    text.spans.iter().any(|s| matches!(&s.role, Inline::Object(kind, _) if matches!(&**kind, "chip" | "conum")))
}
const LABELS: &str = "The labels on a picture are left out of the braille edition";
const NO_MUSIC: &str = "A music score is left out: music braille is not written here";
#[derive(Clone, Copy, PartialEq, Eq)]
enum Last {
    Other,
    Quote,
    List,
}
/// The parentheses of the raised numbers of a citation. Braille sets them on
/// the line, where one would join a number before it. The call of a note is
/// written in the same way.
#[derive(Default)]
struct Raised(Option<(bool, Range<usize>)>);
impl Raised {
    /// What stands before a run of the text, or after the last one.
    fn before(&mut self, run: Option<(&Span, &str)>) -> &'static str {
        // The runs of one citation replace one range of the source.
        let next = run.and_then(|(span, value)| {
            let raised = matches!(&span.role, Inline::Mark(name) if name.as_ref() == "sup");
            let source = span.replacement.clone().filter(|_| raised)?;
            Some((value.starts_with(char::is_numeric), source))
        });
        let open = |v: &Option<(bool, _)>| v.as_ref().is_some_and(|v| v.0);
        if let (Some((_, a)), Some((_, b))) = (&self.0, &next)
            && a == b
        {
            return "";
        }
        let marks = match (open(&self.0), open(&next)) {
            (true, true) => ")(",
            (true, false) => ")",
            (false, true) => "(",
            (false, false) => "",
        };
        self.0 = next;
        marks
    }
}
struct Writer<'a> {
    book: &'a Manuscript<'a>,
    /// The outline of the book, with its citations as the print has them.
    outline: &'a Outline,
    /// The resources that the print places from a reference.
    placed: Placed,
    styles: &'a Styles,
    /// How the value of a number field is shown.
    numbers: NumberStyle,
    chapter: usize,
    settings: Settings,
    pager: Pager,
    translator: Translator<'static>,
    diagnostics: Vec<Diagnostic>,
    warned: BTreeSet<String>,
    formulas: BTreeMap<Arc<str>, Arc<str>>,
    macros: crate::math::Macros,
    order: Vec<Arc<str>>,
    notes: BTreeMap<Arc<str>, usize>,
    counters: Vec<Option<u64>>,
    last: Last,
}
impl<'a> Writer<'a> {
    fn warn(&mut self, code: &'static str, message: String) {
        if self.warned.insert(message.clone()) {
            self.diagnostics.push(Diagnostic::warning(code, message))
        }
    }
    fn enter(&mut self, next: Last) {
        if self.last != next {
            self.pager.blank()
        }
        if next != Last::List {
            self.counters.clear()
        }
        self.last = next;
    }
    fn centered(&mut self, value: &str) {
        let s = self.translator.text(value, self.settings.grade);
        self.pager.lines(self.pager.centered(&s));
    }
    fn formula(&mut self, tex: &Arc<str>) -> Arc<str> {
        if let Some(s) = self.formulas.get(tex) {
            return s.clone();
        }
        let mut math = None;
        if self.settings.math_code == MathCode::Nemeth {
            if let Some(cells) = self.macros.expand(tex).ok().and_then(|tex| nemeth::transcribe(&tex)) {
                let t = self.translator.table;
                math = Some(if t.code == super::Code::Ueb {
                    format!("{}{BLANK}{cells}{BLANK}{}", t.nested("nemeth", "open"), t.nested("nemeth", "close"))
                } else {
                    cells
                });
            } else {
                self.warn("braille.mathFallback",format!("Formulas are written as their TeX where Nemeth could not be written (unsupported expression), e.g. {}",tex.chars().take(60).collect::<String>()));
            }
        }
        let value: Arc<str> = math.unwrap_or_else(|| self.translator.text(tex.trim(), Grade::Uncontracted)).into();
        self.formulas.insert(tex.clone(), value.clone());
        value
    }
    fn reference(&self, key: &str, attrs: &Attributes) -> String {
        if let Some(s) = attrs.get("text").filter(|s| !s.is_empty()) {
            return s.clone();
        }
        let outline = self.outline;
        if let Some(s) = outline.resource_key(key).and_then(|k| outline.resources.get(k)) {
            return s.reference(attrs);
        }
        let label = self.target(key, attrs);
        if !label.contains('\u{e1a0}') {
            return label;
        }
        // The title of a heading stands without its chips, as in print.
        crate::markup::part::without_chips(&Text::plain(&label, 0)).value.trim().to_owned()
    }
    fn target(&self, key: &str, attrs: &Attributes) -> String {
        let outline = self.outline;
        let Some(target) = crate::vdt::reference::find(&outline.targets, key) else {
            // One that only a note at the foot of a column names has a label.
            return outline.reference_text(key, attrs, |_| None).unwrap_or_default();
        };
        // The pages of the print are not those of this edition.
        if target.needs_folio(attrs, outline.defaults()) {
            return if target.title.is_empty() { &target.label } else { &target.title }.to_string();
        }
        outline.reference_text(key, attrs, |_| None).unwrap_or_default()
    }
    /// The text of a block with its citations as they are printed.
    fn text(&self, id: BlockId, text: &'a Text) -> Cow<'a, Text> {
        let mut text = self.outline.with_citations(id, text).map_or(Cow::Borrowed(text), Cow::Owned);
        if self.styles.body.callout_numbers.explain == Explain::Lines && has_chip(&text) {
            crate::layout::cite_lines(text.to_mut(), &self.book.chapters[id.chapter], id.index, self.styles);
        }
        text
    }
    /// What a chip is read as: its words, the number of a callout, or the
    /// description of a field and its value as it is shown. An empty field with
    /// no description is read as its name. The gap of an exercise is none,
    /// since its words are the answer.
    fn chip(&self, span: &Span, kind: &str, words: &str) -> Option<(Option<String>, Text)> {
        if kind == "conum" {
            let look = &self.styles.body.callout_numbers;
            let glyph = if look.explain == Explain::Markers { look.list } else { Glyph::Plain };
            let number = words.trim().parse::<u32>().map_or_else(|_| words.trim().into(), |n| n.to_string());
            let lines = span.attrs.get(LINES).cloned();
            return Some((None, Text::plain(&lines.unwrap_or_else(|| glyph.text(&number)), 0)));
        }
        if kind != "chip" {
            return None;
        }
        let text = Parser::chip(words, self.book.document.config());
        let Some(field) = Field::parse(&span.attrs) else { return Some((None, text)) };
        let value = text.value.trim();
        let told = field.tooltip.as_deref().map(str::trim).filter(|s| !s.is_empty());
        if value.is_empty() {
            return Some((None, Text::plain(told.unwrap_or(&field.name), 0)));
        }
        let shown =
            if field.kind == Kind::Number { Text::plain(&field.display(value, &self.numbers), 0) } else { text };
        Some((told.map(|s| format!("{s}: ")), shown))
    }
    fn spans(&mut self, text: &Text, prefix: &str) -> String {
        let mut words = Words::default();
        if !prefix.is_empty() {
            words.plain(prefix)
        }
        self.append(&mut words, text);
        self.translator.words(&mut words, self.settings.grade)
    }
    /// The number of a note, given at its first call.
    fn call(&mut self, id: &Arc<str>) -> String {
        let number = *self.notes.entry(id.clone()).or_insert_with(|| {
            self.order.push(id.clone());
            self.order.len()
        });
        format!("({number})")
    }
    fn append(&mut self, words: &mut Words, text: &Text) {
        let mut raised = Raised::default();
        for (span, value) in text.runs() {
            let mark = &span.marks;
            words.plain(raised.before(Some((span, value))));
            match &span.role {
                Inline::Math(tex) => words.raw(&self.formula(tex)),
                Inline::Footnote(id) => words.plain(&self.call(id)),
                Inline::Reference(key) => words.text(&self.reference(key, &span.attrs), mark.bold, mark.italic),
                // One that nothing resolves stands as written.
                Inline::Citation(source) => words.text(source, mark.bold, mark.italic),
                Inline::Object(kind, _) if kind.as_ref() == "tab" => words.plain(" "),
                Inline::Object(kind, label) => match self.chip(span, kind, label) {
                    Some((told, own)) => {
                        words.text(told.as_deref().unwrap_or_default(), mark.bold, mark.italic);
                        for (s, value) in own.runs() {
                            words.text(value, mark.bold || s.marks.bold, mark.italic || s.marks.italic);
                        }
                    }
                    None => words.text(value, mark.bold, mark.italic),
                },
                _ => words.text(value, mark.bold, mark.italic),
            }
        }
        words.plain(raised.before(None));
    }
    fn snippet(&mut self, s: &str, prefix: &str) -> String {
        self.spans(&Parser::uncited(s, self.book.document.config()), prefix)
    }
    /// The characters of a poem with its citations as they are printed, its
    /// references, the calls of its notes and the words of its chips.
    fn poem(&mut self, text: &Text) -> String {
        let mut raised = Raised::default();
        let mut out = String::with_capacity(text.value.len());
        for (span, value) in text.runs() {
            out.push_str(raised.before(Some((span, value))));
            match &span.role {
                Inline::Citation(source) => out.push_str(source),
                Inline::Reference(key) => out.push_str(&self.reference(key, &span.attrs)),
                Inline::Footnote(id) => out.push_str(&self.call(id)),
                Inline::Object(kind, label) => match self.chip(span, kind, label) {
                    Some((told, own)) => {
                        out.push_str(told.as_deref().unwrap_or_default());
                        out.push_str(&own.value);
                    }
                    None => out.push_str(value),
                },
                _ => out.push_str(value),
            }
        }
        out.push_str(raised.before(None));
        out
    }
    /// The works listed before a block, or after the last one of a chapter.
    fn works(&mut self, id: BlockId, before: bool) {
        let list = self.outline.works(id, before);
        if !list.is_empty() {
            self.enter(Last::Other);
        }
        for work in list {
            if work.kind == GeneratedKind::BibliographyHeading {
                let title = self.translator.text(&work.text.value, self.settings.grade);
                if !title.is_empty() {
                    self.title_line(&title, 5);
                }
            } else {
                self.enter(Last::List);
                let text = self.spans(&work.text, "");
                self.pager.block(&text, 1, 3);
            }
        }
    }
    /// A title from a cell, with a line of what follows it on its page.
    fn title_line(&mut self, cells: &str, at: usize) {
        let lines = wrap(cells, self.pager.width, at, at, self.settings.code);
        self.pager.keep(lines.len() + 2);
        self.pager.blank();
        self.pager.lines(lines);
    }
    fn block(&mut self, b: &'a Block, id: BlockId) {
        match &b.kind {
            BlockKind::Heading(level) => {
                self.drawn(b);
                let outline = self.outline;
                let prefix = outline.prefixes.get(&id).map_or("", String::as_str);
                let text = self.spans(&self.text(id, outline.title(id, b)), prefix);
                if text.is_empty() {
                    return;
                }
                self.enter(Last::Other);
                if *level == 1 {
                    let lines = self.pager.centered(&text);
                    self.pager.keep(lines.len() + 3);
                    self.pager.blank();
                    self.pager.lines(lines);
                    self.pager.blank();
                } else {
                    self.title_line(&text, if *level == 2 { 5 } else { 7 });
                }
            }
            // The ornament belongs to print. A blank line marks the break.
            BlockKind::Paragraph if crate::markup::section_break::stands(b) => {
                self.enter(Last::Other);
                self.pager.blank();
            }
            BlockKind::Paragraph if b.verse => {
                self.enter(Last::Other);
                self.pager.blank();
                for line in self.poem(&self.text(id, &b.text)).split('\n') {
                    let text = self.translator.text(line, self.settings.grade);
                    if !text.is_empty() {
                        self.pager.block(&text, 1, 3)
                    }
                }
                self.pager.blank();
            }
            BlockKind::Paragraph | BlockKind::Quote => {
                let quote = b.kind == BlockKind::Quote;
                self.enter(if quote { Last::Quote } else { Last::Other });
                let text = self.spans(&self.text(id, &b.text), "");
                self.pager.block(&text, 3, if quote { 3 } else { 1 });
            }
            BlockKind::ListItem(kind, depth, start) => {
                self.enter(Last::List);
                let depth = usize::from((*depth).max(1));
                self.counters.resize(depth, None);
                let grade = self.settings.grade;
                let mark = match kind {
                    ListKind::Ordered => {
                        let slot = &mut self.counters[depth - 1];
                        let n = slot.map_or(u64::from(start.unwrap_or(1)), |n| n + 1);
                        *slot = Some(n);
                        self.translator.text(&format!("{n}."), grade)
                    }
                    ListKind::Task(checked) => self.translator.text(if *checked { "[x]" } else { "[ ]" }, grade),
                    ListKind::Bullet => self.translator.table.value("bullet").to_owned(),
                };
                let body = self.spans(&self.text(id, &b.text), "");
                let indent = 2 * depth - 1;
                self.pager.block(&format!("{mark}{BLANK}{body}"), indent, indent + 2);
            }
            BlockKind::Code(_) => {
                self.enter(Last::Other);
                self.pager.blank();
                for line in b.text.value.split('\n') {
                    let text = self.translator.text(line, Grade::Uncontracted);
                    self.pager.block(&text, 1, 3)
                }
                self.pager.blank();
            }
            BlockKind::Math(tex) => {
                self.enter(Last::Other);
                let cells = self.formula(tex);
                if !cells.is_empty() {
                    self.pager.block(&cells, 5, 7)
                }
            }
            BlockKind::Begin(name) if name.as_ref() == "callout" => {
                self.enter(Last::Other);
                self.pager.blank();
                self.pager.rule('⠶');
                if let Some(s) = b.attrs.get("title") {
                    let text = self.snippet(s, "");
                    self.pager.block(&text, 5, 5);
                }
            }
            BlockKind::End(name) if name.as_ref() == "callout" => {
                self.enter(Last::Other);
                self.pager.rule('⠛');
                self.pager.blank();
            }
            BlockKind::Begin(name) if name.as_ref() == "frame" => {
                if ["title", "label"].iter().any(|key| b.attrs.get(*key).is_some_and(|s| !s.trim().is_empty())) {
                    let words = "The title and the label of a `:::frame` are left out of the braille edition";
                    self.warn("braille.skipped", words.into());
                }
            }
            BlockKind::Begin(name) if name.as_ref() == "composedPage" => self.drawn(b),
            BlockKind::Begin(name) if name.as_ref() == "part" => self.part(b, id),
            BlockKind::Resource(key) => {
                if b.figure.as_ref().is_some_and(|f| !f.labels.is_empty()) {
                    self.warn("braille.skipped", LABELS.into());
                }
                if self.placed.is_repeated(id) {
                    return;
                }
                if let Some(mut resource) = self.book.document.block_resource(b) {
                    // An image of Markdown is described where it stands.
                    let own = b.model.as_deref().filter(|m| m["kind"] == "image").map_or(&Value::Null, |m| &m["alt"]);
                    if own.as_str().is_some_and(|s| !s.is_empty()) && resource["altText"] != *own {
                        resource.to_mut()["altText"] = own.clone();
                    }
                    self.resource(&resource, key);
                }
            }
            BlockKind::Score(_) => self.warn("braille.skipped", NO_MUSIC.into()),
            BlockKind::Directive(name) => match name.as_ref() {
                "space" => {
                    self.enter(Last::Other);
                    self.pager.blank()
                }
                "pagebreak" | "columnbreak" | "numbering" | "terms" | "bank" | "references" | "bibliography" => (),
                _ => self
                    .warn("braille.skipped", format!("The \x60:::{name}\x60 block is left out of the braille edition")),
            },
            _ => (),
        }
    }
    /// The number and the title that the page of a part shows, each on its
    /// line as its design has them. A part inside another has no page.
    fn part(&mut self, b: &Block, id: BlockId) {
        let first = self.book.chapters.first().map(AsRef::as_ref);
        let words = crate::layout::part_words(self.book.document, first, self.styles, b);
        if !self.outline.is_part(id) || crate::layout::part_hidden(self.styles, b) {
            return;
        }
        self.drawn(b);
        let mut lines = vec![];
        for (words, marked) in words {
            let cells =
                if marked { self.snippet(&words, "") } else { self.translator.text(&words, self.settings.grade) };
            lines.extend(self.pager.centered(&cells));
        }
        if lines.is_empty() {
            return;
        }
        self.enter(Last::Other);
        self.pager.keep(lines.len() + 3);
        self.pager.blank();
        self.pager.lines(lines);
        self.pager.blank();
    }
    /// Tell what the design of a heading or a page prints and braille has not.
    fn drawn(&mut self, b: &Block) {
        let (pictures, words) = placed::drawn(self.book, self.styles, b);
        if pictures {
            let words = "The pictures of the design of a page are left out of the braille edition";
            self.warn("braille.skipped", words.into());
        }
        if words {
            let words = "The words that a composed page takes from its attributes are left out of the braille edition";
            self.warn("braille.skipped", words.into());
        }
    }
    /// The resources that the print places from a reference in a block, or in
    /// the box that it closes.
    fn placed(&mut self, id: BlockId) {
        for key in self.placed.after(id).to_vec() {
            if let Some(resource) = self.book.document.resource(&key) {
                self.resource(resource.metadata(), &key);
            }
        }
    }
    fn resource(&mut self, resource: &Value, key: &str) {
        let label = self
            .outline
            .resources
            .get(key)
            .filter(|_| self.outline.targets.get(key).is_some_and(|t| !t.number.is_empty()))
            .map(|r| r.reference(&Attributes::from([("style".into(), "full".into())])))
            .unwrap_or_default();
        let caption =
            [&label, raw(&resource["caption"])].into_iter().filter(|s| !s.is_empty()).collect::<Vec<&str>>().join(": ");
        // Its citations as printed, or as written where nothing resolves them.
        let cited = self.outline.cited_caption(key, raw(&resource["caption"])).map(Cow::Borrowed).or_else(|| {
            let text = raw(&resource["caption"]);
            let text = text.contains('@').then(|| Parser::snippet(text, self.book.document.config()))?;
            text.spans.iter().any(|s| matches!(s.role, Inline::Citation(_))).then_some(Cow::Owned(text))
        });
        let head = if label.is_empty() { String::new() } else { format!("{label}: ") };
        self.enter(Last::Other);
        if resource["kind"] == "table" {
            let caption = match cited {
                Some(text) => self.spans(&text, &head),
                None if caption.is_empty() => String::new(),
                None => self.snippet(&caption, ""),
            };
            let note = self.closing_note(key, resource);
            self.table(&resource["table"]["model"], &caption, &note);
            return;
        }
        let alt = raw(resource.get("altText").unwrap_or(&resource["alt"]));
        let words = [caption.as_str(), alt].into_iter().filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join(". ");
        let note = self.closing_note(key, resource);
        if resource["kind"] == "score" {
            self.warn("braille.skipped", NO_MUSIC.into());
        } else if words.is_empty() {
            let words = format!("The picture \"{key}\" has no caption and no description: braille has no words for it");
            self.warn("braille.skipped", words);
        }
        if words.is_empty() && note.is_empty() {
            return;
        }
        let t = self.translator.table;
        let cells = if words.is_empty() {
            String::new()
        } else if let Some(text) = cited {
            let mut words = Words::default();
            words.plain(&head);
            self.append(&mut words, &text);
            if !alt.trim().is_empty() {
                self.append(&mut words, &Parser::uncited(&format!(". {alt}"), self.book.document.config()));
            }
            self.translator.words(&mut words, self.settings.grade)
        } else {
            self.snippet(&words, "")
        };
        self.pager.blank();
        if !words.is_empty() {
            self.pager.block(&format!("{}{cells}{}", t.value("noteOpen"), t.value("noteClose")), 7, 5);
        }
        if !note.is_empty() {
            self.pager.block(&note, 7, 5);
        }
        self.pager.blank();
    }
    /// The note printed under a figure or a table. It follows the caption, so
    /// the listed rows of a table do not come between them.
    fn closing_note(&mut self, key: &str, resource: &Value) -> String {
        let note = raw(&resource["note"]);
        if note.trim().is_empty() {
            return String::new();
        }
        let text = self.outline.cited_note(key, note).map(Cow::Borrowed);
        let text = text.unwrap_or_else(|| Cow::Owned(Parser::snippet(note, self.book.document.config())));
        self.spans(&text, "")
    }
    /// The heading of a column before each of its cells: as it is written, or
    /// read when it holds a chip, whose words it then has.
    fn column_head(&mut self, words: &mut Words, head: &str) {
        let head = head.split_whitespace().collect::<Vec<_>>().join(" ");
        let read = [":chip[", ":conum["].iter().any(|m| head.contains(m));
        let read = read.then(|| Parser::uncited(&head, self.book.document.config())).filter(has_chip);
        match read {
            Some(text) => self.append(words, &text),
            None => words.plain(&head),
        }
        words.plain(": ");
    }
    fn table(&mut self, model: &Value, caption: &str, note: &str) {
        let Some(rows) = model["rows"].as_array() else { return };
        let default = usize::from(
            rows.first().and_then(Value::as_array).is_some_and(|r| r.iter().all(|c| c["isHeader"] == true)),
        );
        let n = model["headerRowCount"].as_u64().map_or(default, |n| n.min(rows.len() as u64) as usize);
        let heads = n.checked_sub(1).and_then(|n| rows.get(n)).and_then(Value::as_array);
        let shown = |c: &Value| c["hiddenBy"].is_null() || c["hiddenBy"] == false;
        let pictured = |c: &Value| {
            let picture = c["image"]["resourceId"].as_str().and_then(|key| self.book.document.resource(key));
            shown(c) && picture.is_some_and(|r| !raw(&r.metadata()["altText"]).trim().is_empty())
        };
        if rows.iter().filter_map(Value::as_array).flatten().any(pictured) {
            let words = "The pictures in the cells of a table are left out of the braille edition";
            self.warn("braille.skipped", words.into());
        }
        self.pager.blank();
        if !caption.is_empty() {
            self.pager.block(caption, 5, 5);
        }
        if !note.is_empty() {
            self.pager.block(note, 7, 5);
        }
        for row in rows.iter().skip(n).filter_map(Value::as_array) {
            for (i, c) in row.iter().filter(|c| shown(c)).enumerate() {
                let head = if i == 0 { None } else { heads.and_then(|h| h.get(i)) }.map_or("", |h| raw(&h["content"]));
                let mut words = Words::default();
                if !head.is_empty() {
                    self.column_head(&mut words, head);
                }
                self.append(&mut words, &Parser::uncited(raw(&c["content"]), self.book.document.config()));
                let text = self.translator.words(&mut words, self.settings.grade);
                if i == 0 || !text.is_empty() {
                    self.pager.block(&text, if i == 0 { 1 } else { 3 }, 5)
                }
            }
        }
        self.pager.blank();
    }
}
