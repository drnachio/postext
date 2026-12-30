//! Guide words: the first and the last title of a level, or headword of a
//! passage, that begin on a page. A page where none begins repeats the last
//! one before it in its chapter.
use super::{Piece, field, pieces};
use crate::{
    Block, BlockId, BlockKind, Page, Styles,
    layout::Plan,
    markup::{Inline, Text},
    math::numbering::heading_style,
};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

#[derive(PartialEq)]
enum Kind {
    Title(u8),
    Passage(String),
}

fn kind(key: &str) -> Kind {
    match key.as_bytes() {
        [b'h' | b'H', n @ b'1'..=b'6'] => Kind::Title(n - b'0'),
        _ => Kind::Passage(key.to_owned()),
    }
}

/// The guide words that the running heads of an edition ask for.
fn keys(styles: &Styles) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut read = |slot: &Value| {
        for e in slot["elements"].as_array().into_iter().flatten() {
            for text in [field(e), e["link"].as_str().unwrap_or_default()] {
                pieces(text, |piece| {
                    if let Piece::Field(name) = piece
                        && let Some(key) = name.strip_prefix("firstMark.").or_else(|| name.strip_prefix("lastMark."))
                        && !out.iter().any(|k| k == key)
                    {
                        out.push(key.to_owned());
                    }
                });
            }
        }
    };
    super::policies(&styles.settings).for_each(&mut read);
    out
}

/// Whether moving a paragraph to another page can change a running head.
pub(in crate::layout) fn used(styles: &Styles) -> bool {
    !keys(styles).is_empty()
}

/// The bold words a paragraph opens with, without the stop that ends them.
pub(in crate::layout) fn headword(text: &Text) -> String {
    let mut out = String::new();
    for s in text.spans.iter() {
        if matches!(s.role, Inline::Math(_) | Inline::Object(..)) {
            break;
        }
        let at = |unit| crate::source::byte_of(&text.value, unit).unwrap_or(text.value.len());
        let word = &text.value[at(s.range.start)..at(s.range.end)];
        if !s.marks.bold {
            if out.is_empty() && word.trim().is_empty() {
                continue;
            }
            break;
        }
        out.push_str(word);
    }
    let words: Vec<_> = out.split_whitespace().collect();
    words.join(" ").trim_end_matches([' ', '.', ',', ':', ';']).to_owned()
}

#[derive(Default)]
pub(in crate::layout) struct Marks {
    keys: Vec<String>,
    /// The words of the blocks that have some, with the index of their key.
    words: BTreeMap<BlockId, (usize, Arc<str>)>,
    now: Vec<Arc<str>>,
    chapter: usize,
}

/// The first and last word of each key on one page.
#[derive(Clone, Default)]
pub(in crate::layout) struct Words(Vec<(String, [Arc<str>; 2])>);

impl Words {
    pub fn field(&self, name: &str) -> Option<&str> {
        let (key, last) = match name.strip_prefix("firstMark.") {
            Some(key) => (key, 0),
            None => (name.strip_prefix("lastMark.")?, 1),
        };
        Some(self.0.iter().find(|(k, _)| k == key).map_or("", |(_, words)| words[last].as_ref()))
    }
}

impl Marks {
    pub fn new(plan: &Plan<'_>) -> Self {
        let keys = keys(plan.styles);
        if keys.is_empty() {
            return Self::default();
        }
        let kinds: Vec<_> = keys.iter().map(|k| kind(k)).collect();
        let mut words = BTreeMap::new();
        for (chapter, c) in plan.chapters.iter().enumerate() {
            let mut passages: Vec<&str> = vec![];
            for index in 0..c.len() {
                let Some(b) = c.block(index) else { break };
                let id = BlockId { chapter, index };
                let (wanted, word): (_, Arc<str>) = match &b.kind {
                    BlockKind::Begin(name) if name.as_ref() == "paragraphs" => {
                        passages.push(b.attrs.get("style").map_or("", String::as_str));
                        continue;
                    }
                    BlockKind::End(name) if name.as_ref() == "paragraphs" => {
                        passages.pop();
                        continue;
                    }
                    BlockKind::Heading(level) if runs(plan.styles, b) => {
                        let title = crate::markup::part::printable(plan.outline.title(id, b));
                        (Kind::Title(*level), crate::markup::part::continuous(&title.value))
                    }
                    BlockKind::Paragraph => {
                        let Some(style) = passages.last() else { continue };
                        (Kind::Passage((*style).to_owned()), headword(&b.text).into())
                    }
                    _ => continue,
                };
                if !word.is_empty()
                    && let Some(at) = kinds.iter().position(|k| *k == wanted)
                {
                    words.insert(id, (at, word));
                }
            }
        }
        Self { now: vec![Arc::default(); keys.len()], keys, words, chapter: 0 }
    }

    /// The words of the next page. They are not taken from the chapter before.
    pub fn page(&mut self, page: &Page, chapter: Option<usize>) -> Words {
        let own = chapter.or_else(|| page.fragments.first().map(|f| f.block.chapter)).unwrap_or(self.chapter);
        if std::mem::replace(&mut self.chapter, own) != own {
            self.now.fill(Arc::default());
        }
        let mut found: Vec<[Arc<str>; 2]> = self.now.iter().map(|w| [w.clone(), w.clone()]).collect();
        if page.composed.is_none() && !self.words.is_empty() {
            let mut open = vec![false; found.len()];
            for f in page.fragments.iter().filter(|f| !f.floating && f.first_line == 0) {
                let Some((at, word)) = self.words.get(&f.block) else { continue };
                if !std::mem::replace(&mut open[*at], true) {
                    found[*at][0] = word.clone();
                }
                found[*at][1] = word.clone();
                self.now[*at] = word.clone();
            }
        }
        Words(self.keys.iter().cloned().zip(found).collect())
    }
}

/// A plate names no page.
fn runs(styles: &Styles, b: &Block) -> bool {
    heading_style(b, &styles.settings).is_none_or(|(_, named)| named["runningChapter"] != false)
}
