//! The index at the back of a book. Its entries are read from the marks of
//! the text once. Each pass gives them the pages where those marks fell.
mod entries;
mod groups;
mod pages;
mod row;
mod words;
use super::places::Folio;
use crate::{
    BlockId, Inline, Parser,
    language::collate::japanese,
    markup::{Annotation, Text},
};
pub(super) use entries::Index;
pub(super) use pages::{Use, locators};
pub(super) use row::remeasure;
#[cfg(feature = "publication")]
pub(crate) use row::{Format, IndexRow};
use serde_json::Value;
use std::sync::Arc;
pub(super) use words::{Words, labels};

/// One mark of the text, taken apart.
pub(super) struct Mark {
    pub block: BlockId,
    /// Its place among the marks of its block.
    number: usize,
    /// Position in its chapter of the character it stands at.
    pub anchor: i64,
    /// Position in its chapter of the mark itself.
    pub start: i64,
    /// It follows that character on its line.
    pub follows: bool,
    pub index: Arc<str>,
    /// The entry it belongs to, from the main one down.
    pub path: Vec<String>,
    sort: Option<String>,
    reading: Option<String>,
    /// The reading that its ruby gives, which files Japanese entries only.
    ruby: Option<String>,
    pub see: Option<String>,
    pub also: Option<String>,
    pub main: bool,
    end: Option<End>,
}

#[derive(Clone, Copy, PartialEq)]
enum End {
    Start,
    Close,
}

/// The levels of `Heart!valves`.
fn levels(term: &str) -> impl Iterator<Item = String> {
    term.split('!').map(collapsed).filter(|s| !s.is_empty())
}

fn collapsed(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The kana its ruby gives a marked text. A character without any leaves
/// the entry without a reading.
fn ruby(text: &crate::markup::Text) -> Option<String> {
    let mut found = false;
    let mut out = String::new();
    for (span, part) in text.runs() {
        let Inline::Ruby(reading, _) = &span.role else {
            out.push_str(part);
            continue;
        };
        found = true;
        let kana: String = reading.chars().filter(|c| !c.is_whitespace() && *c != '|').collect();
        if !japanese::is_kana(&kana) {
            return None;
        }
        out.push_str(&kana);
    }
    let out = collapsed(&out);
    (found && !out.is_empty() && !japanese::has_ideographs(&out)).then_some(out)
}

/// Whether a mark of the index has no words to list.
pub(crate) fn names_nothing(a: &Annotation, config: &Value) -> bool {
    let any = |key: &str| a.attrs.get(key).is_some_and(|s| levels(s).next().is_some());
    a.name.as_ref() == "index" && !any("term") && !any("sub") && collapsed(&visible(a, config).value).is_empty()
}

/// The words of a mark without the signs of their markup.
fn visible(a: &Annotation, config: &Value) -> Text {
    Parser::term(&a.label.replace("\\[", "[").replace("\\]", "]"), config)
}

/// What a mark prints, as one line.
pub(super) fn words(a: &Annotation, config: &Value) -> String {
    collapsed(&visible(a, config).value).trim().to_owned()
}

/// The entry that a mark names, from the main one down.
#[cfg(feature = "publication")]
pub(crate) fn path(a: &Annotation, config: &Value) -> Vec<String> {
    Mark::read((BlockId::default(), 0), 0, a, config).path
}

impl Mark {
    pub fn read((block, number): (BlockId, usize), base: i64, a: &Annotation, config: &Value) -> Self {
        let get = |key: &str| a.attrs.get(key).map(|s| s.trim()).filter(|s| !s.is_empty()).map(str::to_owned);
        let mut path: Vec<_> = levels(a.attrs.get("term").map_or("", String::as_str)).collect();
        let reading = get("yomi").or_else(|| get("reading"));
        let mut kana = None;
        if !a.label.is_empty() {
            let visible = visible(a, config);
            let plain = collapsed(&visible.value);
            let sub = a.attrs.get("sub").is_some_and(|s| levels(s).next().is_some());
            if path.is_empty() && !plain.is_empty() {
                path.push(plain.clone());
            }
            if reading.is_none() && !sub && path.last() == Some(&plain) {
                kana = ruby(&visible);
            }
        }
        path.extend(levels(a.attrs.get("sub").map_or("", String::as_str)));
        Self {
            block,
            number,
            anchor: base + a.anchor,
            start: base + a.range.start,
            follows: a.anchor < a.range.start,
            index: a.attrs.get("index").map_or("", |s| s.trim()).into(),
            path,
            sort: get("sort"),
            reading,
            ruby: kana,
            see: get("see"),
            also: get("seealso"),
            main: a.attrs.get("main").is_some_and(|v| v != "false"),
            end: match a.attrs.get("range").map(String::as_str) {
                Some("start") => Some(End::Start),
                Some("end") => Some(End::Close),
                _ => None,
            },
        }
    }

    /// Name of the anchor its page number leads to.
    pub fn target(&self) -> String {
        if self.block == BlockId::ELSEWHERE {
            // The longer book has only its page.
            return format!("index-mark-page-{}", self.number);
        }
        target(self.block, self.number)
    }
}

/// The marks of a longer book with their folios. Those whose page is not
/// known yet have none.
pub(super) fn given(marks: &[crate::book_context::Mark]) -> (Vec<Mark>, Vec<Option<Folio>>) {
    let read = |m: &crate::book_context::Mark| {
        let folio = m.place.page.map(|page| Folio {
            page,
            label: m.place.label.clone().unwrap_or_default(),
            format: m.place.format.clone(),
        });
        let mark = Mark {
            block: BlockId::ELSEWHERE,
            number: m.place.page.unwrap_or(0),
            anchor: 0,
            start: 0,
            follows: false,
            index: m.index.clone(),
            path: m.path.clone(),
            sort: m.sort.clone(),
            reading: m.reading.clone(),
            ruby: m.ruby.clone(),
            see: m.see.clone(),
            also: m.also.clone(),
            main: m.main,
            end: m.opens.map(|opens| if opens { End::Start } else { End::Close }),
        };
        (mark, folio)
    };
    marks.iter().map(read).unzip()
}

/// Name of the anchor of a mark, by its place among those of its block. A
/// block can cross pages, so each one is a place of its own.
pub(crate) fn target(block: BlockId, number: usize) -> String {
    let (chapter, block) = (block.chapter + 1, block.index + 1);
    match number {
        0 => format!("index-mark-{chapter}-{block}"),
        n => format!("index-mark-{chapter}-{block}-{}", n + 1),
    }
}

pub(super) type Folios = [Option<Folio>];

#[cfg(test)]
mod tests;
