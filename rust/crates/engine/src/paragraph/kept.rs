//! Texts already set: cells of a table, captions, labels, rows of a design
//! and paragraphs in the frames of a composed page. A revision asks for
//! nearly all of them again.
use super::{Label, Line, Measures, Paragraph};
use crate::{ParagraphStyle, markup::Text};
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    ops::Range,
    sync::Arc,
};

/// How a text is set in its measure.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Text,
    /// A row of a design, with the places where it parts.
    Rows,
    /// The space between a mark and its words.
    Cell(f64),
    Legend(Option<Label>),
    Strip(Option<Label>),
    /// A row of a list of contents, in one of the looks known.
    Contents(usize),
}

#[derive(Clone, Copy)]
pub(super) struct Key<'a> {
    pub text: &'a Text,
    pub length: usize,
    pub style: &'a ParagraphStyle,
    pub measures: &'a Measures<'a>,
    pub kind: Kind,
    /// The folio and the second line of a row of a list.
    pub more: [Option<&'a Arc<str>>; 2],
}

impl Key<'_> {
    fn hash(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.text.value.hash(&mut h);
        self.length.hash(&mut h);
        self.more.hash(&mut h);
        self.measures.looseness.hash(&mut h);
        for x in self.measures.widths.iter().chain(self.measures.indents) {
            x.to_bits().hash(&mut h);
        }
        h.finish()
    }
}

/// Measures of its own, as the lines of a text can be asked for again.
struct Lines {
    widths: Box<[f64]>,
    indents: Box<[f64]>,
    avoid: Box<[u32]>,
    looseness: i32,
    whole_words: bool,
}

impl Lines {
    fn new(m: &Measures<'_>) -> Self {
        let Measures { widths, indents, avoid_hyphens, looseness, whole_words } = *m;
        Self { widths: widths.into(), indents: indents.into(), avoid: avoid_hyphens.into(), looseness, whole_words }
    }
    fn same(&self, m: &Measures<'_>) -> bool {
        let same =
            |a: &[f64], b: &[f64]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits());
        same(&self.widths, m.widths)
            && same(&self.indents, m.indents)
            && *self.avoid == *m.avoid_hyphens
            && self.looseness == m.looseness
            && self.whole_words == m.whole_words
    }
}

struct Entry<T> {
    text: Text,
    length: usize,
    style: Arc<ParagraphStyle>,
    measures: Lines,
    kind: Kind,
    more: [Option<Arc<str>>; 2],
    set: T,
}

impl<T> Entry<T> {
    fn answers(&self, key: &Key<'_>) -> bool {
        self.measures.same(key.measures)
            && self.length == key.length
            && self.kind == key.kind
            && self.more.each_ref().map(Option::as_ref) == key.more
            && self.text == *key.text
            && *self.style == *key.style
    }
}

type Table<T> = HashMap<u64, Vec<Entry<T>>>;

/// Two generations. A text asked for again moves to the young one, and the
/// old one is dropped when the young one is full.
pub(super) struct Store<T> {
    young: Table<T>,
    old: Table<T>,
    size: usize,
    styles: Vec<Arc<ParagraphStyle>>,
}

impl<T> Default for Store<T> {
    fn default() -> Self {
        Self { young: HashMap::new(), old: HashMap::new(), size: 0, styles: vec![] }
    }
}

impl<T: Clone> Store<T> {
    /// UTF-16 units of a generation, each text counting some more.
    const LIMIT: usize = 1 << 18;
    const OVERHEAD: usize = 16;
    const STYLES: usize = 32;

    pub fn get(&mut self, key: &Key<'_>) -> Option<T> {
        let hash = key.hash();
        if let Some(found) = self.young.get(&hash).and_then(|all| all.iter().find(|e| e.answers(key))) {
            return Some(found.set.clone());
        }
        let all = self.old.get_mut(&hash)?;
        let entry = all.swap_remove(all.iter().position(|e| e.answers(key))?);
        let set = entry.set.clone();
        self.push(hash, entry);
        Some(set)
    }

    pub fn keep(&mut self, key: &Key<'_>, set: T) {
        let style = match self.styles.iter().rev().find(|s| ***s == *key.style) {
            Some(style) => style.clone(),
            None => {
                if self.styles.len() >= Self::STYLES {
                    self.styles.clear();
                }
                let style = Arc::new(key.style.clone());
                self.styles.push(style.clone());
                style
            }
        };
        let (text, length) = (key.text.clone(), key.length);
        self.push(
            key.hash(),
            Entry {
                text,
                length,
                style,
                measures: Lines::new(key.measures),
                kind: key.kind,
                more: key.more.map(Option::<&Arc<str>>::cloned),
                set,
            },
        );
    }

    fn push(&mut self, hash: u64, entry: Entry<T>) {
        if self.size >= Self::LIMIT {
            self.old = std::mem::take(&mut self.young);
            self.size = 0;
        }
        self.size += entry.text.units() + Self::OVERHEAD;
        self.young.entry(hash).or_default().push(entry);
    }
}

/// A line and the places where its text parts into rows.
pub(super) type Row = (Option<Arc<Line>>, Vec<Range<usize>>);

#[derive(Default)]
pub(super) struct Kept {
    pub paragraphs: Store<Paragraph>,
    /// Settings that did not give so many lines.
    pub declined: Store<usize>,
    pub rows: Store<Row>,
    pub contents: Store<(Paragraph, Option<Arc<str>>)>,
    looks: Vec<Look>,
}

/// What the rows of a list of contents share.
#[derive(Clone, PartialEq)]
pub(crate) struct Look {
    pub settings: serde_json::Value,
    pub label: ParagraphStyle,
    pub leader: ParagraphStyle,
    pub subtitle: ParagraphStyle,
}

impl Kept {
    pub fn look(&mut self, look: Look) -> usize {
        if let Some(known) = self.looks.iter().position(|l| *l == look) {
            return known;
        }
        if self.looks.len() >= 16 {
            self.looks.clear();
            self.contents = Default::default();
        }
        self.looks.push(look);
        self.looks.len() - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style() -> ParagraphStyle {
        crate::Styles::resolve(&serde_json::json!({}), "en").unwrap().body.as_ref().clone()
    }

    #[test]
    fn a_text_is_found_only_in_its_own_setting() {
        let mut store = Store::<u8>::default();
        let (text, other) = (Text::plain("a", 0), Text::plain("a", 1));
        let style = style();
        let key = Key {
            text: &text,
            length: 1,
            style: &style,
            measures: &Measures::uniform(&10.),
            kind: Kind::Text,
            more: [None; 2],
        };
        store.keep(&key, 7);
        assert_eq!(store.get(&key), Some(7));
        assert_eq!(store.get(&Key { text: &other, ..key }), None);
        assert_eq!(store.get(&Key { measures: &Measures::uniform(&11.), ..key }), None);
        assert_eq!(store.get(&Key { kind: Kind::Cell(2.), ..key }), None);
        let rtl = ParagraphStyle { rtl: !style.rtl, ..style.clone() };
        assert_eq!(store.get(&Key { style: &rtl, ..key }), None);
    }

    #[test]
    fn a_full_store_keeps_what_is_still_asked_for() {
        let mut store = Store::<u8>::default();
        let style = style();
        let long = "a".repeat(Store::<u8>::LIMIT);
        let texts = ["used", "unused", "more"].map(|t| Text::plain(t, 0));
        let long = [0, 1].map(|at| Text::plain(&long, at));
        let measures = Measures::uniform(&10.);
        let key = |text| Key { text, length: 1, style: &style, measures: &measures, kind: Kind::Text, more: [None; 2] };
        for text in texts[..2].iter().chain(&long) {
            store.keep(&key(text), 1);
            assert_eq!(store.get(&key(&texts[0])), Some(1));
        }
        store.keep(&key(&texts[0]), 1);
        store.keep(&key(&texts[2]), 1);
        assert_eq!(store.get(&key(&texts[0])), Some(1));
        assert_eq!(store.get(&key(&texts[1])), None);
    }
}
