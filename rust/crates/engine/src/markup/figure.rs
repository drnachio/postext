//! Figure words are authored in Markdown and shared by references to
//! the same project resource within this chapter.
use super::{At, Attributes, BlockId, BlockKind, FigureLabel, Options, ParsedChapter, extended, inline, label};
use crate::{Diagnostic, ResourceField, Result, Source, SourceRange};
use postext_parse::{attrs::scan_directive_attrs, utf16::LineSpan};
use std::{collections::BTreeMap, ops::Range, sync::Arc};

/// One raw Markdown field of a figure, before shaping or numbering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FigureWord {
    /// Original markup, including escaped characters.
    pub text: Arc<str>,
    /// UTF-16 range relative to the owning figure's start.
    pub source: Range<usize>,
    /// List entry supplied by a caption. An empty value is explicit.
    pub short: Option<Arc<str>>,
    /// Whether each displayed source boundary addresses the same raw field.
    pub verbatim: bool,
}

#[cfg(feature = "publication")]
impl FigureWord {
    /// Check the entire bracketed value using the same escape and
    /// nesting rules as the figure reader.
    pub(crate) fn valid_line(text: &str) -> bool {
        if text.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
            return false;
        }
        let line = format!("[{text}]");
        let mut fuel = line.len();
        inline::close(&line, '[', ']', &mut fuel) == Some(line.len() - 1)
    }
}

/// Words supplied together by one figure. An omitted word inherits
/// the catalog value, whereas an explicit empty word clears it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FigureWords {
    /// Source block that supplies these words, even at a later placement.
    pub owner: BlockId,
    /// Alternative text for assistive technologies.
    pub alt: Option<FigureWord>,
    /// Caption without any generated prefix.
    pub caption: Option<FigureWord>,
    /// Source credit or editorial note.
    pub note: Option<FigureWord>,
}

impl FigureWords {
    /// Word corresponding to this resource field. Table cells always live
    /// in the resource model.
    pub fn word(&self, field: ResourceField) -> Option<&FigureWord> {
        match field {
            ResourceField::Alt => self.alt.as_ref(),
            ResourceField::Caption => self.caption.as_ref(),
            ResourceField::Note => self.note.as_ref(),
            ResourceField::Cell { .. } => None,
        }
    }

    fn set(&mut self, field: &str, word: FigureWord) {
        match field {
            "alt" => self.alt = Some(word),
            "caption" => self.caption = Some(word),
            "note" => self.note = Some(word),
            _ => (),
        }
    }
}

/// A placement's original and chapter-resolved words. The block's model
/// retains the complete authored body.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Figure {
    /// Local declarations, even those superseded by an earlier fence.
    pub authored: Option<Arc<FigureWords>>,
    /// First group of words supplied for the same resource in this chapter.
    pub displayed: Option<Arc<FigureWords>>,
    /// The words set on the picture, in their order.
    pub labels: Arc<[FigureLabel]>,
}

pub(super) fn restore(figure: &mut Arc<Figure>, original: impl Fn(usize) -> usize) {
    let figure = Arc::make_mut(figure);
    if !figure.labels.is_empty() {
        Arc::make_mut(&mut figure.labels).iter_mut().for_each(|l| l.restore(&original));
    }
    if let Some(words) = &mut figure.authored {
        let w = Arc::make_mut(words);
        for word in [&mut w.alt, &mut w.caption, &mut w.note].into_iter().flatten() {
            let start = original(word.source.start);
            word.verbatim = (word.source.start..=word.source.end).enumerate().all(|(i, u)| original(u) == start + i);
            word.source = start..original(word.source.end);
        }
    }
}

fn word(src: &str, line: LineSpan, base: u32, bytes: Range<usize>) -> FigureWord {
    let relative = |index| (line.u16_at(src, index) - base) as usize;
    let source = relative(bytes.start)..relative(bytes.end);
    FigureWord { text: line.slice(src)[bytes].into(), source, short: None, verbatim: true }
}

pub(super) fn read(src: &str, lines: &[LineSpan], attrs: &Attributes, options: &Options<'_>) -> Option<Arc<Figure>> {
    let first = lines[0];
    let base = first.u16_start;
    let mut group = FigureWords::default();
    let raw = first.slice(src).trim_end();
    if let Some((head, blob)) = raw.split_once('{')
        && let Some(blob) = blob.strip_suffix('}')
    {
        let mut tokens = Vec::new();
        scan_directive_attrs(blob, &mut tokens);
        for token in tokens.into_iter().filter(|t| t.has_value) {
            let field = &blob[token.key_start..token.key_end];
            if matches!(field, "alt" | "caption" | "note") {
                let start = head.len() + 1;
                group.set(field, word(src, first, base, start + token.val_start..start + token.val_end));
            }
        }
    }
    let mut label = false;
    for &line in &lines[1..] {
        let raw = line.slice(src);
        let t = raw.trim();
        if label {
            label = t != ":::";
            continue;
        }
        if t == ":::label" || t.starts_with(":::label{") {
            label = true;
            continue;
        }
        let Some((kind, _)) = t.strip_prefix("::").and_then(|s| s.split_once('[')) else { continue };
        if !matches!(kind, "alt" | "caption" | "note") {
            continue;
        }
        let open = 2 + kind.len();
        let mut fuel = t.len();
        let Some(n) = inline::close(&t[open..], '[', ']', &mut fuel) else { continue };
        let rest = t[open + n + 1..].trim();
        let field = if rest.is_empty() {
            None
        } else if kind == "caption"
            && let Some(blob) = rest.strip_prefix('{').and_then(|s| s.strip_suffix('}'))
            && !blob.contains('}')
        {
            extended::attrs(blob).remove("short").map(Arc::from)
        } else {
            continue;
        };
        let offset = raw.len() - raw.trim_start().len() + open;
        let mut value = word(src, line, base, offset + 1..offset + n);
        value.short = field;
        group.set(kind, value);
    }
    if let Some(caption) = &mut group.caption
        && caption.short.is_none()
    {
        caption.short = attrs.get("listCaption").map(|s| s.as_str().into());
    }
    let labels: Arc<[_]> = label::read(src, lines, options).into();
    let worded = group.alt.is_some() || group.caption.is_some() || group.note.is_some();
    (worded || !labels.is_empty())
        .then(|| Arc::new(Figure { authored: worded.then(|| Arc::new(group)), displayed: None, labels }))
}

#[derive(Debug)]
pub(crate) struct Binding {
    shown: Arc<FigureWords>,
    repeats: Vec<BlockId>,
}
pub(super) type Index = Option<Arc<BTreeMap<Arc<str>, Binding>>>;

pub(super) fn bind(blocks: &mut [At], chapter: usize, source: &Source, issues: &mut Vec<Diagnostic>) -> Result<Index> {
    let mut first = BTreeMap::<Arc<str>, Binding>::new();
    for (index, (pos, b)) in blocks.iter_mut().enumerate() {
        let BlockKind::Resource(key) = &b.kind else { continue };
        let Some(figure) = b.figure.as_mut() else { continue };
        let Some(words) = Arc::make_mut(figure).authored.as_mut() else { continue };
        Arc::make_mut(words).owner = BlockId { chapter, index };
        if key.is_empty() {
            continue;
        }
        let Some(original) = first.get(key) else {
            first.insert(key.clone(), Binding { shown: words.clone(), repeats: vec![] });
            continue;
        };
        let mut lost = vec![];
        let mut earliest = None;
        for field in [ResourceField::Alt, ResourceField::Caption, ResourceField::Note] {
            if let Some(word) = words.word(field)
                && original.shown.word(field).is_none_or(|v| v.text != word.text)
            {
                lost.push(field.to_string());
                if earliest.as_ref().is_none_or(|r: &Range<usize>| r.start > word.source.start) {
                    earliest = Some(word.source.clone());
                }
            }
        }
        if let Some(span) = earliest {
            let start = source.at_utf16(pos.utf16 + span.start)?;
            let end = source.at_utf16(pos.utf16 + span.end)?;
            issues.push(
                Diagnostic::warning(
                    "figureWordsShared",
                    format!("The first figure for {key} takes precedence over the later {}.", lost.join(", ")),
                )
                .at(SourceRange { chapter, start, end }),
            );
        }
    }
    if first.is_empty() {
        return Ok(None);
    }
    for (index, (_, b)) in blocks.iter_mut().enumerate() {
        if let BlockKind::Resource(key) = &b.kind
            && let Some(binding) = first.get_mut(key)
            && b.model.as_deref().is_none_or(|m| m["kind"] == "figure")
        {
            let figure = b.figure.get_or_insert_with(Arc::default);
            Arc::make_mut(figure).displayed = Some(binding.shown.clone());
            if index != binding.shown.owner.index {
                binding.repeats.push(BlockId { chapter, index });
            }
        }
    }
    Ok(Some(Arc::new(first)))
}
impl ParsedChapter {
    /// Effective words of a catalog entry, independent of placement order.
    pub fn figure_words(&self, key: &str) -> Option<&FigureWords> {
        self.figures.as_ref()?.get(key).map(|v| v.shown.as_ref())
    }

    pub(crate) fn figure_repeats(&self, id: BlockId) -> Option<(&str, &[BlockId])> {
        let map = self.figures.as_ref()?;
        let BlockKind::Resource(key) = &self.block(id.index)?.kind else {
            return None;
        };
        let binding = map.get(key)?;
        (binding.shown.owner == id).then_some((key.as_ref(), binding.repeats.as_slice()))
    }
}
