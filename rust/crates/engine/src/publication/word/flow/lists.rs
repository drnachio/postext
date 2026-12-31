//! The lists that a book makes of itself: its contents, its indexes, the
//! works it cites and the terms it defines. Word can make the first two
//! again, so they are fields whose result is what the book lists.
use super::super::columns;
use super::{Block, BlockId, Fragment, Piece, Result, Story, Writer, twips};
use crate::{
    Inline, ParagraphStyle, SourceRange,
    layout::Listing,
    markup::Text,
    publication::word::{
        Xml,
        inline::{page_field, properties, text_run},
        objects::{Object, arranged},
        styles,
    },
    vdt::GeneratedKind,
};
use std::{collections::BTreeMap, fmt::Write};

const CLOSE: &str = "</w:sdtContent></w:sdt>";
const END: &str = r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#;

/// What Word is told of a paragraph.
struct Line {
    style: String,
    props: String,
    runs: String,
}

/// A field that Word can bring up to date, unless that would lose entries.
struct Field {
    code: String,
    locked: bool,
}

/// A style of a list: its properties, and the XML that defines it.
type Look = (String, String, String);
/// The styles of the lists by their identifiers.
pub(crate) type Catalog = BTreeMap<String, Look>;

fn hex(c: crate::Color) -> String {
    format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

fn range(chapter: usize, units: std::ops::Range<usize>) -> SourceRange {
    let at = |utf16| crate::Offset { utf16, ..Default::default() };
    SourceRange { chapter, start: at(units.start), end: at(units.end) }
}

fn quoted(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// A term as an entry field has it, where a colon starts a subentry.
fn term(s: &str) -> String {
    let plain = crate::Parser::term(s, &serde_json::Value::Null).value;
    quoted(&plain).replace(':', "\\:")
}

impl Writer<'_> {
    /// Reads the contents of the book, and names the headings they lead to.
    pub(super) fn plan_contents(
        &mut self,
        source: &super::Manuscript<'_>,
        cancel: &crate::CancellationToken,
    ) -> Result<BTreeMap<BlockId, String>> {
        let mut names = BTreeMap::new();
        for (c, chapter) in source.chapters.iter().enumerate() {
            for (index, b) in chapter.blocks().enumerate() {
                if !matches!(&b.kind, crate::BlockKind::Directive(name) if name.as_ref() == "toc") {
                    continue;
                }
                let id = BlockId { chapter: c, index };
                let from = (source.document, &source.chapters[..], &*self.styles);
                let Some(listing) = source.outline.listing(from, id, cancel)? else { continue };
                for row in listing.rows.iter().filter(|r| r.entry.level > 0 && r.entry.resource.is_none()) {
                    let at = row.entry.target;
                    names.entry(at).or_insert_with(|| {
                        let name = format!("_Toc{}_{}", at.chapter, at.index);
                        self.bookmarks.insert(name.to_ascii_lowercase());
                        name
                    });
                }
                self.contents.insert(id, listing);
            }
        }
        self.headings.clone_from(&names);
        Ok(names)
    }

    /// The measure of the text where the story stands, in twips.
    pub(super) fn measure(&self, s: &Story<'_>) -> i64 {
        if let Some(inner) = s.inner() {
            return inner;
        }
        if self.plain {
            return 11906 - 2 * 1417;
        }
        let sheet = self.sheet(s);
        let page = &sheet.page;
        twips(columns::measure(page), page.dpi)
    }

    /// Authored tabs take their positions from this column, including
    /// inside a callout, a list or a narrower section of the book.
    pub(super) fn body_tabs(&self, out: &mut String, s: &Story<'_>, block: &Block) -> Result<()> {
        use crate::{TabAlign, TabPosition};
        if !block.text.value.contains('\t') {
            return Ok(());
        }
        let styles = self.tone();
        let base = s
            .named()
            .map(|n| &n.paragraph)
            .or_else(|| s.boxes.last().map(|o| &o.design.paragraph))
            .unwrap_or(&styles.body);
        let style = styles.of_in(block, base);
        let Some(tabs) = &style.tabs else { return Ok(()) };
        let width = self.measure(s);
        let mut open = false;
        for stop in tabs.stops.iter() {
            let at = match stop.position {
                TabPosition::End => width,
                TabPosition::Length(len) => twips(len.pixels(style.text.size), style.dpi),
                TabPosition::Percent(percent) => (width as f64 * percent / 100.).round() as i64,
            }
            .min(width);
            if at <= 0 {
                continue;
            }
            if !open {
                out.push_str("<w:tabs>");
                open = true;
            }
            let align = match stop.align {
                TabAlign::Start => "left",
                TabAlign::Center => "center",
                TabAlign::End | TabAlign::Decimal => "right",
            };
            write!(out, r#"<w:tab w:val="{align}" w:pos="{at}"/>"#)?;
        }
        if open {
            out.push_str("</w:tabs>");
        }
        Ok(())
    }

    /// The type of a paragraph of a list. The style of that name is made of
    /// the first one, and the others say what they have of their own.
    pub(super) fn listed(&mut self, id: &str, name: &str, p: String, r: String) -> Result<(String, String)> {
        if let Some((known, face, _)) = self.lists.get(id) {
            return Ok((if *known == p { String::new() } else { p }, if *face == r { String::new() } else { r }));
        }
        let mut xml = String::new();
        styles::style(&mut xml, id, name, false, &p, &r)?;
        self.lists.insert(id.into(), (p, r, xml));
        Ok(Default::default())
    }

    pub(super) fn face(&self, style: &ParagraphStyle) -> Result<String> {
        if self.plain {
            return Ok(String::new());
        }
        self.soft_face(&style.text, style.uppercase, style.small_caps)
    }

    /// The space around a paragraph and its indents. `first` is where the
    /// first line begins and `left` where the others do.
    pub(super) fn setting(&self, style: &ParagraphStyle, (first, left): (i64, i64)) -> String {
        let t = |px| twips(px, style.dpi);
        let space = if self.plain {
            r#"<w:spacing w:before="0" w:after="60"/>"#.to_owned()
        } else {
            format!(
                r#"<w:spacing w:before="{}" w:after="{}" w:line="{}" w:lineRule="atLeast"/>"#,
                t(style.before).max(0),
                t(style.after).max(0),
                t(style.text.leading).max(20)
            )
        };
        let (side, by) = if first < left { ("hanging", left - first) } else { ("firstLine", first - left) };
        format!(r#"{space}<w:ind w:left="{left}" w:{side}="{by}"/><w:jc w:val="left"/>"#)
    }

    /// The runs of a generated text. `base` is what the paragraph says of its
    /// characters apart from its style.
    pub(in crate::publication::word) fn words(
        &mut self,
        s: &Story<'_>,
        text: &Text,
        base: &str,
        links: bool,
    ) -> Result<(String, Fragment)> {
        let mut xml = String::new();
        let mut log = Fragment::default();
        let own = self.styles.body.clone();
        for (span, part) in text.runs() {
            let object;
            let mut ink = String::new();
            let mut style = "";
            let part = match &span.role {
                Inline::Mark(name) if name.as_ref() == "label-lead" => continue,
                Inline::Mark(name) if name.as_ref() == "label-gap" => "\t",
                Inline::Footnote(_) => continue,
                Inline::Reference(key) => {
                    let label = s.source.outline.reference_text(key, &span.attrs, |_| None);
                    object = Object { text: label.unwrap_or_else(|| part.into()), ..Object::default() };
                    &object.text
                }
                Inline::Object(kind, value) => {
                    object = self.object(kind, value, span, &own)?;
                    ink.clone_from(&object.props);
                    style = &object.style;
                    &object.text
                }
                _ => part,
            };
            let part = part.replace('\u{2028}', " ");
            if part.is_empty() {
                continue;
            }
            let from = log.units;
            log.text.push_str(&part);
            part.encode_utf16().for_each(|_| log.unit(None));
            let href = span.hyperlink().filter(|href| links && !href.starts_with('#'));
            let link = href.and_then(|href| self.link(href, false, false));
            // Emphasis in a bibliography title comes from the citation
            // processor. Keep italics without borrowing the book's accent color.
            let neutral = self.plain || base == super::super::inline::CITATION;
            let (props, flags) = properties(span, style, neutral, &own.text);
            log.format(from, &flags, None);
            if let Inline::Math(tex) = &span.role
                && let Ok(eq) = super::super::math::inline(
                    &s.source.outline.numbering.resolve_if_needed(tex),
                    &self.styles.body.math.macros,
                    self.equation_size(),
                )
            {
                xml.push_str(&eq);
                continue;
            }
            let props = if base.is_empty() && ink.is_empty() { props } else { arranged(base, &(props + &ink)) };
            xml.push_str(link.as_deref().unwrap_or_default());
            text_run(&mut xml, &part, &props)?;
            if link.is_some() {
                xml.push_str("</w:hyperlink>");
            }
        }
        Ok((xml, log))
    }

    fn field(&mut self, (tag, name): (&str, &str), field: &Field, mut lines: Vec<Line>, empty: &str) -> Result<()> {
        if lines.is_empty() {
            lines.push(Line { style: empty.into(), props: String::new(), runs: String::new() });
        }
        self.named_control(tag, name)?;
        let last = lines.len() - 1;
        for (i, line) in lines.iter().enumerate() {
            write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{}"/>{}</w:pPr>"#, line.style, line.props)?;
            if i == 0 {
                let lock = if field.locked { r#" w:fldLock="true""# } else { "" };
                write!(
                    self.body,
                    r#"<w:r><w:fldChar w:fldCharType="begin"{lock}/></w:r><w:r><w:instrText xml:space="preserve"> {} </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
                    Xml(&field.code)
                )?;
            }
            self.body.push_str(&line.runs);
            if i == last {
                self.body.push_str(END);
            }
            self.body.push_str("</w:p>");
        }
        self.body.push_str(CLOSE);
        Ok(())
    }

    /// `:::toc` as a field with the headings, or the figures, of the book.
    pub(super) fn contents(&mut self, s: &mut Story<'_>, id: BlockId) -> Result<()> {
        let Some(listing) = self.contents.remove(&id) else { return Ok(()) };
        self.band(s, id, Piece::Flow(false))?;
        s.last_list = None;
        let end = self.measure(s);
        let leader = if listing.leader { r#" w:leader="dot""# } else { "" };
        let edge = format!(r#"<w:tab w:val="right"{leader} w:pos="{end}"/>"#);
        let folio = self.face(&listing.folio)?;
        let empty = if listing.types.is_empty() { "TOC1" } else { "TableofFigures" };
        let mut lines = vec![];
        let mut counted = true;
        // A TOC style also formats new entries when Word regenerates
        // the field. Prefer the regular level to an unnumbered preface.
        // On mixed levels only the numbered rows have a hanging indent.
        let mut levels = BTreeMap::new();
        if !self.plain && listing.types.is_empty() {
            for row in &listing.rows {
                let (regular, intro) = levels.entry(row.entry.level).or_insert((None, false));
                if row.entry.numbered && !row.entry.number.is_empty() {
                    regular.get_or_insert(row);
                } else {
                    *intro = true;
                }
            }
        }
        for row in &listing.rows {
            s.cancel.check()?;
            let t = |px| twips(px, row.style.dpi);
            let entry = &row.entry;
            if entry.level == 0 {
                lines.push(self.contents_part(s, row.mark, &row.title, &row.style)?);
                continue;
            }
            let numbered = entry.numbered && !entry.number.is_empty();
            let (tabs, first, left);
            if self.plain {
                first = i64::from(entry.level - 1) * 240;
                left = first;
                tabs = format!("<w:tabs>{edge}</w:tabs>");
            } else if numbered {
                let column = t(row.indent) + t(row.width);
                first = t(row.indent);
                left = column + t(row.gap);
                tabs = format!(
                    r#"<w:tabs><w:tab w:val="right" w:pos="{column}"/><w:tab w:val="left" w:pos="{left}"/>{edge}</w:tabs>"#
                );
            } else {
                first = t(row.indent);
                left = first;
                tabs = format!("<w:tabs>{edge}</w:tabs>");
            }
            let (style, name) = if listing.types.is_empty() {
                (format!("TOC{}", entry.level), format!("toc {}", entry.level))
            } else {
                ("TableofFigures".into(), "table of figures".into())
            };
            let mut set = row.style.clone();
            let second = entry.subtitle.as_deref().filter(|s| !s.is_empty());
            if second.is_some() {
                set.after = 0.;
            }
            let mut face = self.face(&row.style)?;
            // The style has the space of an entry without a second line.
            if let Some((Some(regular), true)) = levels.get(&entry.level) {
                let at = twips(regular.indent, regular.style.dpi);
                let base = self.face(&regular.style)?;
                let props = format!("<w:tabs>{edge}</w:tabs>{}", self.setting(&regular.style, (at, at)));
                if face != base {
                    face = self.formatted_face(&row.style.text, row.style.uppercase, row.style.small_caps)?;
                }
                self.listed(&style, &name, props, base)?;
            } else {
                let props = format!("{tabs}{}", self.setting(&row.style, (first, left)));
                self.listed(&style, &name, props, face.clone())?;
            }
            let props = format!("{tabs}{}", self.setting(&set, (first, left)));
            let (props, face) = self.listed(&style, &name, props, face)?;
            let mut runs = String::new();
            if numbered && self.plain {
                text_run(&mut runs, &format!("{} ", entry.number), "")?;
            } else if numbered {
                let marker = self.face(&row.marker)?;
                text_run(&mut runs, "\t", "")?;
                text_run(&mut runs, &entry.number, &marker)?;
                text_run(&mut runs, "\t", "")?;
            }
            runs.push_str(&self.words(s, &row.title, &face, false)?.0);
            let target = match &entry.resource {
                Some(key) => {
                    let label = s.source.outline.resources.get(key);
                    counted &= label.is_some_and(|l| l.number == l.ordinal.to_string());
                    self.anchors.get(key.as_ref()).cloned()
                }
                None => self.headings.get(&entry.target).cloned(),
            };
            if let Some(target) = target {
                text_run(&mut runs, "\t", &folio)?;
                page_field(&mut runs, &target, &folio)?;
                runs = format!(r#"<w:hyperlink w:anchor="{}" w:history="1">{runs}</w:hyperlink>"#, Xml(&target));
            }
            lines.push(Line { style, props, runs });
            if let Some(words) = second {
                let mut set = listing.subtitle.clone();
                set.before = 0.;
                set.after = row.style.after;
                set.text.leading = row.style.text.leading;
                let at = left + twips(listing.inset, set.dpi);
                let face = self.face(&set)?;
                let props = self.setting(&set, (at, at));
                let style = "PostextTOCsubtitle";
                let (props, face) = self.listed(style, "Postext TOC subtitle", props, face)?;
                let mut runs = String::new();
                text_run(&mut runs, words, &face)?;
                lines.push(Line { style: style.into(), props, runs });
            }
        }
        let field = instruction(&listing, counted);
        if lines.is_empty() {
            let set = self.styles.body.clone();
            self.listed(
                empty,
                if empty == "TOC1" { "toc 1" } else { "table of figures" },
                String::new(),
                self.face(&set)?,
            )?;
        }
        self.field(("ptx:toc", "Table of contents"), &field, lines, empty)?;
        s.section.close(true);
        Ok(())
    }

    fn contents_part(
        &mut self,
        s: &Story<'_>,
        mark: Option<crate::Color>,
        title: &Text,
        look: &ParagraphStyle,
    ) -> Result<Line> {
        let mut set = look.clone();
        // The space of the row is that around its design.
        set.text.leading = look.text.size * 1.2;
        let props = format!("<w:keepNext/><w:keepLines/>{}", self.setting(&set, (0, 0)));
        let face = if self.plain {
            "<w:b/><w:bCs/>".into()
        } else {
            self.face(&ParagraphStyle { text: self.shown(&look.text), ..look.clone() })?
        };
        let style = "PostextTOCpart";
        let (props, face) = self.listed(style, "Postext TOC part", props, face)?;
        let mut runs = String::new();
        let pale = |c: crate::Color| 1.05 / (crate::quality::luminance(c) + 0.05) < 2.;
        if let Some(c) = mark.filter(|&c| !self.plain && !pale(c)) {
            text_run(&mut runs, "\u{25a0}\u{2002}", &format!(r#"<w:color w:val="{}"/>"#, hex(c)))?;
        }
        runs.push_str(&self.words(s, title, &face, false)?.0);
        Ok(Line { style: style.into(), props, runs })
    }

    /// `:::index` as a field with the entries of the book.
    pub(super) fn index(&mut self, s: &mut Story<'_>, id: BlockId, b: &Block) -> Result<()> {
        self.band(s, id, Piece::Flow(false))?;
        s.last_list = None;
        let styles = self.styles.clone();
        let cfg = &styles.settings["index"];
        let look = crate::layout::IndexLook::new(cfg, &styles, &styles.body)?;
        let t = |px| twips(px, styles.page.dpi);
        let mut lines = vec![];
        let mut heads = false;
        for row in s.source.outline.index_rows(s.source.document, b) {
            s.cancel.check()?;
            let parted = row.opens && !lines.is_empty();
            // Word heads no entry that starts with a digit or a sign.
            let lettered = row.text.value.trim_start().chars().next().is_some_and(char::is_alphabetic);
            if let Some(head) = row.head.as_ref().filter(|_| lettered) {
                heads = true;
                let mut set = look.head.clone();
                (set.before, set.after) = (look.before.0, 0.);
                let props = format!("<w:keepNext/>{}", self.setting(&set, (0, 0)));
                let face = if self.plain { "<w:b/><w:bCs/>".into() } else { self.face(&set)? };
                let (props, face) = self.listed("IndexHeading", "index heading", props, face)?;
                let mut runs = String::new();
                text_run(&mut runs, head, &face)?;
                lines.push(Line { style: "IndexHeading".into(), props, runs });
            }
            let level = row.level.min(8);
            let mut set = look.style.clone();
            set.before = match row.level {
                0 if parted && row.head.is_none() => look.before.0,
                0 => look.before.1,
                _ => 0.,
            };
            set.after = 0.;
            let first = t(row.level as f64 * look.indent);
            let props = self.setting(&set, (first, first + t(look.turnover)));
            let face = self.face(&set)?;
            let style = format!("Index{}", level + 1);
            let (props, face) = self.listed(&style, &format!("index {}", level + 1), props, face)?;
            let runs = self.words(s, &row.text, &face, false)?.0;
            lines.push(Line { style, props, runs });
        }
        let mut code = "INDEX".to_owned();
        // Word heads its groups with the letters of the Latin alphabet.
        if heads {
            code.push_str(r#" \h "A""#);
        }
        if !self.plain && self.sheet(s).page.columns > 1 {
            write!(code, r#" \c "{}""#, self.sheet(s).page.columns)?;
        }
        if let Some(name) = b.attrs.get("index").map(|s| s.trim()).filter(|s| !s.is_empty()) {
            write!(code, r#" \f "{}""#, quoted(name))?;
        }
        if lines.is_empty() {
            let face = self.face(&look.style)?;
            self.listed("Index1", "index 1", String::new(), face)?;
        }
        self.field(("ptx:index", "Index"), &Field { code, locked: false }, lines, "Index1")?;
        s.section.close(true);
        Ok(())
    }

    /// The marks of the indexes in a block as fields that are not seen,
    /// also those of an index that the book does not print.
    pub(in crate::publication::word) fn index_marks(&self, s: &Story<'_>, id: BlockId) -> Vec<(i64, String)> {
        let (doc, chapter) = (s.source.document, &s.source.chapters[id.chapter]);
        let (Some(b), Some(r)) = (chapter.block(id.index), chapter.range(id.index)) else { return vec![] };
        let mut out = vec![];
        for a in b.annotations.iter().filter(|a| a.name.as_ref() == "index") {
            let path = crate::layout::book_index::path(a, doc.config());
            if path.is_empty() {
                continue;
            }
            let get = |key: &str| a.attrs.get(key).map(|s| s.trim()).filter(|s| !s.is_empty());
            let index = get("index").unwrap_or_default();
            let mut code = format!(r#"XE "{}""#, path.iter().map(|t| term(t)).collect::<Vec<_>>().join(":"));
            if a.attrs.get("main").is_some_and(|v| v != "false") {
                code.push_str(r" \b");
            }
            let sent = [get("see"), get("seealso")];
            if let Some(i) = sent.iter().position(Option::is_some) {
                let [see, also] = s.source.outline.index_words(doc, index);
                let word = if i == 0 { see } else { also };
                code += &format!(r#" \t "{}""#, quoted(&format!("{word} {}", sent[i].unwrap_or_default())));
            }
            if !index.is_empty() {
                code += &format!(r#" \f "{}""#, quoted(index));
            }
            let xml = format!(
                r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> {} </w:instrText></w:r>{END}"#,
                Xml(&code)
            );
            out.push((r.start.utf16 as i64 + a.range.start, xml));
        }
        out.sort_by_key(|m| m.0);
        out
    }

    /// A generated paragraph, which an edit in Word cannot change in the book.
    fn made(&mut self, s: &mut Story<'_>, line: (&str, &str), text: &Text, role: &str) -> Result<()> {
        let (runs, log) = self.words(s, text, "", true)?;
        write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{}"/>{}</w:pPr>"#, line.0, line.1)?;
        let at = range(s.chapter, 0..0);
        let origin = s.origin(at, role, false);
        let target = Some(serde_json::json!({"kind":"generated"}));
        let (open, close) = self.review.delimit(log, origin, target)?;
        write!(self.body, "{open}{runs}{close}</w:p>")?;
        Ok(())
    }

    /// The works listed before a block, or after the last one of a chapter.
    pub(super) fn works(&mut self, s: &mut Story<'_>, id: BlockId, before: bool) -> Result<()> {
        let source = s.source;
        let list = source.outline.works(id, before);
        if list.is_empty() {
            return Ok(());
        }
        self.band(s, id, Piece::Flow(false))?;
        s.last_list = None;
        let mut set = source.outline.works_look(&self.styles)?;
        set.before = 0.;
        let hang = twips(set.indent, set.dpi);
        let labelled = list.iter().any(|g| {
            g.text.spans.iter().any(|s| matches!(&s.role, Inline::Mark(name) if name.as_ref() == "label-gap"))
        });
        let tabs =
            if labelled { format!(r#"<w:tabs><w:tab w:val="left" w:pos="{hang}"/></w:tabs>"#) } else { String::new() };
        let props = format!("{tabs}{}", self.setting(&set, (0, hang)));
        let face = self.face(&set)?;
        let style = "PostextBibliography";
        let (props, _) = self.listed(style, "Postext Bibliography", props, face)?;
        self.control("ptx:bibliography", None)?;
        for work in list {
            s.cancel.check()?;
            if work.kind == GeneratedKind::BibliographyHeading {
                let extra =
                    r#"<w:keepNext/><w:spacing w:before="240" w:after="120"/><w:ind w:left="0" w:firstLine="0"/>"#;
                self.made(s, (style, extra), &work.text, "bibliography:title")?;
            } else {
                self.made(s, (style, &props), &work.text, "bibliography")?;
            }
        }
        self.body.push_str(CLOSE);
        Ok(())
    }

    /// `:::glossary` as paragraphs of its entries.
    pub(super) fn glossary(&mut self, s: &mut Story<'_>, id: BlockId) -> Result<()> {
        let source = s.source;
        let rows = source.outline.glossary_rows(source.document, id);
        if rows.is_empty() {
            return Ok(());
        }
        self.band(s, id, Piece::Flow(false))?;
        s.last_list = None;
        let styles = self.styles.clone();
        let named = styles.settings["glossary"]["paragraphStyle"].as_str().filter(|s| !s.is_empty());
        let known = match named {
            Some(key) => self.paragraph_style(key)?,
            None => None,
        };
        let (style, props) = if let Some(known) = known {
            (known.id, String::new())
        } else {
            let look = crate::layout::glossary_look(&styles, None)?.unwrap_or_else(|| styles.body.clone());
            let (p, r) = self.named_look(&look, "left", look.hyphenate)?;
            let id = "PostextGlossary";
            (id.to_owned(), self.listed(id, "Postext Glossary", p, r)?.0)
        };
        self.control("ptx:glossary", None)?;
        for text in &rows {
            s.cancel.check()?;
            self.made(s, (&style, &props), text, "glossary")?;
        }
        self.body.push_str(CLOSE);
        Ok(())
    }

    /// The note that a citation style writes for a citation.
    pub(in crate::publication::word) fn cited_note(
        &mut self,
        s: &mut Story<'_>,
        text: &Text,
        source: std::ops::Range<usize>,
    ) -> Result<usize> {
        self.notes_written += 1;
        let number = self.notes_written;
        let (runs, made) = self.words(s, text, super::super::inline::CITATION, false)?;
        // The note stands for the citation, so what is written in it can go
        // back there.
        let mut log = Fragment::default();
        log.cover("citation", made, source.clone());
        write!(
            self.notes,
            r#"<w:footnote w:id="{number}"><w:p><w:pPr><w:pStyle w:val="FootnoteText"/></w:pPr><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> </w:t></w:r>"#
        )?;
        let origin = s.origin(range(s.chapter, source), "footnote", true);
        self.review.wrap(&mut self.notes, &runs, log, origin)?;
        self.notes.push_str("</w:p></w:footnote>");
        Ok(number)
    }
}

/// What tells Word how to make a contents again. A list it could not make
/// from the headings, or from the numbers of the captions, stays as it is.
fn instruction(listing: &Listing, counted: bool) -> Field {
    if let Some(first) = listing.types.first() {
        let name = super::figures::sequence(first);
        return Field { code: format!(r#"TOC \h \z \c "{name}""#), locked: listing.types.len() > 1 || !counted };
    }
    let lo = listing.levels.first().copied().unwrap_or(1);
    let hi = listing.levels.last().copied().unwrap_or(3);
    Field { code: format!(r#"TOC \o "{lo}-{hi}" \h \z \u"#), locked: false }
}
