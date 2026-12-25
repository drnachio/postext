//! Exercises laid over a composed page. The template prints the sheet, and
//! the exercise adds only where each response goes.
use super::{
    Exercise, Kind, Slot, SlotKind,
    build::{Body, Overrides, options, visible_text},
};
use crate::{
    Block, BlockId, BlockKind, Inline,
    markup::{Attributes, ListKind},
};

/// Where the author puts one response. Lengths are read on the finished page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Region {
    /// Name of the control, for example `q2o1`.
    pub key: String,
    /// Index of its response.
    pub slot: usize,
    /// The item that places it. None for the fence of the exercise.
    pub block: Option<BlockId>,
    /// Name of a frame.
    pub at: Option<String>,
    /// Four lengths in the frame or on the page.
    pub rect: Option<String>,
    /// Written lines that the region holds.
    pub lines: Option<f64>,
}

/// The places of the responses of an exercise that prints nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Overlay {
    pub regions: Vec<Region>,
    /// Where the buttons go: `#frame`, or lengths on the page.
    pub bar: Option<String>,
}

/// Whether a fence asks for an exercise over the page.
pub(crate) fn asked(attrs: &Attributes) -> bool {
    attrs.get("overlay").is_some_and(|v| v != "false" && v != "0")
}

fn value(attrs: &Attributes, key: &str) -> Option<String> {
    attrs.get(key).map(|v| v.trim()).filter(|v| !v.is_empty()).map(str::to_owned)
}

/// The text of an item and the attributes in braces at its end.
fn trailing(b: &Block) -> (String, Attributes) {
    let text = visible_text(b);
    let blob = text.rfind('{').filter(|_| text.ends_with('}'));
    let attrs = blob.map(|at| crate::markup::line_attributes(&text[at..])).unwrap_or_default();
    let shown = blob.filter(|_| !attrs.is_empty()).unwrap_or(text.len());
    (text[..shown].trim().to_owned(), attrs)
}

/// The name in front of a colon at the start of a line, and the rest.
fn named(text: &str) -> Option<(&str, &str)> {
    let end = text.find(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-')?;
    let rest = text[end..].trim_start().strip_prefix(':')?;
    text.starts_with(|c: char| c.is_ascii_alphabetic()).then(|| (&text[..end], rest.trim()))
}

fn right(b: &Block) -> bool {
    matches!(b.kind, BlockKind::ListItem(ListKind::Task(true), ..))
}

struct Reader {
    slots: Vec<Slot>,
    regions: Vec<Region>,
    keys: Vec<String>,
}
impl Reader {
    fn region(
        &mut self,
        key: &str,
        block: Option<BlockId>,
        at: Option<String>,
        rect: Option<String>,
        lines: Option<f64>,
    ) {
        self.regions.push(Region { key: key.to_owned(), slot: self.slots.len(), block, at, rect, lines });
    }
    /// A response with one region, which can be missing.
    fn slot(&mut self, slot: Slot, block: Option<BlockId>, attrs: &Attributes) {
        let lines = attrs.get("lines").and_then(|v| super::print::leading_number(v)).map(f64::trunc);
        let key = slot.key.clone();
        self.region(&key, block, value(attrs, "at"), value(attrs, "rect"), lines.filter(|n| *n > 0.));
        self.slots.push(slot);
    }
}

/// Whether the author gave a place.
fn placed(attrs: &Attributes) -> bool {
    value(attrs, "at").or_else(|| value(attrs, "rect")).is_some()
}

impl Exercise {
    /// Replaces the printed responses by those of the page. `area` counts
    /// the boxes of the chapter.
    pub(super) fn lay_over(&mut self, start: &Block, body: &Body<'_>, over: &mut Overrides, area: &mut usize) {
        let mut out = Reader { slots: vec![], regions: vec![], keys: vec![] };
        let printed = std::mem::take(&mut self.slots);
        let own = |id: BlockId| body.iter().find(|(b, _)| *b == id).map(|(_, b)| *b);
        let gaps = |b: &Block| {
            let runs = b.text.runs().filter_map(|(run, _)| match &run.role {
                Inline::Object(k, inner) if &**k == "gap" => Some((inner.to_string(), run.attrs.clone())),
                _ => None,
            });
            runs.collect::<Vec<_>>()
        };
        match self.kind {
            Kind::Choice if printed.iter().any(|q| q.key.starts_with('q')) => {
                let many = printed.len() > 1;
                for (n, mut slot) in printed.into_iter().enumerate() {
                    let items: Vec<_> = slot.places.iter().filter_map(|p| Some((p.block, own(p.block)?))).collect();
                    slot.places.clear();
                    slot.correct.clear();
                    let mut answers = vec![];
                    for (i, (_, b)) in items.iter().enumerate() {
                        let (text, attrs) = trailing(b);
                        if placed(&attrs) {
                            let first = items.first().map(|(id, _)| *id);
                            let (at, rect) = (value(&attrs, "at"), value(&attrs, "rect"));
                            out.region(&format!("{}o{}", slot.key, i + 1), first, at, rect, None);
                        }
                        if right(b) {
                            slot.correct.push(i + 1);
                            let letter = || char::from_u32(97 + i as u32).unwrap_or('?').to_string();
                            answers.push(if text.is_empty() { letter() } else { text });
                        }
                    }
                    if !answers.is_empty() {
                        let label = if many { format!("{} ", n + 1) } else { String::new() };
                        out.keys.push(format!("{label}{}", answers.join(", ")));
                    }
                    out.slots.push(slot);
                }
            }
            Kind::TrueFalse if !printed.is_empty() => {
                for (n, mut slot) in printed.into_iter().enumerate() {
                    let id = slot.places[0].block;
                    slot.places.clear();
                    out.keys.push(format!("{} {}", n + 1, self.truth[slot.correct[0] - 1]));
                    let attrs = own(id).map(|b| trailing(b).1).unwrap_or_default();
                    let pair = |at, rect| {
                        Some((value(&attrs, at), value(&attrs, rect))).filter(|(a, r)| a.is_some() || r.is_some())
                    };
                    let yes = pair("trueAt", "trueRect").or_else(|| pair("at", "rect"));
                    if let Some((yes, no)) = yes.zip(pair("falseAt", "falseRect")) {
                        for (end, (at, rect)) in [("t", yes), ("f", no)] {
                            out.region(&format!("{}{end}", slot.key), Some(id), at, rect, None);
                        }
                        out.slots.push(slot);
                    } else {
                        out.slot(slot, Some(id), &attrs);
                    }
                }
            }
            Kind::Mark => {
                for (n, &(id, b)) in body.iter().enumerate() {
                    let (text, attrs) = trailing(b);
                    let gaps = gaps(b);
                    let mut slot = Slot::new(SlotKind::Mark, format!("w{}", n + 1));
                    if !gaps.is_empty() || right(b) || attrs.get("correct").is_some_and(|v| v == "true") {
                        slot.correct.push(1);
                        let answer = gaps.first().and_then(|(inner, _)| options(inner).0.into_iter().next());
                        out.keys.extend(answer.or(Some(text)).filter(|v| !v.is_empty()));
                    }
                    let own = gaps.into_iter().next().map(|(_, a)| a).filter(placed);
                    out.slot(slot, Some(id), &own.unwrap_or(attrs));
                }
            }
            Kind::Order => {
                for (n, &(id, b)) in body.iter().enumerate() {
                    let (text, attrs) = trailing(b);
                    let mut slot = Slot::new(SlotKind::Rank, format!("o{}", n + 1));
                    slot.accept.push(if text.is_empty() { (n + 1).to_string() } else { text });
                    out.keys.push(slot.accept[0].clone());
                    out.slot(slot, Some(id), &attrs);
                }
            }
            Kind::Open => {
                let items = body.iter().map(|&(id, b)| (Some(id), b, trailing(b).1));
                let mut items: Vec<_> = items
                    .filter(|(_, b, attrs)| matches!(b.kind, BlockKind::ListItem(..)) || placed(attrs))
                    .map(|(id, _, attrs)| (id, attrs))
                    .collect();
                if items.is_empty() {
                    items.push((None, start.attrs.clone()));
                }
                for (n, (id, attrs)) in items.into_iter().enumerate() {
                    let mut slot = Slot::new(SlotKind::Text, format!("t{}", n + 1));
                    slot.accept.extend(self.solution.get(n).cloned());
                    *area += 1;
                    slot.area = Some(*area);
                    slot.rows = 1;
                    out.slot(slot, id, &attrs);
                }
            }
            _ => {
                let many = body.iter().map(|(_, b)| gaps(b).len()).sum::<usize>() > 1;
                let mut n = 0;
                for &(id, b) in body {
                    let (text, line) = trailing(b);
                    let gaps = gaps(b);
                    let name = named(&text).filter(|_| gaps.len() < 2);
                    if gaps.is_empty() {
                        if !placed(&line) {
                            continue;
                        }
                        n += 1;
                        let key = name.map_or_else(|| format!("g{n}"), |(key, _)| key.to_owned());
                        let mut slot = Slot::new(SlotKind::Gap, key);
                        let answers = name.map_or(&*text, |(_, rest)| rest).split('|').map(str::trim);
                        slot.accept.extend(answers.filter(|v| !v.is_empty()).map(str::to_owned));
                        out.keys.extend(slot.accept.first().cloned());
                        out.slot(slot, Some(id), &line);
                        continue;
                    }
                    let single = gaps.len() == 1;
                    for (inner, attrs) in gaps {
                        n += 1;
                        let key = value(&attrs, "key").or_else(|| name.map(|(key, _)| key.to_owned()));
                        let mut slot = Slot::new(SlotKind::Gap, key.unwrap_or_else(|| format!("g{n}")));
                        slot.accept.extend(options(&inner).0.into_iter().filter(|v| !v.is_empty()));
                        if let Some(first) = slot.accept.first() {
                            out.keys.push(if many { format!("{n} {first}") } else { first.clone() });
                        }
                        let region = if placed(&attrs) || !single { &attrs } else { &line };
                        out.slot(slot, Some(id), region);
                    }
                }
            }
        }
        self.slots = out.slots;
        self.grids.clear();
        self.categories.clear();
        self.key = out.keys.join(" · ");
        self.keys = out.keys;
        self.overlay = Some(Overlay { regions: out.regions, bar: value(&start.attrs, "bar") });
        over.retain(|id, _| id.chapter != self.start.chapter || !(self.start.index..self.end).contains(&id.index));
        for index in self.start.index..self.end {
            over.entry(BlockId { index, ..self.start }).or_default().hidden = true;
        }
    }
}
