//! The rows of an index: each entry a paragraph of its own, under the head
//! of its group and the terms that only stand above a subentry.
use super::{
    Folios,
    entries::{Entry, Index},
    levels,
    pages::locators,
};
use crate::{
    Alignment, BlockId, Color, Composer, Document, Error, Line, Paragraph, ParagraphStyle, Parser, Result, Styles,
    layout::{Content, Item, Outline, Plan, contents},
    markup::{Marks, Runs, Text},
    style::{Rows, dim, pixels},
    vdt::{Generated, GeneratedKind, IndexEntry, IndexTerm, LineRole, Role},
};
use serde_json::Value;
use std::sync::Arc;

/// An entry of an index as a paragraph of its own.
#[cfg(feature = "publication")]
pub(crate) struct IndexRow {
    /// Zero for a main entry.
    pub level: usize,
    pub opens: bool,
    pub head: Option<Arc<str>>,
    pub text: Text,
}

/// The type of an index.
pub(crate) struct Format {
    pub style: ParagraphStyle,
    pub head: ParagraphStyle,
    pub indent: f64,
    pub turnover: f64,
    /// Space above a group, and above any other main entry.
    pub before: (f64, f64),
    least: u32,
}

impl Format {
    /// `cfg` are the settings of the index.
    pub fn new(cfg: &Value, styles: &Styles, at: &ParagraphStyle) -> Result<Self> {
        let page = &styles.page;
        let base = contents::base(styles, at);
        let mut style = base.overlay(cfg, page)?;
        style.align = Alignment::Start;
        style.rows = Some(Rows::Free);
        let em = style.text.size;
        let px = |v: &Value, default: f64| dim(v, page.dpi, em, default);
        // The leading is that of the body in its own unit.
        let leading =
            if cfg["lineHeight"].is_null() { &styles.settings["bodyText"]["lineHeight"] } else { &cfg["lineHeight"] };
        style.text.leading = px(leading, base.text.leading);
        style.text.bold_weight = base.text.bold_weight.max(style.text.weight);
        style.text.bold_color = style.text.color;
        style.text.italic_color = style.text.color;
        let groups = &cfg["groups"];
        let mut head = style.clone();
        if let Some(family) = groups["fontFamily"].as_str() {
            head.text.family = family.into();
        }
        if !groups["fontSize"].is_null() {
            head.text.size = pixels(&groups["fontSize"], page.dpi, em)?;
            if !(0.01..=1e6).contains(&head.text.size) {
                return Err(Error::Configuration("index head size out of range".into()));
            }
        }
        head.text.weight = groups["fontWeight"].as_u64().filter(|n| (1..=1000).contains(n)).unwrap_or(700) as u16;
        head.text.bold_weight = head.text.weight;
        head.text.italic = groups["italic"] == true;
        head.text.color = Color::read(&groups["color"], head.text.color);
        head.text.bold_color = head.text.color;
        Ok(Self {
            before: (px(&groups["marginTop"], px(leading, base.text.leading)), px(&cfg["entrySpacing"], 0.)),
            indent: px(&cfg["indent"], em),
            turnover: px(&cfg["turnoverIndent"], 2. * em),
            least: groups["splitMinEntries"].as_f64().map_or(2, |n| n.round().clamp(1., 1e6) as u32),
            style,
            head,
        })
    }

    fn level(&self, level: usize) -> ParagraphStyle {
        let mut style = self.style.clone();
        style.first_indent = level as f64 * self.indent;
        style.indent = style.first_indent + self.turnover;
        style
    }
}

impl Index {
    /// The term, its pages and where else to look.
    fn text(&self, doc: &Document, outline: &Outline, places: &Folios, e: &Entry) -> (Text, bool) {
        let cfg = &doc.config()["index"];
        let plain = Marks::default();
        let words = &self.words;
        let mut runs = Runs::default();
        runs.extend(&Parser::snippet(&e.term, doc.config()));
        let marks = &outline.marks;
        let list = locators(&e.uses, places, cfg["mergeRanges"] != false);
        let main =
            Marks { bold: cfg["main"]["bold"] != false, italic: cfg["main"]["italic"] == true, ..Marks::default() };
        for (i, l) in list.iter().enumerate() {
            runs.own(if i == 0 { &words.separator } else { &words.between }, &plain);
            let label = l.label(&words.range, cfg["rangeFormat"] == "chicago");
            runs.part();
            runs.linked(&label, if l.main { &main } else { &plain }, Some(&marks[l.mark].target()));
        }
        let label = Marks { italic: words.italic, ..Marks::default() };
        for (word, targets, after) in [(&words.see, &e.see, ""), (&words.also, &e.also, words.after)] {
            if targets.is_empty() {
                continue;
            }
            runs.own(&words.before, &plain);
            runs.own(word, &label);
            runs.own(words.gap, &plain);
            for (i, target) in targets.iter().enumerate() {
                if i > 0 {
                    runs.own(words.join, &plain);
                }
                let name = levels(target).collect::<Vec<_>>().join(": ");
                runs.extend(&Parser::snippet(&name, doc.config()));
            }
            runs.own(after, &label);
        }
        (runs.finish(), !list.is_empty() || !e.see.is_empty() || !e.also.is_empty())
    }

    /// The entries without their pages, for a format that counts its own.
    #[cfg(feature = "publication")]
    pub(in crate::layout) fn rows(&self, doc: &Document, outline: &Outline) -> Vec<IndexRow> {
        let row = |e: &Entry| IndexRow {
            level: e.level,
            opens: e.opens,
            head: e.head.clone(),
            text: self.text(doc, outline, &[], e).0,
        };
        self.entries.iter().map(row).collect()
    }

    /// What stands before the entries that a reader is sent to.
    #[cfg(feature = "publication")]
    pub(in crate::layout) fn words(&self) -> (&str, &str) {
        (&self.words.see, &self.words.also)
    }

    pub fn append(
        &self,
        list: &mut Vec<Item>,
        plan: &Plan<'_>,
        worker: &mut Composer,
        (id, end): (BlockId, usize),
        width: f64,
        at: &ParagraphStyle,
    ) -> Result<usize> {
        let format = Format::new(&plan.doc.config()["index"], plan.styles, at)?;
        let mut terms: Vec<(usize, Text)> = vec![];
        let mut opening = None;
        let mut count = 0;
        for (i, e) in self.entries.iter().enumerate() {
            if e.level == 0 {
                opening = Some((e.head.clone(), e.opens && e.group > 0));
            }
            let (text, printed) = self.text(plan.doc, plan.outline, &plan.places.marks, e);
            terms.push((e.level, text));
            // A term without a page is set with the first one under it.
            if !printed && self.entries.get(i + 1).is_some_and(|next| next.level > e.level) {
                continue;
            }
            let (head, parted) = opening.take().unwrap_or_default();
            let mut style = format.style.clone();
            style.before = match terms[0].0 {
                _ if parted => format.before.0,
                0 => format.before.1,
                _ => 0.,
            };
            style.rows = Some(Rows::Index { group: e.group, least: format.least });
            let (text, entry) = joined(head, &terms);
            terms.clear();
            let Some(paragraph) = compose(worker, &format, &text, &entry, width, end, 0)? else { continue };
            let generated = Generated {
                ordinal: count,
                kind: GeneratedKind::Index(Arc::new(entry)),
                design: None,
                code: None,
                text,
                before: false,
                source: 0..end,
            };
            count += 1;
            list.push(Item {
                skip: 0.,
                id,
                role: Role::Other("index".into()),
                anchor: None,
                style: Arc::new(style),
                content: Content::Text {
                    paragraph,
                    kind: LineRole::Generated,
                    marker: None,
                    generated: Some(Arc::new(generated)),
                },
            });
        }
        Ok(count)
    }
}

/// One text for the lines of a row, each on a line of its own.
fn joined(head: Option<Arc<str>>, terms: &[(usize, Text)]) -> (Text, IndexEntry) {
    let mut runs = Runs::default();
    let mut at = 0;
    if let Some(head) = &head {
        runs.push(head, &Marks { bold: true, ..Marks::default() });
        at = head.encode_utf16().count();
    }
    let mut list = Vec::with_capacity(terms.len());
    for (level, text) in terms {
        if at > 0 {
            runs.push("\u{2028}", &Marks::default());
            at += 1;
        }
        runs.extend(text);
        list.push(IndexTerm { level: *level, range: at..at + text.units() });
        at += text.units();
    }
    (runs.finish(), IndexEntry { head, terms: list.into() })
}

/// The lines of a row from a position of its text on. What was cut inside
/// a term goes on at the indent of its turned lines.
fn compose(
    worker: &mut Composer,
    format: &Format,
    text: &Text,
    entry: &IndexEntry,
    width: f64,
    end: usize,
    from: usize,
) -> Result<Option<Paragraph>> {
    let mut lines: Vec<Arc<Line>> = vec![];
    let mut out: Option<Paragraph> = None;
    let head = entry.head.as_ref().map(|h| (0..h.encode_utf16().count(), None));
    for (range, level) in head.into_iter().chain(entry.terms.iter().map(|t| (t.range.clone(), Some(t.level)))) {
        if range.end <= from {
            continue;
        }
        let mut style = level.map_or_else(|| format.head.clone(), |n| format.level(n));
        if range.start < from {
            style.first_indent = style.indent;
        }
        let start = range.start.max(from);
        let part = text.part(start..range.end);
        let room = width.max(style.indent.max(style.first_indent) + 1.);
        let mut p = worker.short(&part, &style, room)?;
        if level.is_none() {
            // A head is one line, however long.
            p.lines = p.lines.iter().take(1).cloned().collect();
        }
        for line in Arc::make_mut(&mut p.lines) {
            let line = Arc::make_mut(line);
            line.within(&part, text, start);
            line.height = format.style.text.leading;
            line.last &= level.is_some();
        }
        lines.extend(p.lines.iter().cloned());
        out = Some(match out {
            Some(q) => {
                Paragraph { substituted: p.substituted || q.substituted, emergency: p.emergency || q.emergency, ..p }
            }
            None => p,
        });
    }
    let Some(mut p) = out.filter(|_| !lines.is_empty()) else { return Ok(None) };
    // The source is the directive. A line past the units of the terms stands
    // at its end, and the word that heads them counts among those units.
    let head = entry.head.as_ref().map_or(0, |h| h.encode_utf16().count() + 1);
    let total = text.units() - head;
    let units: Vec<_> = lines.iter().map(|l| l.plain.start - usize::from(head > 0 && l.plain.start > 0)).collect();
    let place = |n: usize| if n >= total { end } else { 0 };
    let count = lines.len();
    for (i, line) in lines.iter_mut().enumerate() {
        contents::stamp(Arc::make_mut(line), place(units[i]), units.get(i + 1).map_or(end, |&n| place(n)));
    }
    p.depth = count as f64 * format.style.text.leading;
    p.lines = lines.into();
    Ok(Some(p))
}

/// Set a row again for a column of another measure. The lines before the
/// cut are placed already.
pub(in crate::layout) fn remeasure(
    item: &mut Item,
    plan: &Plan<'_>,
    worker: &mut Composer,
    width: f64,
    cut: usize,
) -> Result<bool> {
    let Content::Text { paragraph, generated: Some(generated), .. } = &mut item.content else { return Ok(false) };
    let GeneratedKind::Index(entry) = &generated.kind else { return Ok(false) };
    let format = Format::new(&plan.doc.config()["index"], plan.styles, &item.style)?;
    let end = generated.source.end;
    let from = if cut == 0 { 0 } else { paragraph.lines.get(cut).ok_or(Error::InvalidPosition)?.plain.start };
    let Some(mut fresh) = compose(worker, &format, &generated.text, entry, width, end, from)? else {
        return Ok(true);
    };
    if cut > 0 {
        let mut lines = paragraph.lines[..cut].to_vec();
        lines.extend(fresh.lines.iter().cloned());
        fresh.depth = lines.len() as f64 * format.style.text.leading;
        fresh.lines = lines.into();
    }
    *paragraph = fresh;
    Ok(true)
}
