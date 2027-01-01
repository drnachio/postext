//! The printed form of an exercise: boxes, paragraphs, labels and drawn
//! parts in the order they are set. The assessment record stays as it is.
//! A paragraph made from one authored block keeps that block's address, so
//! its caret, its notes and its published structure are the block's own.
use super::{
    Exercise, Exercises, Kind,
    build::{attr, options, visible_text},
    looks::{Looks, ems, number_band},
    random::Random,
    settings::{Settings, alphabetical, words},
};
use crate::utf16::Utf16 as _;
use crate::{
    Block, BlockId, BlockKind, Inline, ParagraphStyle, ParsedChapter, Result, Styles,
    markup::{Attributes, ListKind, Marks, Strip, Text},
};
use serde_json::Value;
use std::{ops::Range, sync::Arc};
use unicode_segmentation::UnicodeSegmentation;

mod bank;

/// Slot of a printed label, for the fields of a digital edition.
pub(crate) const SLOT: &str = "postext-slot";
/// Least width between the paddings, in pixels.
pub(crate) const ROOM: &str = "postext-room";
/// How a hidden answer is read aloud.
pub(crate) const BLANK: &str = "postext-blank";
/// Kind of the letters of a hidden answer, for the spaces beside its blank.
pub(crate) const EDGES: &str = "postext-edges";
/// The readings over an answer, with their places over its words.
pub(crate) const READINGS: &str = "postext-readings";
/// A label that stays upright in slanted text.
pub(crate) const UPRIGHT: &str = "postext-upright";

/// The answer with one sign for all its letters, so that a page can space a
/// blank as it spaces the word without telling the reader which word it is.
fn edges(answer: &str) -> String {
    use postext_measure::cjk::classes::is_cjk_code_point;
    let mut out = String::new();
    for c in answer.chars() {
        let sign = match c {
            c if is_cjk_code_point(u32::from(c), false) && c.is_alphabetic() => '漢',
            c if c.is_alphanumeric() => '0',
            c => c,
        };
        if !out.ends_with(sign) {
            out.push(sign);
        }
    }
    out
}

/// One step of the printed flow.
pub(crate) enum Part {
    Open(BlockId, Box<Block>),
    Close(BlockId, Box<Block>),
    /// A block set as authored, except for its gaps.
    Authored(usize),
    Text(Box<Printed>),
    /// A writing area for one slot. The answer may be shown.
    Area(BlockId, usize, bool),
    Grid(BlockId),
}
pub(crate) struct Printed {
    pub id: BlockId,
    pub text: Text,
    pub looks: Arc<Looks>,
    /// Paragraph style of those looks. The box around it completes it.
    pub name: &'static str,
    pub first: bool,
    pub last: bool,
    /// Ordinal and owner of text without a block of its own.
    pub generated: Option<(usize, BlockId)>,
    // A generated word bank quotes several items of the same exercise.
    bank_length: Option<crate::Offset>,
}

impl Part {
    /// Block that gives the part its address.
    pub fn index(&self) -> usize {
        match self {
            Self::Open(id, _) | Self::Close(id, _) | Self::Area(id, ..) | Self::Grid(id) => id.index,
            Self::Text(p) => p.id.index,
            Self::Authored(index) => *index,
        }
    }
}
impl Printed {
    /// The paragraph as a block, in the place of the one it prints.
    pub fn block(self, source: &Block) -> Block {
        let mut b = Block::new(BlockKind::Paragraph, Default::default());
        if let Some(length) = self.bank_length {
            b.length = length;
        }
        if self.generated.is_none() {
            b.length = source.length;
            if let Some(id) = source.attrs.get("id").filter(|_| !matches!(source.kind, BlockKind::Begin(_))) {
                b.attrs.insert("id".into(), id.clone());
            }
        }
        b.text = self.text;
        b
    }
}

/// Services of the layout that the printed text needs.
pub(crate) trait Setter {
    /// Text of a block with its references and numbers resolved.
    fn resolve(&mut self, id: BlockId, block: &Block) -> Text;
    /// Width of words in a chip style, without padding.
    fn width(&mut self, label: &str, chip: &str, style: &ParagraphStyle) -> Result<f64>;
}

struct Gap {
    block: usize,
    at: usize,
    values: Vec<String>,
    right: Vec<usize>,
    choice: bool,
    /// The answer with its reading, as it is written.
    ruby: Option<String>,
    attrs: Attributes,
}
struct Question {
    stem: Option<usize>,
    options: Vec<(usize, bool)>,
}

pub(crate) struct Sheet<'a> {
    pub ex: &'a Exercise,
    chapter: &'a ParsedChapter,
    set: Settings<'a>,
    pub looks: Arc<Looks>,
    boxes: &'a Value,
    lead: Vec<usize>,
    body: Vec<usize>,
    banks: Vec<usize>,
    solutions: Vec<Range<usize>>,
    gaps: Vec<Gap>,
    longest: String,
    bank: bool,
    example: bool,
    /// Each option on its own line, words to mark as plain text and pairs
    /// with letters, for an output that flows.
    pub flat: bool,
}

pub(crate) fn plain(value: &str) -> String {
    crate::paragraph::chip::label_text(value).value.to_string()
}
/// The first answer of a gap when it is a word with its reading, `{base|reading}`.
fn ruby(answers: &str) -> Option<&str> {
    let first = answers.trim();
    let end = first.strip_prefix('{')?.find('}')? + 2;
    let rest = first[end..].trim_start();
    (first[..end].contains('|') && (rest.is_empty() || rest.starts_with('|'))).then_some(&first[..end])
}
fn is_task(b: &Block) -> Option<bool> {
    if let BlockKind::ListItem(ListKind::Task(done), ..) = b.kind { Some(done) } else { None }
}
fn level(b: &Block) -> Option<u8> {
    if let BlockKind::ListItem(_, n, _) = b.kind { Some(n) } else { None }
}
fn trimmed(text: &Text) -> Range<usize> {
    if text.editing {
        return 0..text.units();
    }
    let units = |s: &str| s.utf16_len();
    let start = units(&text.value) - units(text.value.trim_start());
    start..units(text.value.trim_end()).max(start)
}
fn split(text: &Text, range: Range<usize>, separator: impl Fn(char) -> bool) -> Vec<Range<usize>> {
    let mut out = vec![];
    let mut at = 0;
    let mut from = range.start;
    let push = |out: &mut Vec<_>, from: usize, to: usize| {
        let sub: String = text
            .value
            .chars()
            .scan(0, |n, c| {
                let i = *n;
                *n += c.len_utf16();
                Some((i, c))
            })
            .filter(|(i, _)| *i >= from && *i < to)
            .map(|(_, c)| c)
            .collect();
        let units = |s: &str| s.utf16_len();
        let start = from + units(&sub) - units(sub.trim_start());
        let end = from + units(sub.trim_end());
        if end > start {
            out.push(start..end);
        }
    };
    for c in text.value.chars() {
        if at >= range.end {
            break;
        }
        if at >= range.start && separator(c) {
            push(&mut out, from, at);
            from = at + c.len_utf16();
        }
        at += c.len_utf16();
    }
    push(&mut out, from, range.end);
    out
}

impl Exercises {
    /// Read one exercise for print in a style, whose `looks` are given.
    pub(crate) fn sheet<'a>(
        &'a self,
        ex: &'a Exercise,
        style: &str,
        chapter: &'a ParsedChapter,
        styles: &'a Styles,
        locale: &'a str,
        looks: Arc<Looks>,
    ) -> Sheet<'a> {
        let mut sheet = self.unread(ex, style, chapter, styles, locale, looks);
        sheet.read();
        sheet
    }
    /// The same for what a style alone prints, whatever the exercise holds.
    pub(crate) fn unread<'a>(
        &'a self,
        ex: &'a Exercise,
        style: &str,
        chapter: &'a ParsedChapter,
        styles: &'a Styles,
        locale: &'a str,
        looks: Arc<Looks>,
    ) -> Sheet<'a> {
        let start = chapter.block(ex.start.index).unwrap();
        let style = self.digital.style(Some(&style.to_owned()));
        Sheet {
            ex,
            chapter,
            set: self.settings(style, styles, locale, 0.),
            looks,
            boxes: &styles.settings["calloutStyles"],
            lead: vec![],
            body: vec![],
            banks: vec![],
            solutions: vec![],
            gaps: vec![],
            longest: String::new(),
            bank: ex.kind == Kind::Sort || start.attrs.get("bank").is_some_and(|v| v != "false"),
            example: start.attrs.get("example").is_some_and(|v| v != "false"),
            flat: false,
        }
    }
    /// Title of a list of solutions, for a style or for none.
    pub(crate) fn heading(&self, style: Option<&String>, settings: &Value, locale: &str) -> String {
        let style = style.map_or(&Value::Null, |id| self.digital.style(Some(id)));
        titled(chosen(style, settings, "heading"), locale)
    }
    /// Where the solution of an exercise goes.
    pub(crate) fn placement<'a>(&'a self, ex: &Exercise, styles: &'a Styles) -> &'a str {
        let style = self.digital.style(Some(&ex.style));
        chosen(style, &styles.settings, "placement").as_str().unwrap_or("none")
    }
    pub(crate) fn looks(&self, id: &str, styles: &Styles, locale: &str) -> Result<Looks> {
        let (style, main) = super::settings::dressed(&styles.settings, id);
        Looks::new(&style, styles, &main, self.settings(&style, styles, locale, 0.).suffix())
    }
}

/// A table is measured apart from the surrounding paragraphs. Use the
/// same exercise, order of answers and chip styles for the entire grid.
pub(crate) struct Questions<'a> {
    sheet: Sheet<'a>,
    cursor: Range<usize>,
    /// Private source for typesetting. Published metadata holds only
    /// what the reader may see in this edition.
    pub model: &'a Value,
}
impl<'a> Questions<'a> {
    pub fn table(
        all: &'a Exercises,
        id: BlockId,
        chapter: &'a ParsedChapter,
        styles: &'a Styles,
        flat: bool,
    ) -> Result<Option<Self>> {
        let Some(block) = chapter.block(id.index).filter(|b| b.has_table_gaps()) else { return Ok(None) };
        let Some(ex) = all.at(id) else { return Ok(None) };
        let looks = Arc::new(all.looks(&ex.style, styles, &styles.locale)?);
        let mut sheet = all.sheet(ex, &ex.style, chapter, styles, &styles.locale, looks);
        sheet.flat = flat;
        let cursor =
            sheet.gaps.partition_point(|g| g.block < id.index)..sheet.gaps.partition_point(|g| g.block <= id.index);
        Ok((!cursor.is_empty()).then(|| Self {
            sheet,
            cursor,
            model: block.model.as_deref().expect("a table has a model"),
        }))
    }
    pub fn looks(&self) -> &Arc<Looks> {
        &self.sheet.looks
    }
    /// Each cell uses its own text offsets. Consume the exercise entries
    /// in row order, including multiple gaps in the same cell.
    pub fn cell(&mut self, ctx: &mut dyn Setter, text: Text, style: &ParagraphStyle) -> Result<Text> {
        let mut out = Strip::default();
        let mut result = Ok(());
        out.quote(&text, 0..text.units(), false, |out, span, _, source| {
            if !matches!(&span.role, Inline::Object(name, _) if name.as_ref() == "gap") {
                return false;
            }
            if result.is_ok() {
                result = match self.cursor.next() {
                    Some(n) if self.sheet.ex.kind == Kind::Mark => {
                        self.sheet.mark(out, n, n + 1, &span.marks, source);
                        Ok(())
                    }
                    Some(n) => self.sheet.gap(out, ctx, style, n, &span.marks, source),
                    None => Err(crate::Error::Layout("unindexed question in a table cell".into())),
                };
            }
            true
        });
        result?;
        Ok(out.finish())
    }
}

impl<'a> Sheet<'a> {
    fn block(&self, i: usize) -> &'a Block {
        self.chapter.block(i).unwrap()
    }
    fn id(&self, index: usize) -> BlockId {
        BlockId { index, ..self.ex.start }
    }
    fn read(&mut self) {
        let last = self.ex.end - 1;
        let mut i = self.ex.start.index + 1;
        let mut leading = true;
        while i < last {
            let b = self.block(i);
            match &b.kind {
                // The words of a note are at the foot of the page.
                _ if b.footnote.is_some() => {}
                BlockKind::Begin(name) if matches!(name.as_ref(), "solution" | "hint") => {
                    let end = self.closing(i, last);
                    if name.as_ref() == "solution" {
                        self.solutions.push(i..end);
                    }
                    i = end + 1;
                    continue;
                }
                BlockKind::Directive(name) if name.as_ref() == "bank" => {
                    self.banks.push(i);
                    self.bank = true;
                    leading = false;
                }
                _ => {
                    let gaps = self.gaps.len();
                    for span in b.text.spans.iter() {
                        if let Inline::Object(name, inner) = &span.role
                            && name.as_ref() == "gap"
                        {
                            let (values, right, choice) = options(inner);
                            let at = b.text.original(span.range.start).unwrap_or_default();
                            let ruby = ruby(inner).filter(|_| !choice).map(str::to_owned);
                            self.gaps.push(Gap {
                                block: i,
                                at,
                                values,
                                right,
                                choice,
                                ruby,
                                attrs: span.attrs.clone(),
                            });
                        }
                    }
                    if leading && b.kind == BlockKind::Paragraph && gaps == self.gaps.len() {
                        self.lead.push(i);
                    } else {
                        leading = false;
                        self.body.push(i);
                    }
                }
            }
            i += 1;
        }
        if self.ex.kind == Kind::Open && self.lead.len() > 1 {
            let rest = self.lead.split_off(1);
            self.body.splice(0..0, rest);
        }
        for g in self.gaps.iter().filter(|g| !g.choice) {
            let text = plain(&g.values[g.right[0] - 1]);
            if text.utf16_len() > self.longest.utf16_len() {
                self.longest = text;
            }
        }
    }
    fn closing(&self, start: usize, last: usize) -> usize {
        let mut depth = 0;
        for i in start..last {
            match self.block(i).kind {
                BlockKind::Begin(_) => depth += 1,
                BlockKind::End(_) => {
                    depth -= 1;
                    if depth == 0 {
                        return i;
                    }
                }
                _ => (),
            }
        }
        last - 1
    }

    fn answered(&self, first: bool) -> bool {
        self.set.teacher || self.example && first
    }
    fn chip(&self, name: &str, slot: Option<String>) -> Attributes {
        let mut attrs = Attributes::from([("style".to_owned(), self.looks.id(name))]);
        if let Some(slot) = slot {
            attrs.insert(SLOT.into(), slot);
        }
        attrs
    }
    fn hit(&self, slot: String, first: bool) -> Option<String> {
        (!(self.example && first && !self.set.teacher)).then_some(slot)
    }
    fn blank_word(&self) -> String {
        words(self.set.locale)["exercise"]["blank"].as_str().unwrap_or("blank").to_owned()
    }
    fn wide(&self) -> bool {
        matches!(self.set.lang(), "zh" | "ja")
    }
    fn item(&self, n: usize) -> String {
        if self.set.vertical {
            crate::layout::number(n as i64, "circled-decimal")
        } else {
            format!("{}.", self.set.num(n))
        }
    }
    fn number_bold(&self) -> bool {
        self.set.style["number"]["fontWeight"].as_f64().unwrap_or(700.) >= 600.
    }

    /// A label whose words may be hidden. A hidden answer leaves only the
    /// room it takes, never its letters.
    #[expect(clippy::too_many_arguments)]
    fn field(
        &self,
        out: &mut Strip,
        ctx: &mut dyn Setter,
        style: &ParagraphStyle,
        names: [&str; 2],
        shown: bool,
        label: &str,
        room: Option<&str>,
        slot: Option<String>,
        marks: &Marks,
        at: Range<usize>,
    ) -> Result<()> {
        let mut attrs = self.chip(names[usize::from(shown)], slot);
        let id = &attrs["style"];
        // Its reading stands over the box, also when the answer is hidden.
        let readings = self.readings(ctx, label, id, style)?;
        let bare = readings.is_some().then(|| plain(label));
        let label = bare.as_deref().unwrap_or(label);
        let mut width = 0_f64;
        if let Some(room) = room {
            width = ctx.width(room, id, style)?;
        }
        if !shown {
            width = width.max(ctx.width(label, id, style)?);
            attrs.insert(BLANK.into(), self.blank_word());
            attrs.insert(EDGES.into(), edges(label));
        }
        if let Some(readings) = readings {
            attrs.insert(READINGS.into(), readings);
        }
        if width > 0. {
            attrs.insert(ROOM.into(), width.to_string());
        }
        out.chip(if shown { label } else { "" }, &attrs, marks, at);
        Ok(())
    }

    /// The readings of an answer, as JSON: the width of its
    /// words, then each reading with the start and the width of its base. An
    /// exercise that asks for the characters of a pinyin prints the pinyin.
    fn readings(
        &self,
        ctx: &mut dyn Setter,
        label: &str,
        chip: &str,
        style: &ParagraphStyle,
    ) -> Result<Option<String>> {
        let words = crate::paragraph::chip::label_text(label);
        if !words.spans.iter().any(|s| matches!(s.role, Inline::Ruby(..))) {
            return Ok(None);
        }
        let (mut out, mut at) = (vec![], 0.);
        for (span, base) in words.runs() {
            let width = ctx.width(base, chip, style)?;
            if let Inline::Ruby(reading, _) = &span.role {
                let side = span.attrs.get("pos").or_else(|| span.attrs.get("position"));
                out.push(serde_json::json!([at, width, &**reading, side.is_some_and(|s| s == "under")]));
            }
            at += width;
        }
        Ok(Some(serde_json::json!([at, out]).to_string()))
    }

    /// Part of a block with its gaps and words to mark set.
    fn quote(
        &self,
        out: &mut Strip,
        ctx: &mut dyn Setter,
        style: &ParagraphStyle,
        (block, text): (usize, &Text),
        range: Range<usize>,
        bold: bool,
    ) -> Result<()> {
        let mark = self.ex.kind == Kind::Mark && self.body.contains(&block);
        if !mark && !self.gaps.iter().any(|g| g.block == block) {
            out.append_part(text, range, bold);
            return Ok(());
        }
        let mut result = Ok(());
        let mut slot = if mark {
            self.ex
                .slots
                .iter()
                .position(|s| s.places.first().is_some_and(|p| p.block.index == block))
                .map_or(usize::MAX, |i| i + 1)
        } else {
            0
        };
        out.quote(text, range, bold, |out, span, value, source| {
            if result.is_err() {
                return true;
            }
            if let Inline::Object(name, _) = &span.role
                && name.as_ref() == "gap"
            {
                let Some(n) = self.gaps.iter().position(|g| g.block == block && g.at == source.start) else {
                    return false;
                };
                result = if mark {
                    self.mark(out, n, slot, &span.marks, source);
                    slot += 1;
                    Ok(())
                } else {
                    self.gap(out, ctx, style, n, &span.marks, source)
                };
                return true;
            }
            if !mark || self.flat || !matches!(span.role, Inline::Text | Inline::Mark(_)) {
                return false;
            }
            let mut last = 0;
            let units = |s: &str| s.utf16_len();
            let mut piece = |out: &mut Strip, part: Range<usize>, word: bool| {
                let from = span.range.start + units(&value[..part.start]);
                let to = from + units(&value[part.clone()]);
                if word {
                    let attrs = self.chip("mark-plain", Some(format!("w{slot}")));
                    slot += 1;
                    out.chip(&value[part], &attrs, &span.marks, text.original_range(from..to).unwrap_or_default());
                } else {
                    out.append_part(text, from..to, bold);
                }
            };
            for (i, word) in value.unicode_word_indices() {
                if i > last {
                    piece(out, last..i, false);
                }
                piece(out, i..i + word.len(), true);
                last = i + word.len();
            }
            if last < value.len() {
                piece(out, last..value.len(), false);
            }
            true
        });
        result
    }

    fn mark(&self, out: &mut Strip, n: usize, slot: usize, marks: &Marks, source: Range<usize>) {
        let gap = &self.gaps[n];
        let first = n == 0;
        let start = self.block(self.ex.start.index);
        let look = gap.attrs.get("mark").or_else(|| start.attrs.get("mark")).map_or("circle", |s| s.trim());
        let on = match look {
            "box" => "mark-on-box",
            "underline" => "mark-on-underline",
            "highlight" => "mark-on-highlight",
            _ => "mark-on",
        };
        let name = if self.answered(first) { on } else { "mark-plain" };
        out.chip(&gap.values[0], &self.chip(name, self.hit(format!("w{slot}"), first)), marks, source);
    }

    fn gap(
        &self,
        out: &mut Strip,
        ctx: &mut dyn Setter,
        style: &ParagraphStyle,
        n: usize,
        marks: &Marks,
        source: Range<usize>,
    ) -> Result<()> {
        let gap = &self.gaps[n];
        let shown = self.answered(n == 0);
        let slot = format!("g{}", n + 1);
        if gap.choice {
            let at = source.start;
            out.say(if self.wide() { "（" } else { "(" }, at, false);
            let separator = match self.set.lang() {
                "zh" => "\u{3000}",
                "ja" => "・",
                _ => " / ",
            };
            for (k, value) in gap.values.iter().enumerate() {
                if k > 0 {
                    out.say(separator, at, false);
                }
                let ring = shown && gap.right.contains(&(k + 1));
                let attrs = self
                    .chip(if ring { "choice-ring" } else { "choice" }, self.hit(format!("{slot}o{}", k + 1), n == 0));
                let label = if value.is_empty() { "\u{a0}" } else { value };
                out.chip(label, &attrs, &Marks::default(), source.clone());
            }
            out.say(if self.wide() { "）" } else { ")" }, at, false);
            return Ok(());
        }
        let answer = &gap.values[gap.right[0] - 1];
        let answer = if answer.is_empty() { "\u{a0}" } else { answer };
        let read = gap.ruby.as_deref().unwrap_or(answer);
        let blank = &self.set.style["blank"];
        let extra = || "\u{2003}".repeat(ems(&blank["extra"], self.set.size, 1.5).round().clamp(0., 1000.) as usize);
        let own = gap.attrs.get("width").and_then(|v| leading_number(v)).filter(|n| *n > 0.);
        let room = match (own, blank["width"].as_str().unwrap_or("longest")) {
            (Some(n), _) => Some("\u{2003}".repeat(n.round().min(1000.) as usize)),
            _ if blank["width"].is_object() => None,
            (_, "answer") => Some(plain(answer) + &extra()),
            (_, "longest") => Some(self.longest.clone() + &extra()),
            _ => None,
        };
        let slot = self.hit(slot, n == 0);
        self.field(
            out,
            ctx,
            style,
            ["blank", "blank-answer"],
            shown,
            read,
            room.as_deref(),
            slot,
            &Marks { bold: marks.bold, italic: marks.italic, ..Marks::default() },
            source,
        )
    }

    /// Text of a block that keeps its own style, or None when nothing in
    /// it belongs to the exercise.
    pub fn marks(&self, index: usize) -> bool {
        self.ex.kind == Kind::Mark && self.body.contains(&index) || self.gaps.iter().any(|g| g.block == index)
    }
    pub fn passage(&self, ctx: &mut dyn Setter, index: usize, style: &ParagraphStyle) -> Result<Option<Text>> {
        if !self.marks(index) {
            return Ok(None);
        }
        let b = self.block(index);
        let text = ctx.resolve(self.id(index), b);
        let mut out = Strip::default();
        self.quote(&mut out, ctx, style, (index, &text), 0..text.units(), false)?;
        Ok(Some(out.finish()))
    }

    /// Set the words of one item.
    fn words(
        &self,
        out: &mut Strip,
        ctx: &mut dyn Setter,
        style: &ParagraphStyle,
        block: usize,
        bold: bool,
    ) -> Result<()> {
        let text = ctx.resolve(self.id(block), self.block(block));
        let range = trimmed(&text);
        self.quote(out, ctx, style, (block, &text), range, bold)
    }
    fn paragraphs(&self, out: &mut Vec<Part>, name: &'static str, texts: Vec<(usize, Text, Option<usize>)>) {
        let count = texts.len();
        out.extend(texts.into_iter().enumerate().map(|(i, (index, text, generated))| {
            Part::Text(Box::new(Printed {
                id: self.id(index),
                bank_length: None,
                text,
                looks: self.looks.clone(),
                name,
                first: i == 0,
                last: i + 1 == count,
                generated: generated.map(|ordinal| (ordinal, self.ex.start)),
            }))
        }));
    }
    fn open(&self, out: &mut Vec<Part>, id: BlockId, chosen: &Value, name: &str, more: &[(&str, &str)]) -> Part {
        let mut attrs: Attributes = more.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
        let known =
            chosen.as_str().filter(|id| self.boxes.as_array().is_some_and(|all| all.iter().any(|b| b["id"] == *id)));
        if let Some(id) = known {
            attrs.insert("type".into(), id.into());
        }
        let mut fence = Block::fence("callout", true, attrs);
        if known.is_none() {
            fence.model = Some(self.looks.frame(name).clone());
        }
        out.push(Part::Open(id, Box::new(fence)));
        Part::Close(id, Box::new(Block::fence("callout", false, Attributes::new())))
    }

    fn head(&self) -> (Strip, bool) {
        let start = self.block(self.ex.start.index);
        let style = self.set.style;
        let n = &style["number"];
        let numbered = n["show"] != false && !self.ex.number.is_empty();
        let shaped = n["shape"].as_str().unwrap_or("none") != "none";
        let suffix = n["suffix"].as_str().unwrap_or(if shaped { "" } else { "." });
        let tight = numbered && suffix.ends_with(['、', '。', '，', '．', '：']);
        let mut out = Strip::default();
        let mut count = 0;
        let mut next = |out: &mut Strip| {
            if count > 0 && !(count == 1 && tight) {
                out.say(" ", 0, false);
            }
            count += 1;
        };
        if numbered {
            next(&mut out);
            let label = if n["label"] == true {
                words(self.set.locale)["exercise"]["exercise"].as_str().unwrap_or("Exercise")
            } else {
                n["label"].as_str().unwrap_or("")
            };
            let gap = if label.is_empty() { "" } else { " " };
            let mut attrs = self.chip("number", None);
            attrs.insert(UPRIGHT.into(), "true".into());
            out.chip(&format!("{label}{gap}{}{suffix}", self.ex.number), &attrs, &Marks::default(), 0..0);
        }
        let level = &style["level"];
        let max = level["max"].as_f64().unwrap_or(3.).floor().clamp(1., 1000.) as usize;
        let marks = leading_number(attr(start, "level")).map_or(0, |n| (n.trunc().max(0.) as usize).min(max));
        if marks > 0 {
            next(&mut out);
            let text = level["glyph"].as_str().unwrap_or("●").repeat(marks)
                + &level["empty"].as_str().unwrap_or("○").repeat(max - marks);
            out.chip(&text, &self.chip("level", None), &Marks::default(), 0..0);
        }
        let band = (numbered && shaped).then(|| {
            let text = ems(&style["instruction"]["fontSize"], self.set.size, 1.).max(0.01);
            number_band(
                crate::style::dim(&n["fontSize"], 72., text * self.set.size, text * self.set.size)
                    / (text * self.set.size),
            )
        });
        let icons = if self.flat { "" } else { attr(start, "icon") };
        for name in icons.split_whitespace() {
            let icon = &style["icons"][name];
            let source = if let Some(key) = icon["resourceId"].as_str().filter(|s| !s.is_empty()) {
                ("resource", key)
            } else if let Some(glyph) = icon["glyph"].as_str().filter(|s| !s.is_empty()) {
                ("glyph", glyph)
            } else {
                continue;
            };
            next(&mut out);
            let own = icon["size"].as_f64().filter(|v| *v > 0.);
            let size = own.or(band.map(|b| b.0));
            let drop = band.map_or(0., |(height, drop)| drop - (height - size.unwrap_or(height)) / 2.);
            let mut attrs = Attributes::from([(source.0.to_owned(), source.1.to_owned())]);
            let round = |v: f64| ((v * 1000.).round() / 1000.).to_string();
            if let Some(size) = size {
                attrs.insert("size".into(), round(size));
            }
            if drop > 0. {
                attrs.insert("drop".into(), round(drop));
            }
            if let Some(font) = icon["fontFamily"].as_str() {
                attrs.insert("font".into(), font.into());
            }
            if let Some(ink) = icon["color"]["paletteId"].as_str().or_else(|| icon["color"]["hex"].as_str()) {
                attrs.insert("color".into(), ink.into());
            }
            out.symbol(icon["alt"].as_str().unwrap_or(""), &attrs, 0);
        }
        if let Some(title) = self.ex.title.as_deref().filter(|t| !t.is_empty()) {
            next(&mut out);
            out.say(title, 0, true);
        }
        (out, tight && count == 1)
    }

    /// The exercise as it prints. Its key and worked solution come from
    /// [Self::solution].
    pub fn print(&self, ctx: &mut dyn Setter, ordinals: &mut usize) -> Result<Vec<Part>> {
        let mut out = vec![];
        let start = self.ex.start.index;
        let mut more = vec![];
        if let Some(id) = &self.ex.anchor {
            more.push(("id", id.as_str()));
        }
        let close = self.open(&mut out, self.ex.start, &self.set.style["box"], "frame", &more);
        let bold = self.set.style["instruction"]["bold"] != false;
        let (mut lead, tight) = self.head();
        let ins = self.looks.paragraph("instruction").clone();
        let mut runs = vec![];
        let into_body = self.lead.is_empty()
            && !lead.is_empty()
            && self.body.first().is_some_and(|&i| self.block(i).kind == BlockKind::Paragraph)
            && self.banks.first().is_none_or(|b| *b > self.body[0]);
        if self.lead.is_empty() && !lead.is_empty() && !into_body {
            runs.push((start, std::mem::take(&mut lead).finish(), Some(next(ordinals))));
        }
        for (k, &index) in self.lead.iter().enumerate() {
            let mut line = if k == 0 { std::mem::take(&mut lead) } else { Strip::default() };
            if !line.is_empty() && !tight {
                line.say(" ", 0, false);
            }
            let text = ctx.resolve(self.id(index), self.block(index));
            self.quote(&mut line, ctx, &ins, (index, &text), 0..text.units(), bold)?;
            runs.push((index, line.finish(), None));
        }
        self.paragraphs(&mut out, "instruction", runs);
        if self.bank && self.banks.is_empty() {
            self.word_bank(&mut out, ordinals);
        }
        let head = into_body.then_some((lead, tight));
        self.flow(&mut out, ctx, ordinals, head)?;
        out.push(close);
        Ok(out)
    }

    fn flow(
        &self,
        out: &mut Vec<Part>,
        ctx: &mut dyn Setter,
        ordinals: &mut usize,
        mut head: Option<(Strip, bool)>,
    ) -> Result<()> {
        let mut items = vec![];
        for &i in &self.body {
            // An item that the exercise cannot read is set as written.
            if level(self.block(i)).is_some() && self.ex.reads(self.block(i), &self.set)? {
                items.push(i);
            }
        }
        let questions = if self.ex.kind == Kind::Choice { self.questions() } else { vec![] };
        let mut text = vec![];
        let mut depth = 0usize;
        let mut bank = self.banks.first().copied();
        let plain_style = self.looks.paragraph("text").clone();
        let mut consumed = std::collections::BTreeSet::new();
        for &i in &self.body {
            if bank.is_some_and(|b| i > b) {
                self.paragraphs(out, "text", std::mem::take(&mut text));
                self.word_bank(out, ordinals);
                bank = None;
            }
            let b = self.block(i);
            let first = items.first() == Some(&i);
            let mut group = vec![];
            let taken = match self.ex.kind {
                Kind::Choice => {
                    if let Some(q) = questions.iter().position(|q| q.stem.unwrap_or(q.options[0].0) == i) {
                        self.options(&mut group, ctx, &questions, q, ordinals)?;
                        true
                    } else {
                        questions.iter().any(|q| q.options.iter().any(|(o, _)| *o == i))
                    }
                }
                Kind::TrueFalse if is_task(b).is_some() => {
                    if consumed.is_empty() {
                        self.statements(&mut group, ctx)?;
                    }
                    consumed.insert(i);
                    true
                }
                Kind::Match if items.contains(&i) => {
                    if consumed.is_empty() {
                        self.pairs(&mut group, ctx, &items)?;
                    }
                    consumed.insert(i);
                    true
                }
                Kind::Order if level(b).is_some() => {
                    let top = items.iter().filter_map(|&i| level(self.block(i))).min();
                    let sequence: Vec<_> = items.iter().copied().filter(|&i| level(self.block(i)) == top).collect();
                    if sequence.first() == Some(&i) {
                        self.sequence(&mut group, ctx, &sequence)?;
                    }
                    sequence.contains(&i)
                }
                Kind::Scramble if level(b).is_some() => {
                    if first {
                        self.scramble(&mut group, ctx, &items)?;
                    }
                    true
                }
                Kind::Sort if items.contains(&i) => {
                    if first {
                        self.categories(&mut group, ctx, &items);
                    }
                    true
                }
                Kind::Crossword | Kind::WordSearch | Kind::Arithmetic if items.contains(&i) => {
                    if first && !self.ex.grids.is_empty() {
                        self.grid(&mut group, ctx, &items, ordinals)?;
                    }
                    true
                }
                _ => false,
            };
            if !group.is_empty() || taken {
                if !group.is_empty() {
                    self.paragraphs(out, "text", std::mem::take(&mut text));
                    out.append(&mut group);
                }
                continue;
            }
            match b.kind {
                BlockKind::Begin(_) => depth += 1,
                BlockKind::End(_) => depth = depth.saturating_sub(1),
                _ => (),
            }
            if depth == 0 && b.kind == BlockKind::Paragraph {
                let mut line = Strip::default();
                if let Some((lead, tight)) = head.take() {
                    line = lead;
                    if !tight {
                        line.say(" ", 0, false);
                    }
                }
                let value = ctx.resolve(self.id(i), b);
                self.quote(&mut line, ctx, &plain_style, (i, &value), 0..value.units(), false)?;
                text.push((i, line.finish(), None));
                continue;
            }
            self.paragraphs(out, "text", std::mem::take(&mut text));
            out.push(Part::Authored(i));
            if self.ex.kind == Kind::Open
                && level(b).is_some()
                && let Some(slot) = items.iter().position(|&n| n == i)
                && slot < self.ex.slots.len()
            {
                out.push(Part::Area(self.id(i), slot, false));
            }
        }
        self.paragraphs(out, "text", text);
        if bank.is_some() {
            self.word_bank(out, ordinals);
        }
        if self.ex.kind == Kind::Open && items.is_empty() && !self.ex.slots.is_empty() {
            let at = self.body.last().or(self.lead.last()).copied().unwrap_or(self.ex.start.index);
            out.push(Part::Area(self.id(at), 0, false));
        }
        Ok(())
    }

    fn questions(&self) -> Vec<Question> {
        let mut out: Vec<Question> = vec![];
        let mut current = None;
        for (j, &i) in self.body.iter().enumerate() {
            let b = self.block(i);
            let depth = level(b);
            if let (Some(done), Some(depth)) = (is_task(b), depth) {
                if current != Some(depth) {
                    let stem = j.checked_sub(1).map(|j| self.body[j]).filter(|&p| {
                        let p = self.block(p);
                        is_task(p).is_none() && level(p).is_some_and(|n| n + 1 == depth)
                    });
                    out.push(Question { stem, options: vec![] });
                    current = Some(depth);
                }
                out.last_mut().unwrap().options.push((i, done));
            } else if depth.is_none_or(|n| current.is_some_and(|c| n < c)) {
                current = None;
            }
        }
        out
    }

    fn options(
        &self,
        out: &mut Vec<Part>,
        ctx: &mut dyn Setter,
        questions: &[Question],
        qi: usize,
        ordinals: &mut usize,
    ) -> Result<()> {
        let q = &questions[qi];
        let o = &self.set.style["options"];
        let marker = o["marker"].as_str().unwrap_or("none") != "none";
        let start = self.block(self.ex.start.index);
        let asked = leading_number(attr(start, "columns")).filter(|n| *n >= 1.).map(|n| n as usize);
        let rows = !self.flat && (asked.is_some() || o["layout"] == "row");
        let order = if o["shuffle"] == true {
            Random::new(self.set.seed, self.ex.ordinal, "q", Some(qi)).order(q.options.len(), false)
        } else {
            (0..q.options.len()).collect()
        };
        let shown = self.answered(qi == 0);
        if let Some(stem) = q.stem {
            let n = questions[..=qi].iter().filter(|q| q.stem.is_some()).count();
            let style = self.looks.paragraph("item").clone();
            let mut line = Strip::default();
            line.say(&self.item(n), 0, self.number_bold());
            line.tab(0);
            let text = ctx.resolve(self.id(stem), self.block(stem));
            self.quote(&mut line, ctx, &style, (stem, &text), 0..text.units(), false)?;
            if o["bracket"] == true {
                let end = text.original(text.units()).unwrap_or(0);
                line.say("（", end, false);
                let mut attrs =
                    self.chip(if self.set.teacher { "answer" } else { "icon" }, Some(format!("q{}b", qi + 1)));
                if self.set.teacher {
                    let labels: String = (0..q.options.len())
                        .filter(|&k| q.options[k].1)
                        .map(|k| self.set.label(k, false).trim_end_matches([')', '.', '．', '、']).to_owned())
                        .collect();
                    line.chip(&labels, &attrs, &Marks::default(), end..end);
                } else {
                    let width = ctx.width("\u{2003}\u{2003}", &attrs["style"], &style)?;
                    attrs.insert(ROOM.into(), width.to_string());
                    attrs.insert(BLANK.into(), self.blank_word());
                    line.chip("", &attrs, &Marks::default(), end..end);
                }
                line.say("）", end, false);
            }
            self.paragraphs(out, "item", vec![(stem, line.finish(), None)]);
        }
        let per = asked
            .or_else(|| o["columns"].as_f64().map(|n| n.floor().max(1.) as usize))
            .unwrap_or(q.options.len())
            .clamp(1, 6);
        let name = if rows {
            ["row-1", "row-2", "row-3", "row-4", "row-5", "row-6"][per - 1]
        } else if q.stem.is_some() {
            "option-under"
        } else {
            "option"
        };
        let style = self.looks.paragraph(name).clone();
        let mut lines = vec![];
        for (row, items) in order.chunks(if rows { per } else { 1 }).enumerate() {
            let several = items.len() > 1;
            let position = row * if rows { per } else { 1 };
            let own = q.options[position].0;
            let mut line = if several { Strip::detached() } else { Strip::default() };
            for (j, &k) in items.iter().enumerate() {
                let pos = position + j;
                let (block, right) = q.options[k];
                if j > 0 {
                    line.tab(0);
                }
                let slot = || self.hit(format!("q{}o{}", qi + 1, pos + 1), qi == 0);
                let label = self.set.label(pos, false);
                if marker {
                    let name = if shown && right { "tick-on" } else { "tick" };
                    line.chip("\u{a0}", &self.chip(name, slot()), &Marks::default(), 0..0);
                    line.say(" ", 0, false);
                }
                if !label.is_empty() {
                    if marker {
                        line.say(&label, 0, false);
                    } else {
                        let name = if shown && right { "choice-ring" } else { "choice" };
                        line.chip(&label, &self.chip(name, slot()), &Marks::default(), 0..0);
                    }
                }
                if marker || !label.is_empty() {
                    if rows { line.say("\u{a0}", 0, false) } else { line.tab(0) }
                }
                if block == own {
                    self.words(&mut line, ctx, &style, block, false)?;
                } else {
                    self.borrow(&mut line, ctx, &style, block)?;
                }
            }
            lines.push((own, line.finish(), several.then(|| next(ordinals))));
        }
        self.paragraphs(out, name, lines);
        Ok(())
    }

    /// Words of another block, which keep no place in this one.
    fn borrow(&self, line: &mut Strip, ctx: &mut dyn Setter, style: &ParagraphStyle, block: usize) -> Result<()> {
        let mut other = Strip::detached();
        self.words(&mut other, ctx, style, block, false)?;
        line.append(&other.finish());
        Ok(())
    }

    fn statements(&self, out: &mut Vec<Part>, ctx: &mut dyn Setter) -> Result<()> {
        let config = &self.set.style["trueFalse"];
        let [t, f] = &self.ex.truth;
        let before = config["place"] == "start";
        let style = self.looks.paragraph("statement").clone();
        let mut lines = vec![];
        for (k, &index) in self.body.iter().filter(|&&i| is_task(self.block(i)).is_some()).enumerate() {
            let right = is_task(self.block(index)) == Some(true);
            let shown = self.answered(k == 0);
            let slot = format!("tf{}", k + 1);
            let end = self.block(index).text.original(self.block(index).text.units()).unwrap_or(0);
            let marks = |line: &mut Strip, ctx: &mut dyn Setter, at: usize| -> Result<()> {
                if config["look"] == "bracket" {
                    let widest = if t.utf16_len() > f.utf16_len() { t } else { f };
                    line.say(if self.wide() { "（" } else { "(" }, at, false);
                    self.field(
                        line,
                        ctx,
                        &style,
                        ["icon", "answer"],
                        shown,
                        if right { t } else { f },
                        Some(&format!("{widest}\u{2003}")),
                        self.hit(slot.clone(), k == 0),
                        &Marks::default(),
                        at..at,
                    )?;
                    line.say(if self.wide() { "）" } else { ")" }, at, false);
                    return Ok(());
                }
                for (i, (label, on)) in [(t, right), (f, !right)].into_iter().enumerate() {
                    line.say(&format!("{}{label}\u{a0}", ["", "\u{2003}"][i]), at, false);
                    let name = if shown && on { "tick-on" } else { "tick" };
                    let slot = self.hit(format!("{slot}{}", ["t", "f"][i]), k == 0);
                    line.chip("\u{a0}", &self.chip(name, slot), &Marks::default(), at..at);
                }
                Ok(())
            };
            let mut line = Strip::default();
            line.say(&self.item(k + 1), 0, false);
            line.tab(0);
            if before {
                marks(&mut line, ctx, 0)?;
                line.say(" ", 0, false);
            }
            self.words(&mut line, ctx, &style, index, false)?;
            if !before {
                line.tab(end);
                marks(&mut line, ctx, end)?;
            }
            lines.push((index, line.finish(), None));
        }
        self.paragraphs(out, "statement", lines);
        Ok(())
    }

    /// Both sides of a pair as ranges of its text.
    pub fn sides(text: &Text) -> Option<[Range<usize>; 2]> {
        let (at, len) = ["->", "→", "⟶"].iter().find_map(|s| text.value.find(s).map(|at| (at, s.len())))?;
        let units = |s: &str| s.utf16_len();
        let value = &text.value;
        let all = trimmed(text);
        let left = units(value[..at].trim_end());
        let right = units(value) - units(value[at + len..].trim_start());
        Some([all.start..left.max(all.start), right.min(all.end)..all.end])
    }

    /// The name of an answer of the second column when the style has none for
    /// options. Without the lines of a page a number would name both columns.
    fn side(&self, k: usize, bare: bool) -> String {
        if !self.flat {
            return self.set.num(k + 1);
        }
        format!("{}{}", crate::layout::number(k as i64 + 1, "alpha-lower"), if bare { "" } else { ")" })
    }

    fn pairs(&self, out: &mut Vec<Part>, ctx: &mut dyn Setter, items: &[usize]) -> Result<()> {
        if !self.flat && self.set.style["match"]["look"] != "letters" {
            if !self.ex.grids.is_empty() {
                out.push(Part::Grid(self.drawn_id()));
            }
            return Ok(());
        }
        let style = self.looks.paragraph("pairs").clone();
        let mut pairs = vec![];
        for &i in items {
            let text = ctx.resolve(self.id(i), self.block(i));
            if let Some(sides) = Self::sides(&text) {
                pairs.push((i, text, sides));
            }
        }
        let start = self.block(self.ex.start.index);
        let order: Vec<_> = if attr(start, "shuffle") == "false" {
            (0..pairs.len()).collect()
        } else {
            Random::new(self.set.seed, self.ex.ordinal, "match", None).order(pairs.len(), true)
        };
        let lefts: Vec<_> = (0..pairs.len()).filter(|&i| !pairs[i].2[0].is_empty()).collect();
        let mut lines = vec![];
        for (row, &right) in order.iter().enumerate() {
            let left = lefts.get(row).copied();
            let own = left.unwrap_or(row);
            let mut line = Strip::default();
            if let Some(k) = left {
                let (index, text, sides) = &pairs[k];
                line.say(&format!("{} ", self.item(row + 1)), 0, false);
                self.quote(&mut line, ctx, &style, (*index, text), sides[0].clone(), false)?;
                line.say(" ", 0, false);
                let position = order.iter().position(|&n| n == k).unwrap_or(0);
                let label = self.set.label(position, true);
                let label = if label.is_empty() { self.side(position, true) } else { label };
                self.field(
                    &mut line,
                    ctx,
                    &style,
                    ["blank", "blank-answer"],
                    self.answered(row == 0),
                    &label,
                    Some("\u{2003}\u{2003}"),
                    self.hit(format!("p{}", row + 1), row == 0),
                    &Marks::default(),
                    0..0,
                )?;
            }
            line.tab(0);
            let label = self.set.label(row, false);
            let label = if label.is_empty() { self.side(row, false) } else { label };
            line.say(&format!("{label} "), 0, false);
            let (index, text, sides) = &pairs[right];
            if right == own {
                self.quote(&mut line, ctx, &style, (*index, text), sides[1].clone(), false)?;
            } else {
                let mut other = Strip::detached();
                self.quote(&mut other, ctx, &style, (*index, text), sides[1].clone(), false)?;
                line.append(&other.finish());
            }
            lines.push((pairs[own].0, line.finish(), None));
        }
        self.paragraphs(out, "pairs", lines);
        Ok(())
    }

    fn sequence(&self, out: &mut Vec<Part>, ctx: &mut dyn Setter, items: &[usize]) -> Result<()> {
        let start = self.block(self.ex.start.index);
        let order: Vec<_> = if attr(start, "shuffle") == "false" {
            (0..items.len()).collect()
        } else {
            Random::new(self.set.seed, self.ex.ordinal, "order", None).order(items.len(), true)
        };
        let style = self.looks.paragraph("item").clone();
        let mut lines = vec![];
        for (position, &k) in order.iter().enumerate() {
            let own = items[position];
            let mut line = Strip::default();
            self.field(
                &mut line,
                ctx,
                &style,
                ["rank", "rank-answer"],
                self.answered(k == 0),
                &self.set.num(k + 1),
                None,
                self.hit(format!("o{}", position + 1), k == 0),
                &Marks::default(),
                0..0,
            )?;
            line.tab(0);
            if k == position {
                self.words(&mut line, ctx, &style, own, false)?;
            } else {
                self.borrow(&mut line, ctx, &style, items[k])?;
            }
            lines.push((own, line.finish(), None));
        }
        self.paragraphs(out, "item", lines);
        Ok(())
    }

    fn scramble(&self, out: &mut Vec<Part>, ctx: &mut dyn Setter, items: &[usize]) -> Result<()> {
        let style = self.looks.paragraph("item").clone();
        for (k, &index) in items.iter().enumerate() {
            let text = ctx.resolve(self.id(index), self.block(index));
            let slashes = text.value.contains('/');
            let pieces = split(&text, 0..text.units(), |c| if slashes { c == '/' } else { c.is_whitespace() });
            let order = Random::new(self.set.seed, self.ex.ordinal, "scramble", Some(k)).order(pieces.len(), true);
            let mut line = Strip::default();
            line.say(&self.item(k + 1), 0, false);
            line.tab(0);
            for (position, &j) in order.iter().enumerate() {
                if position > 0 {
                    line.say(" / ", 0, false);
                }
                self.quote(&mut line, ctx, &style, (index, &text), pieces[j].clone(), false)?;
            }
            self.paragraphs(out, "item", vec![(index, line.finish(), None)]);
            if k < self.ex.slots.len() {
                out.push(Part::Area(self.id(index), k, self.example && k == 0));
            }
        }
        Ok(())
    }

    fn categories(&self, out: &mut Vec<Part>, ctx: &mut dyn Setter, items: &[usize]) {
        let Some(&first) = items.first() else { return };
        let count = items.len().min(4).to_string();
        let attrs = Attributes::from([("count".to_owned(), count)]);
        out.push(Part::Open(self.id(first), Box::new(Block::fence("columns", true, attrs))));
        for (k, &index) in items.iter().enumerate() {
            let text = ctx.resolve(self.id(index), self.block(index));
            let end = text.value.find([':', '：']).unwrap_or(text.value.len());
            let end = text.value[..end].trim_end().utf16_len();
            let mut line = Strip::default();
            line.append_part(&text, trimmed(&text).start..end, true);
            self.paragraphs(out, "instruction", vec![(index, line.finish(), None)]);
            out.push(Part::Area(self.id(index), k, false));
        }
        out.push(Part::Close(self.id(first), Box::new(Block::fence("columns", false, Attributes::new()))));
    }

    /// Drawn parts follow the instruction in reading order.
    fn drawn_id(&self) -> BlockId {
        self.id(self.lead.last().copied().unwrap_or(self.ex.start.index))
    }

    fn grid(&self, out: &mut Vec<Part>, ctx: &mut dyn Setter, items: &[usize], ordinals: &mut usize) -> Result<()> {
        out.push(Part::Grid(self.drawn_id()));
        let grid = &self.ex.grids[0];
        let start = self.block(self.ex.start.index);
        if self.ex.kind == Kind::Crossword {
            let style = self.looks.paragraph("key").clone();
            let mut lines = vec![];
            let mut across = None;
            for clue in &grid.clues {
                let index = clue.block.index;
                if across != Some(clue.across) {
                    across = Some(clue.across);
                    let name = if clue.across { "across" } else { "down" };
                    let mut line = Strip::detached();
                    line.say(words(self.set.locale)[name].as_str().unwrap_or(name), 0, true);
                    lines.push((index, line.finish(), Some(next(ordinals))));
                }
                let mut line = Strip::default();
                line.say(&clue.number, 0, true);
                line.tab(0);
                let text = ctx.resolve(clue.block, self.block(index));
                if let Some(at) = text.value.find([':', '：']) {
                    let units = |s: &str| s.utf16_len();
                    let rest = &text.value[at..];
                    let rest = &rest[rest.chars().next().map_or(0, char::len_utf8)..];
                    let from = units(&text.value) - units(rest.trim_start());
                    let end = trimmed(&text).end;
                    self.quote(&mut line, ctx, &style, (index, &text), from.min(end)..end, false)?;
                }
                lines.push((index, line.finish(), None));
            }
            self.paragraphs(out, "key", lines);
        } else if self.ex.kind == Kind::WordSearch && !start.attrs.contains_key("hidden") {
            self.search_words(out, items, ordinals);
        }
        Ok(())
    }

    /// Where the solution goes, and whether it prints the worked steps.
    pub fn placement(&self) -> &'a str {
        self.solution_setting("placement").as_str().unwrap_or("none")
    }
    fn solution_setting(&self, name: &str) -> &'a Value {
        chosen(self.set.style, self.set.cfg, name)
    }
    /// Title of a list of solutions.
    pub fn heading(&self) -> String {
        titled(self.solution_setting("heading"), self.set.locale)
    }
    /// Open the box that lists the solutions of several exercises.
    pub fn list(&self, out: &mut Vec<Part>, at: BlockId, title: &str) -> Part {
        let title = [("title", title)];
        let more: &[_] = if title[0].1.is_empty() { &[] } else { &title };
        self.open(out, at, self.solution_setting("box"), "solution-list", more)
    }

    /// The lines of an exercise in the solutions of the whole book: its
    /// number, its key and its worked solution as plain text.
    pub fn summary(
        &self,
        at: BlockId,
        title: Option<&str>,
        (number, key, solution): (&str, &String, &[String]),
        ordinals: &mut usize,
        out: &mut Vec<Printed>,
    ) {
        let mut add = |line: Strip| {
            out.push(Printed {
                id: at,
                bank_length: None,
                text: line.finish(),
                looks: self.looks.clone(),
                name: "key",
                first: out.is_empty(),
                last: false,
                generated: Some((next(ordinals), at)),
            });
        };
        if let Some(title) = title.filter(|t| !t.is_empty()) {
            let mut line = Strip::detached();
            line.say(title, 0, true);
            add(line);
        }
        let worked = if self.solution_setting("layout") == "compact" { &[][..] } else { solution };
        let lines = std::iter::once(key).chain(worked).filter(|s| !s.is_empty());
        for (i, text) in lines.enumerate() {
            let mut line = Strip::detached();
            if i == 0 {
                line.say(&format!("{number}{}", self.suffix()), 0, self.number_bold());
            }
            line.tab(0);
            line.say(text, 0, false);
            add(line);
        }
    }
    /// What follows the number in a list of solutions.
    fn suffix(&self) -> &str {
        let n = &self.set.style["number"];
        let shaped = n["shape"].as_str().unwrap_or("none") != "none";
        n["suffix"].as_str().or(if shaped { None } else { Some(".") }).filter(|s| !s.is_empty()).unwrap_or(".")
    }

    fn key(&self, ctx: &mut dyn Setter, out: &mut Strip) -> Result<()> {
        let style = self.looks.paragraph("key").clone();
        let separator = if self.set.lang() == "ar" { "؛ " } else { " · " };
        if self.ex.kind == Kind::Choice {
            let questions = self.questions();
            if let [q] = questions.as_slice()
                && self.set.style["options"]["labels"] != "none"
                && let [slot] = self.ex.slots.as_slice()
                && let [right] = slot.correct.as_slice()
                && let Some(k) = q.options.iter().position(|(_, right)| *right)
            {
                out.say(&format!("{} ", self.set.label(right - 1, false)), 0, false);
                return self.words(out, ctx, &style, q.options[k].0, false);
            }
        }
        for (i, value) in self.ex.keys.iter().enumerate() {
            if i > 0 {
                out.say(separator, 0, false);
            }
            out.say(value, 0, false);
        }
        Ok(())
    }

    /// The key and the worked solution. In a list, each one opens with the
    /// number of its exercise and takes the address of the list.
    pub fn solution(
        &self,
        ctx: &mut dyn Setter,
        ordinals: &mut usize,
        list: Option<BlockId>,
        out: &mut Vec<Part>,
    ) -> Result<()> {
        let mut key = Strip::detached();
        self.key(ctx, &mut key)?;
        let mut worked = vec![];
        if self.solution_setting("layout") != "compact" {
            worked.extend(self.solutions.iter().flat_map(|r| r.start + 1..r.end));
        }
        if key.is_empty() && worked.is_empty() {
            return Ok(());
        }
        let style = self.looks.paragraph("key").clone();
        let mut line = if self.flat { Strip::default() } else { Strip::detached() };
        if list.is_some() && !self.ex.number.is_empty() {
            line.say(&format!("{}{}", self.ex.number, self.suffix()), 0, self.number_bold());
            line.tab(0);
        }
        let at = list.map_or_else(|| self.solutions.first().map_or(self.ex.end - 1, |r| r.start), |id| id.index);
        let mut lead = vec![];
        if key.is_empty()
            && let Some(&first) = worked.first()
            && self.block(first).kind == BlockKind::Paragraph
        {
            worked.remove(0);
            let text = ctx.resolve(self.id(first), self.block(first));
            self.quote(&mut line, ctx, &style, (first, &text), 0..text.units(), false)?;
            // A flowing review can attach its generated number to
            // the actual solution paragraph, even in a list of keys.
            if self.flat {
                lead.push((first, line.finish(), None));
            } else {
                lead.push((at, line.finish(), Some(next(ordinals))));
            }
        } else if !key.is_empty() || !line.is_empty() {
            line.append(&key.finish());
            lead.push((at, line.finish(), Some(next(ordinals))));
        }
        self.paragraphs(out, "key", lead);
        let mut text = vec![];
        let name = if list.is_some() { "key" } else { "text" };
        for index in worked {
            if self.block(index).kind == BlockKind::Paragraph {
                let value = ctx.resolve(self.id(index), self.block(index));
                if list.is_some() {
                    let mut line = if self.flat { Strip::default() } else { Strip::detached() };
                    line.tab(0);
                    line.append(&value);
                    if self.flat {
                        text.push((index, line.finish(), None));
                    } else {
                        text.push((at, line.finish(), Some(next(ordinals))));
                    }
                } else {
                    text.push((index, value, None));
                }
                continue;
            }
            self.paragraphs(out, name, std::mem::take(&mut text));
            out.push(Part::Authored(index));
        }
        self.paragraphs(out, name, text);
        Ok(())
    }

    /// The solution in a box inside the exercise, before its end.
    pub fn enclosed(&self, ctx: &mut dyn Setter, ordinals: &mut usize, out: &mut Vec<Part>) -> Result<()> {
        let turn = [("turn", "180")];
        let more: &[_] = if self.placement() == "inverted" { &turn } else { &[] };
        let at = self.solutions.first().map_or(self.ex.end - 1, |r| r.start);
        let end = out.pop();
        let mark = out.len();
        let close = self.open(out, self.id(at), self.solution_setting("box"), "solution", more);
        let first = out.len();
        self.solution(ctx, ordinals, None, out)?;
        if out.len() == first {
            out.truncate(mark);
        } else {
            out.push(close);
        }
        out.extend(end);
        Ok(())
    }
}

fn chosen<'a>(style: &'a Value, config: &'a Value, name: &str) -> &'a Value {
    let own = &style["solutions"][name];
    if own.is_null() { &config["exercises"]["solutions"][name] } else { own }
}
fn titled(own: &Value, locale: &str) -> String {
    own.as_str().or_else(|| words(locale)["solutions"].as_str()).unwrap_or("Solutions").to_owned()
}
fn next(ordinals: &mut usize) -> usize {
    *ordinals += 1;
    *ordinals
}
pub(super) fn leading_number(s: &str) -> Option<f64> {
    let s = s.trim();
    let end = s.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(s.len());
    s[..end].parse().ok()
}
