//! Determine eligibility while walking the parsed chapter. The innermost
//! paragraph group owns its first running paragraph. A routed heading can
//! still supply an initial when it occupies a different story.
use crate::layout::passages::Container;
use crate::{Block, BlockKind, ParagraphStyle, ParsedChapter, Styles, style::dim};
use serde_json::Value;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Override {
    Off,
    On,
    Count(usize),
}
fn flag(source: &Block) -> Option<Override> {
    let s = source.attrs.get("dropcap").or_else(|| source.attrs.get("dropCap"))?;
    Some(match s.trim().to_ascii_lowercase().as_str() {
        "off" | "false" | "no" | "0" | "none" => Override::Off,
        "" | "true" | "yes" | "on" => Override::On,
        raw => Override::Count(count(raw.parse().ok()?)?),
    })
}
fn count(n: f64) -> Option<usize> {
    (n >= 1. && n.is_finite()).then(|| n.round() as usize)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Punctuation {
    WithCap,
    Hang,
    Text,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Short {
    Reserve,
    Shrink,
    Skip,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Lead {
    pub words: Option<usize>,
    pub small: bool,
    pub upper: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(in crate::layout) struct Rule {
    pub lines: usize,
    pub sink: usize,
    pub characters: usize,
    pub(super) punctuation: Punctuation,
    pub(super) short: Short,
    pub(super) lead: Option<Lead>,
    pub family: Option<Arc<str>>,
    pub weight: Option<u16>,
    pub color: Option<crate::Color>,
    pub italic: bool,
    pub size: Option<f64>,
    pub gap: f64,
    pub boxed: bool,
}
impl Rule {
    pub(in crate::layout) fn has_small_caps(&self) -> bool {
        self.lead.is_some_and(|lead| lead.small)
    }
    fn read(value: &Value, attr: Option<Override>, body: &ParagraphStyle, boxed: bool) -> Self {
        let number = |k: &str| value[k].as_f64().and_then(count);
        let lines = number("lines").unwrap_or(3);
        let sink = number("sink").unwrap_or(lines).min(lines);
        let (lines, sink) = match attr {
            Some(Override::Count(n)) => (n, n.saturating_sub(lines - sink).max(1)),
            _ => (lines, sink),
        };
        let lead = &value["leadIn"];
        let upper = lead["uppercase"] == true;
        let small = lead["smallCaps"].as_bool().unwrap_or(!upper);
        let words = lead["words"].as_f64().and_then(count);
        let lead =
            ((words.is_some() || lead["words"] == "line") && (small || upper)).then_some(Lead { words, small, upper });
        let px = |name: &str, fallback: f64| dim(&value[name], body.dpi, body.text.size, fallback);
        Self {
            lines,
            sink,
            characters: number("characters").unwrap_or(1),
            lead,
            boxed,
            short: match value["shortParagraph"].as_str() {
                Some("shrink") => Short::Shrink,
                Some("skip") => Short::Skip,
                _ => Short::Reserve,
            },
            punctuation: match value["punctuation"].as_str() {
                Some("text") => Punctuation::Text,
                Some("hang") => Punctuation::Hang,
                _ => Punctuation::WithCap,
            },
            family: value["fontFamily"].as_str().filter(|v| !v.trim().is_empty()).map(Into::into),
            weight: value["fontWeight"].as_f64().map(|n| n.clamp(1., 1000.) as u16),
            color: value["color"]["hex"].as_str().and_then(crate::Color::from_hex),
            italic: value["italic"] == true,
            size: value["fontSize"]["value"].as_f64().filter(|n| *n > 0.).map(|_| px("fontSize", body.text.size)),
            gap: px("gap", 0.15 * body.text.size).max(0.),
        }
    }
}

pub(in crate::layout) struct Passage<'a> {
    source: Option<&'a Block>,
    pub container: Option<Arc<Container>>,
    seen: bool,
    /// The container stands around a box and sets the text inside it.
    around: bool,
}
impl<'a> Passage<'a> {
    pub fn new(source: Option<&'a Block>) -> Self {
        let source = source.filter(|b| matches!(&b.kind,BlockKind::Begin(s) if s.as_ref()=="paragraphs"));
        Self { source, container: None, seen: false, around: false }
    }
    /// A box. The containers around it set its text again in its own body.
    pub fn frame(
        stack: &[Self],
        styles: &crate::Styles,
        body: &ParagraphStyle,
        frame: Option<&Value>,
    ) -> crate::Result<Self> {
        let mut container = None;
        for b in stack.iter().filter(|p| p.container.is_some()).filter_map(|p| p.source) {
            container = Container::open(styles, b, body, container.as_ref(), frame)?.or(container);
        }
        Ok(Self { source: None, container, seen: false, around: true })
    }
    /// The innermost container with a style, and whether it is the one
    /// that the next closing fence ends.
    pub fn innermost(stack: &[Self]) -> Option<(&Arc<Container>, bool)> {
        let at = stack.iter().rposition(|p| p.container.is_some())?;
        Some((stack[at].container.as_ref()?, at + 1 == stack.len() && !stack[at].around))
    }
    pub fn group(stack: &mut [Self], b: &Block) -> Option<(&'a Block, bool)> {
        if !matches!(b.kind, BlockKind::Paragraph) || b.verse || b.footnote.is_some() {
            return None;
        }
        let entry = stack.iter_mut().rev().find(|p| p.source.is_some())?;
        let first = !std::mem::replace(&mut entry.seen, true);
        Some((entry.source?, first))
    }
}
fn heading(chapter: &ParsedChapter, index: usize, routed: Option<usize>) -> Option<&Block> {
    for i in (0..index).rev() {
        let b = chapter.block(i)?;
        match &b.kind {
            BlockKind::Heading(_) => return Some(b),
            BlockKind::Begin(s) if matches!(s.as_ref(), "frame" | "composedPage" | "callout") => break,
            BlockKind::Begin(_) | BlockKind::End(_) | BlockKind::Directive(_) => continue,
            _ => return None,
        }
    }
    routed.and_then(|i| chapter.block(i))
}
fn named<'a>(list: &'a Value, name: &str) -> Option<&'a Value> {
    list.as_array()?.iter().find(|v| v.get("id").unwrap_or(&v["name"]) == name)
}
pub(in crate::layout) fn resolve(
    styles: &Styles,
    chapter: &ParsedChapter,
    index: usize,
    group: Option<(&Block, bool)>,
    routed: Option<usize>,
    boxed: bool,
    style: &ParagraphStyle,
) -> Option<Arc<Rule>> {
    let b = chapter.block(index)?;
    if !matches!(b.kind, BlockKind::Paragraph) || b.verse || b.footnote.is_some() {
        return None;
    }
    let cfg = &styles.settings;
    if let Some((source, first)) = group {
        let attr = flag(source);
        if attr == Some(Override::Off) {
            return None;
        }
        let own = source
            .attrs
            .get("style")
            .and_then(|s| named(&cfg["paragraphStyles"], s))
            .map(|v| &v["dropCap"])
            .unwrap_or(&Value::Null);
        if (first || own["each"] == true) && (attr.is_some() || own.is_object()) {
            return Some(Arc::new(Rule::read(own, attr, style, boxed)));
        }
    }
    if boxed {
        return None;
    }
    let h = heading(chapter, index, routed)?;
    let BlockKind::Heading(n) = h.kind else { return None };
    let attr = flag(h);
    if attr == Some(Override::Off) {
        return None;
    }
    let cap = h
        .attrs
        .get("style")
        .and_then(|s| named(&cfg["headingStyles"], s))
        .and_then(|v| v.get("dropCap"))
        .or_else(|| cfg["headings"]["levels"].as_array()?.iter().find(|v| v["level"] == n)?.get("dropCap"))
        .unwrap_or(&Value::Null);
    (attr.is_some() || cap.is_object()).then(|| Arc::new(Rule::read(cap, attr, style, false)))
}
