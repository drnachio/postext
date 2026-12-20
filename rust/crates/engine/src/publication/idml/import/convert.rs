//! Adopt the layout result and close metadata, references and diagnostics.
use super::super::{Archive, Limits, format::Alignment};
use super::{setup::format_name, style::pt, *};
use Severity::*;
use std::{cmp::Reverse, collections::HashSet, sync::Arc};

fn title<'a>(doc: &'a Document, opt: &'a Options) -> &'a str {
    if let Some(value) = opt.name.as_deref().or(doc.title.as_deref()) {
        return value;
    }
    let Some(s) = doc.design.name.as_deref() else { return "Untitled" };
    if let Some((base, ext)) = s.rsplit_once('.')
        && (ext.eq_ignore_ascii_case("indd") || ext.eq_ignore_ascii_case("idml"))
    {
        base
    } else {
        s
    }
}
fn resource_type(id: &str, name: &str, word: &str) -> Value {
    json!({"id":id,"name":name,"shortLabel":word,"numberingTemplate":if word.is_empty(){""}else{"{n}"},"resetOn":"never","counterFormat":"decimal","captionPrefix":word})
}
impl Context<'_> {
    fn footnotes(&mut self) {
        if self.counts.footnotes == 0 {
            return;
        }
        let mut v = json!({});
        if let Some(p) = self.doc.resources.preferences.all.as_ref().and_then(|a| a.get("FootnoteOption")) {
            let attr = |k: &str| p.attrs.get(k).map_or("", String::as_str);
            if let Some(n) = match attr("RestartNumbering") {
                "DontRestart" => Some("document"),
                "PageRestart" => Some("page"),
                "SpreadRestart" => Some("spread"),
                "SectionRestart" => Some("chapter"),
                _ => None,
            } {
                v["numbering"] = n.into()
            }
            let name = attr("FootnoteNumberingStyle").rsplit('/').next().unwrap_or_default();
            if let Some(format) =
                format_name(name).or_else(|| matches!(name, "Symbols" | "Asterisks").then_some("symbols"))
            {
                v["numberFormat"] = format.into()
            } else if !name.is_empty() {
                self.rep.add(
                    "footnoteNumberStyle",
                    Warning,
                    "A footnote numbering style Postext does not have is set in decimal",
                    Some(name),
                )
            }
            if attr("RuleOn") == "false" {
                v["separator"] = json!({"enabled":false})
            }
            let (a, b) = (attr("Prefix"), attr("Suffix"));
            if !a.is_empty() || !b.is_empty() {
                self.rep.add(
                    "footnotePrefixSuffix",
                    Info,
                    "A prefix or suffix on footnote numbers is not carried",
                    Some(&format!("{a}#{b}")),
                )
            }
        }
        if let Some(p) = self.note_paragraph {
            let i = self.looks.ensure(p);
            let f = &self.looks.all[i].cf;
            v["fontSize"] = pt(f.point_size);
            v["lineHeight"] = pt(f.leading);
        }
        let (mut foot, mut end) = (0, 0);
        for item in self.doc.stories.values().flat_map(|s| &s.paragraphs).flat_map(|p| &p.runs).flat_map(|r| &r.content)
        {
            match item {
                Inline::Footnote { .. } => foot += 1,
                Inline::Endnote { .. } => end += 1,
                _ => {}
            }
        }
        if end != 0 {
            if foot == 0 {
                v["placement"] = "chapterEnd".into()
            } else {
                self.rep.count(
                    "endnotesAsFootnotes",
                    Warning,
                    "A document with footnotes and endnotes sets both as footnotes: Postext has one kind of note",
                    None,
                    end,
                )
            }
        }
        self.config.insert("footnotes".into(), v);
    }
    fn locale(&mut self) -> String {
        let mut known = Vec::new();
        for (key, n) in &self.languages {
            if let Some(name) = key.strip_prefix('?') {
                self.rep.count("unknownLanguage",Info,"A language of the text has no tag the importer knows; it does not count towards the book's language",Some(name),*n);
            } else {
                known.push((key.as_str(), *n))
            }
        }
        known.sort_by_key(|x| Reverse(x.1));
        if known.len() > 1 {
            let names = known.iter().skip(1).map(|p| p.0).collect::<Vec<_>>().join(", ");
            self.rep.add("languages",Info,"Text set in other languages than the book's is hyphenated as the book's language: Postext has one language per book",Some(&names));
        }
        self.opt.locale.as_deref().or_else(|| known.first().map(|p| p.0)).unwrap_or("en").into()
    }
    fn remaining(&mut self, chapters: &[Chapter]) {
        let used: HashSet<_> = self
            .looks
            .all
            .iter()
            .filter(|l| l.paragraphs > 0)
            .filter_map(|l| l.first.paragraph_style.as_deref())
            .collect();
        let unused: Vec<_> = self
            .doc
            .resources
            .styles
            .paragraph
            .values()
            .filter(|s| !s.root && !used.contains(s.id.as_str()) && s.name != "NormalParagraphStyle")
            .map(|s| s.name.as_str())
            .collect();
        if !unused.is_empty() {
            self.rep.count(
                "unusedStyles",
                Info,
                "Paragraph styles no text of the book is set in are not carried",
                Some(&unused[..unused.len().min(5)].join(", ")),
                unused.len(),
            )
        }
        let marks = &self.doc.design.bookmarks;
        if !marks.is_empty() && !self.rep.by_id.contains_key("bookmarkChapters") {
            let list = marks.iter().take(5).map(|b| b.name.as_str()).collect::<Vec<_>>().join(", ");
            self.rep.count("bookmarks",Info,"Bookmarks are not carried as such: the outline of a Postext book (its PDF bookmarks, its contents) is made from its headings",Some(&list),marks.len());
        }
        let topics = self.doc.design.topics.len();
        if topics != 0 && self.counts.index_marks == 0 {
            self.rep.count(
                "indexTopicsUnused",
                Info,
                "Index topics with no page reference in the text set are not carried",
                None,
                topics,
            )
        } else if self.counts.index_marks > 0 && !chapters.iter().any(|c| c.markdown.lines().any(|s| s == ":::index")) {
            self.rep.add("indexNotPrinted",Info,"The text carries index marks and the document has no generated index story: add a chapter with :::index to print one",None)
        }
    }
    fn finish(mut self, mut chapters: Vec<Chapter>) -> Result<Book> {
        checkpoint(self.cancel)?;
        self.footnotes();
        if !self.resources.is_empty() {
            self.config.insert(
                "resourceTypes".into(),
                Value::Array(vec![
                    resource_type("picture", "Picture", ""),
                    resource_type("grid", "Table", ""),
                    resource_type("figure", "Figure", self.labels.get("figure").map_or("Figure", String::as_str)),
                    resource_type("table", "Numbered table", self.labels.get("table").map_or("Table", String::as_str)),
                ]),
            );
        }
        if let Some(i) = self.caption_look {
            let l = &self.looks.all[i];
            let align = if l.pf.align == Alignment::Justify { Alignment::Left } else { l.pf.align };
            let mut v = json!({"fontSize":pt(l.cf.point_size),"align":align,"labelBold":l.weight>=600,"labelItalic":l.italic,"descriptionItalic":l.italic});
            if let Some(f) = l.cf.font_family.as_deref().filter(|v| !v.is_empty())
                && Some(f) != self.looks.body.and_then(|i| self.looks.all[i].cf.font_family.as_deref())
            {
                v["fontFamily"] = f.into()
            }
            self.config.insert("captionStyle".into(), v);
        }
        self.inks();
        let locale = self.locale();
        self.config.insert("locale".into(), locale.as_str().into());
        let name = title(self.doc, self.opt).to_owned();
        if let Some(first) = chapters.first_mut() {
            let mut meta = String::new();
            for (key, value) in [("title", &self.doc.title), ("author", &self.doc.author)] {
                if let Some(text) = value.as_deref().filter(|v| !v.is_empty()) {
                    meta.push_str(&format!("{key}: {}\n", json!(text)))
                }
            }
            if !meta.is_empty() {
                first.markdown.insert_str(0, &format!("---\n{meta}---\n\n"))
            }
        } else {
            chapters.push(Chapter { title: name.clone(), markdown: String::new() });
            self.rep.add(
                "emptyDocument",
                Warning,
                "The document holds nothing the importer sets: the book has one empty chapter",
                None,
            );
        }
        self.remaining(&chapters);
        let fonts = self.fonts()?;
        for (key, values) in [
            ("calloutStyles", self.callouts.into_values().collect::<Vec<_>>()),
            ("tableStyles", self.table_styles.into_values().collect()),
            ("markStyles", self.mark_styles.into_values().collect()),
            ("characterStyles", self.char_styles.into_values().collect()),
            ("colorPalette", self.palette.finish()?),
        ] {
            if !values.is_empty() {
                self.config.insert(key.into(), Value::Array(values));
            }
        }
        checkpoint(self.cancel)?;
        Ok(Book {
            name,
            locale,
            layout: self.plan.layout,
            reason: self.plan.reason.clone(),
            config: self.config,
            chapters,
            resources: self.resources,
            files: self.files,
            fonts,
            missing_links: self.missing.into_values().collect(),
            report: self.rep.finish(self.styles, self.counts),
        })
    }
}
impl Plan<'_> {
    /// Convert this plan into an editable in-memory book. Resolve links only
    /// through the supplied source. Cancellation returns no partial result.
    pub fn convert(&self, assets: Assets<'_>, cancel: &CancellationToken) -> Result<Book> {
        let mut ctx = Context::new(self, assets, cancel)?;
        ctx.die_cuts()?;
        let chapters = match self.layout {
            Layout::Flow => ctx.flow()?,
            Layout::Pages => ctx.pages()?,
        };
        ctx.finish(chapters)
    }
}
impl Document {
    /// Convert with embedded resources only.
    pub fn import(&self, options: &Options) -> Result<Book> {
        self.import_with(options, Assets::default(), &CancellationToken::new())
    }
    /// Plan and convert with caller-supplied assets and cancellation.
    pub fn import_with(&self, options: &Options, assets: Assets<'_>, cancel: &CancellationToken) -> Result<Book> {
        self.plan_import_with(options, cancel)?.convert(assets, cancel)
    }
}
impl Archive<'_> {
    /// Convert one named document and its companion assets. A bare IDML
    /// uses the empty member name. Limits apply to the selected IDML.
    pub fn import_document(
        &self,
        member: &str,
        options: &Options,
        limits: Limits,
        cancel: &CancellationToken,
    ) -> Result<Book> {
        let doc = Document::read_with(&self.document_with(member, cancel)?, limits, cancel)?;
        let mut fonts = Vec::new();
        for name in self.fonts() {
            if let Some(data) = self.bytes_with(name, cancel)? {
                fonts.push(FontFile { name: name.clone(), bytes: Arc::from(data.as_ref()) })
            }
        }
        let links = |name: &str, uri: &str| -> Result<Option<Arc<[u8]>>> {
            let Some(path) = self.resolve_link(name, Some(uri), Some(member)) else { return Ok(None) };
            Ok(self.bytes_with(path, cancel)?.map(|b| Arc::from(b.as_ref())))
        };
        doc.import_with(options, Assets { links: Some(&links), fonts: &fonts }, cancel)
    }
}
