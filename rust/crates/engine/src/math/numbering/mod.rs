//! Equation and theorem counters shared by layout and publication.
//! Advance an existing instance for each chapter to preserve counter state.
//! Resolve forward references after reading all participating chapters.
mod proof;
mod template;
mod tex;
use crate::{Block, BlockId, BlockKind, ParsedChapter, Styles, markup::Marks};
pub(crate) use proof::EndMark;
use serde_json::Value;
use std::collections::BTreeMap;
#[cfg(feature = "publication")]
pub(crate) use template::series;
pub(crate) use template::{advance_heading, counted, heading_style, render};
pub use tex::labels;

/// What a numbered anchor denotes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// A labelled equation or one labelled row.
    Equation,
    /// A callout with a statement counter.
    Statement,
}
/// Accessible label and bare number of a named item.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Target {
    /// Original block, before inserting run-in labels or tags.
    pub block: BlockId,
    /// Kind of the owning block.
    pub kind: Kind,
    /// Value of a bare reference.
    pub number: String,
    /// Value of a formatted reference.
    pub label: String,
}
/// Resolved callout heading, before measuring it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Statement {
    /// Label and formatted number, joined by a non-breaking space.
    pub head: String,
    /// Optional author-provided title.
    pub note: String,
    /// A run-in label precedes prose or gets its own body paragraph.
    pub run_in: bool,
    /// Punctuation after a run-in heading.
    pub suffix: String,
    /// Style changes relative to the body.
    pub marks: Marks,
    /// Mark for the final line, if any.
    pub end_mark: String,
}
impl Statement {
    /// Label and optional title in parentheses.
    pub fn title(&self) -> String {
        if self.note.is_empty() { self.head.clone() } else { format!("{} ({})", self.head, self.note) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CountedStatement {
    pub label: Statement,
    pub body_italic: bool,
    pub detached: Option<usize>,
}

#[derive(Clone, Debug, Default)]
struct Series {
    heading: [u32; 6],
    value: u32,
}

/// Counters and named targets in one revision, independent of pagination.
#[derive(Clone, Debug, Default)]
pub struct Numbering {
    headings: [u32; 6],
    counters: BTreeMap<String, Series>,
    targets: BTreeMap<String, Target>,
    /// Those of the longer book that these chapters are a part of.
    pub(crate) elsewhere: BTreeMap<String, Target>,
    equations: BTreeMap<BlockId, String>,
    statements: BTreeMap<BlockId, CountedStatement>,
    pub(crate) run_ins: BTreeMap<BlockId, BlockId>,
    pub(crate) end_marks: BTreeMap<BlockId, EndMark>,
    pub(crate) closing_rows: BTreeMap<BlockId, (usize, EndMark)>,
    generated: usize,
}
impl Numbering {
    /// Go on from the counters of the book before this one.
    pub(crate) fn from_start(start: &crate::BookStart) -> Self {
        let counters = start.statements.iter();
        Self {
            headings: start.headings.unwrap_or_default(),
            counters: counters.map(|(k, c)| (k.to_string(), Series { heading: c.headings, value: c.value })).collect(),
            ..Self::default()
        }
    }
    /// Whether a chapter has the numbers that it has in `other`.
    pub(crate) fn same_in(&self, other: &Self, chapter: usize) -> bool {
        fn same<T: PartialEq>(a: &BTreeMap<BlockId, T>, b: &BTreeMap<BlockId, T>, chapter: usize) -> bool {
            let of = |m| BTreeMap::range(m, BlockId { chapter, index: 0 }..BlockId { chapter: chapter + 1, index: 0 });
            of(a).eq(of(b))
        }
        // The counters and the targets show in what they number.
        let Self {
            headings: _,
            counters: _,
            targets: _,
            elsewhere: _,
            equations,
            statements,
            run_ins,
            end_marks,
            closing_rows,
            ..
        } = self;
        same(equations, &other.equations, chapter)
            && same(statements, &other.statements, chapter)
            && same(run_ins, &other.run_ins, chapter)
            && same(end_marks, &other.end_marks, chapter)
            && same(closing_rows, &other.closing_rows, chapter)
    }
    /// Resolve numbering in reading order. Chapter indices start at zero.
    pub fn from_chapters<'a>(chapters: impl IntoIterator<Item = &'a ParsedChapter>, styles: &Styles) -> Self {
        let mut result = Self::from_start(&styles.start);
        for (i, c) in chapters.into_iter().enumerate() {
            result.advance(i, c, styles);
        }
        result
    }
    /// Continue with another chapter. Counter resets use the current
    /// heading and its ancestors, including headings in earlier chapters.
    pub fn advance(&mut self, chapter: usize, c: &ParsedChapter, styles: &Styles) {
        let cfg = &*styles.settings;
        let eq = &cfg["math"]["equationNumbering"];
        let callouts = cfg["calloutStyles"].as_array().map_or(&[][..], Vec::as_slice);
        let mut starts = Vec::new();
        for (index, b) in c.blocks().enumerate() {
            let id = BlockId { chapter, index };
            match &b.kind {
                BlockKind::Heading(level) => {
                    advance_heading(&mut self.headings, *level, b, cfg);
                }
                BlockKind::Math(tex)
                    if tex.contains("\\label") || tex.contains("\\nonumber") || tex.contains("\\notag") =>
                {
                    let value = self.equation(id, tex, eq, styles);
                    if value != tex.as_ref() {
                        self.equations.insert(id, value);
                    }
                }
                BlockKind::Begin(name) if &**name == "callout" => {
                    let key = b.attrs.get("type").or_else(|| b.attrs.get("style"));
                    let style = key
                        .and_then(|k| callouts.iter().find(|style| style["id"] == k.as_str()))
                        .or_else(|| callouts.first());
                    if let Some(style) = style
                        && style["numbering"].is_object()
                    {
                        let label = self.callout(id, b, style, styles);
                        let body_italic = style["body"]["italic"] == true;
                        let mut detached = None;
                        if label.run_in
                            && let Some(next) = c.block(index + 1)
                        {
                            if matches!(next.kind, BlockKind::Paragraph | BlockKind::Quote) {
                                self.run_ins.insert(BlockId { chapter, index: index + 1 }, id);
                            } else {
                                // Includes the closing delimiter of an empty callout.
                                detached = Some(self.statement_row());
                            }
                        }
                        self.statements.insert(id, CountedStatement { label, body_italic, detached });
                    }
                    starts.push((id, style));
                }
                BlockKind::End(name) if &**name == "callout" => {
                    if let Some((start, Some(style))) = starts.pop() {
                        self.close_statement(c, start, id, style, styles.body.math.enabled);
                    }
                }
                _ => (),
            }
        }
    }
    /// First definition of this exact key.
    pub fn get(&self, key: &str) -> Option<&Target> {
        self.targets.get(key)
    }
    /// Named items, ordered by key.
    pub fn targets(&self) -> impl Iterator<Item = (&str, &Target)> {
        self.targets.iter().map(|(k, t)| (k.as_str(), t))
    }
    /// Changed TeX with generated tags, before resolving references.
    pub fn tagged(&self, block: BlockId) -> Option<&str> {
        self.equations.get(&block).map(String::as_str)
    }
    /// The counted heading at a callout boundary.
    pub fn statement(&self, block: BlockId) -> Option<&Statement> {
        self.counted(block).map(|s| &s.label)
    }
    pub(crate) fn counted(&self, block: BlockId) -> Option<&CountedStatement> {
        self.statements.get(&block)
    }
    fn count(&mut self, key: &str, options: &Value, styles: &Styles) -> String {
        let state = self.counters.entry(key.to_string()).or_default();
        let k = options["resetOn"].as_str().and_then(template::level).unwrap_or(0);
        state.value = if state.heading[..k] == self.headings[..k] { state.value.saturating_add(1) } else { 1 };
        state.heading = self.headings;
        let pattern = options["numberingTemplate"].as_str().unwrap_or("{n}");
        let style = options["counterFormat"].as_str().unwrap_or("decimal");
        render(pattern, &self.headings, Some(state.value), style, styles)
    }
    fn callout(&mut self, block: BlockId, b: &Block, style: &Value, styles: &Styles) -> Statement {
        let v = &style["numbering"];
        let name = v["counter"]
            .as_str()
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .or_else(|| style["id"].as_str())
            .unwrap_or("");
        let number = if name.is_empty() || v["counter"] == false { String::new() } else { self.count(name, v, styles) };
        let title = v["label"].as_str().unwrap_or("");
        let mut head = title.to_owned();
        if !number.is_empty() {
            if !title.is_empty() {
                head.push('\u{a0}');
            }
            head += &number;
            if let Some(key) = b.attrs.get("id").map(|v| v.trim()).filter(|k| !k.is_empty()) {
                self.targets.entry(key.into()).or_insert_with(|| Target {
                    label: head.clone(),
                    number,
                    kind: Kind::Statement,
                    block,
                });
            }
        }
        let marks = Marks {
            bold: v["bold"] != false,
            italic: (v["italic"] == true) ^ (style["body"]["italic"] == true),
            ..Default::default()
        };
        Statement {
            head,
            note: b.attrs.get("title").map_or("", |s| s.trim()).into(),
            run_in: v["placement"] != "title",
            marks,
            suffix: v["suffix"].as_str().unwrap_or(".").into(),
            end_mark: style["endMark"].as_str().unwrap_or("").into(),
        }
    }
    fn equation(&mut self, block: BlockId, source: &str, config: &Value, styles: &Styles) -> String {
        if let Some((opening, body, closing)) = tex::environment(source) {
            let mut out = opening.to_owned();
            tex::split_rows(body, |row| out += &self.row(block, row, config, styles));
            return out + closing;
        }
        self.row(block, source, config, styles)
    }
    fn row(&mut self, block: BlockId, row: &str, config: &Value, styles: &Styles) -> String {
        let cleaned = tex::suppress(row);
        let suppressed = cleaned.len() != row.len();
        let mut keys = labels(row).map(|(_, k)| k).filter(|k| !k.is_empty()).peekable();
        if keys.peek().is_none() {
            return cleaned;
        }
        let explicit = [("\\tag*", true), ("\\tag", false)]
            .into_iter()
            .filter_map(|(name, star)| {
                let (r, text) = tex::command(&cleaned, name, true)?;
                Some((r.start, star, text))
            })
            .min_by_key(|x| x.0);
        let mut tag = String::new();
        let pair = if let Some((_, star, text)) = explicit {
            Some((text.to_owned(), if star { text.into() } else { format!("({text})") }))
        } else if !suppressed && config["enabled"] != false {
            let number = self.count("equation", config, styles);
            let format = config["format"].as_str().unwrap_or("({n})");
            let label =
                if format.contains("{n}") { format.replace("{n}", &number) } else { format!("{format}{number}") };
            tag = format!("\\tag*{{{}}}", tex::tex_text(&label));
            Some((number, label))
        } else {
            None
        };
        if let Some((number, label)) = pair {
            for key in keys {
                self.targets.entry(key.into()).or_insert_with(|| Target {
                    block,
                    kind: Kind::Equation,
                    number: number.clone(),
                    label: label.clone(),
                });
            }
        }
        tex::drop_labels(&cleaned, &tag)
    }
}
