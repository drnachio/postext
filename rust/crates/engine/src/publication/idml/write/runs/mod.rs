//! Collect editable character ranges. Keep visual runs in logical order
//! for RTL and distinguish authored hard breaks from added hyphens.
mod range;
mod vertical;
use super::{
    Writer,
    conditions::{Mark, Printed},
    fonts,
    input::{Line, Run, Text},
    sections::Target,
    style::{Props, Tab, round},
};
pub(super) use range::NO_CHARACTER;
use std::{borrow::Cow, sync::Arc};

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Piece {
    pub text: String,
    pub props: Props,
    pub target: Option<Target>,
    pub object: Option<String>,
    pub extra: String,
    pub named: Option<String>,
    /// The conditions under which it shows.
    pub mark: Option<Arc<Mark>>,
    pub variable: Option<Arc<Printed>>,
}
#[derive(Default)]
pub(super) struct Row {
    pub pieces: Vec<Piece>,
    pub tabs: Vec<Tab>,
}
pub(super) fn gap(line: &Line, next: &Line) -> bool {
    let end = line.map.iter().rev().copied().find(|&n| n >= 0);
    let start = next.map.iter().copied().find(|&n| n >= 0);
    match (end, start) {
        (Some(a), Some(b)) => b - a > 1,
        _ => !line.text.ends_with(|c: char| c.is_whitespace() || matches!(c, '-' | '‐' | '–' | '—' | '/')),
    }
}
pub(super) fn join(line: &Line, next: Option<&Line>) -> char {
    if line.hard_break {
        'b'
    } else if line.added_hyphen {
        'h'
    } else if next.is_none_or(|n| {
        gap(line, n) || line.text.ends_with(char::is_whitespace) || n.text.starts_with(char::is_whitespace)
    }) {
        's'
    } else {
        'n'
    }
}

fn paint_text<'a>(run: &'a Run, field: bool) -> Cow<'a, str> {
    let chip = run.inline.as_deref().filter(|i| i.kind == "chip");
    if chip.is_none() && run.pad_start == 0. && run.pad_end == 0. {
        return Cow::Borrowed(&run.text);
    }
    let size = fonts::parse(&run.font_string).3;
    let thin = |v: f64| "\u{2009}".repeat((round(v / (size * 0.2)) as usize).min(65536));
    let words = run.text.replace('\u{e1a0}', "");
    if let Some(inline) = chip
        && (field || words.trim().is_empty())
    {
        return Cow::Owned(thin(inline.paint.as_ref().and_then(|b| b["width"].as_f64()).unwrap_or_default()));
    }
    Cow::Owned(thin(run.pad_start) + &words + &thin(run.pad_end))
}

fn push(out: &mut Vec<Piece>, p: Piece) {
    if p.text.is_empty() && p.object.is_none() {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.object.is_none()
        && p.object.is_none()
        && last.extra.is_empty()
        && p.extra.is_empty()
        && last.target == p.target
        && last.named == p.named
        && last.mark == p.mark
        && last.variable == p.variable
        && last.props.same(&p.props)
    {
        last.text.push_str(&p.text);
    } else {
        out.push(p)
    }
}

/// A stretch of a run, with its conditions and the variable it prints.
type Stretch<'t> = (&'t str, Option<Arc<Mark>>, Option<Arc<Printed>>);

/// A text cut where the conditions of its run change. One that is not the
/// text of the run takes those of its beginning.
fn cuts<'t>(run: &Run, text: &'t str) -> Vec<Stretch<'t>> {
    let Some(first) = run.cuts.first() else { return vec![(text, None, None)] };
    if !run.text.starts_with(text) {
        return vec![(text, first.mark.clone(), None)];
    }
    let ends = run.cuts.iter().skip(1).map(|c| c.at).chain([text.len()]);
    let part = |(cut, end): (&super::conditions::Cut, usize)| {
        let text = text.get(cut.at..end.min(text.len()))?;
        Some((text, cut.mark.clone(), cut.variable.clone()))
    };
    run.cuts.iter().zip(ends).filter_map(part).collect()
}

/// A variable that is not whole, for a line or a style cuts it, is text.
fn settle(pieces: &mut Vec<Piece>) {
    if pieces.iter().all(|p| p.variable.is_none()) {
        return;
    }
    for mut p in std::mem::take(pieces) {
        p.variable = p.variable.filter(|v| v.is(&p.text));
        push(pieces, p)
    }
}

/// The conditions that a group of pieces shares, and whether any has some.
#[derive(Clone, Default)]
pub(super) struct Common {
    pub any: bool,
    pub mark: Option<Arc<Mark>>,
}

pub(super) fn common<'p>(pieces: impl Iterator<Item = &'p Piece> + Clone) -> Common {
    let first = pieces.clone().next().and_then(|p| p.mark.as_ref());
    let any = pieces.clone().any(|p| p.mark.is_some());
    Common { any, mark: first.filter(|_| pieces.clone().all(|p| p.mark.as_ref() == first)).cloned() }
}

fn target(run: &Run) -> Option<Target> {
    run.href
        .as_ref()
        .filter(|s| !s.is_empty())
        .map(|s| Target::Url(s.clone()))
        .or_else(|| run.page_link.map(Target::Page))
}
impl Writer<'_> {
    fn props(&mut self, run: &Run) -> Props {
        let face = self.fonts.face(run);
        let mut p = Props::from_run(&mut self.colors, face, run, self.k);
        if let Some((id, width, overprint)) = &self.halo {
            p.color = id.clone();
            p.stroke = Some((id.clone(), *width));
            p.overprint = *overprint;
        }
        p
    }
    pub(super) fn is_field(&self, run: &Run) -> bool {
        self.options.forms && run.inline.as_deref().is_some_and(|s| s.kind == "chip" && s.field.is_some())
    }
    fn painted<'r>(&mut self, line: &'r Line, declared_tabs: bool) -> Vec<(&'r Run, Option<String>)> {
        let mut result = Vec::with_capacity(line.runs.len());
        let mut field_end = f64::NEG_INFINITY;
        for r in &line.runs {
            let object = r.inline.as_deref().and_then(|i| self.inline(i));
            if self.is_field(r) {
                let b = r.inline.as_deref().and_then(|s| s.paint.as_ref());
                field_end = r.x
                    + b.and_then(|v| v["dx"].as_f64()).unwrap_or_default()
                    + b.and_then(|v| v["width"].as_f64()).unwrap_or(r.width);
            } else if (r.inline.is_none() && r.x < field_end - 0.01) || (declared_tabs && r.leader) {
                continue;
            }
            if r.inline.as_deref().is_some_and(|s| s.kind != "chip") && object.is_none() {
                self.warn(
                    "text.inline",
                    format!(
                        "Inline content (maths, music, swatches) is left out: \"{}\"",
                        line.text.chars().take(40).collect::<String>()
                    ),
                );
                continue;
            }
            result.push((r, object))
        }
        if line.rtl || result.iter().any(|(r, _)| r.rtl) {
            result.sort_by_key(|(r, _)| r.text_start.unwrap_or(0))
        }
        result
    }
    pub(super) fn rows(&mut self, text: &Text, keep: bool, declared_tabs: bool, edge: f64) -> Vec<Row> {
        let mut rows = Vec::with_capacity(if keep { text.lines.len() } else { 1 });
        let mut row = Row::default();
        for (i, line) in text.lines.iter().enumerate() {
            let mut painted = self.painted(line, declared_tabs);
            let mut previous_leader = false;
            for j in 0..painted.len() {
                let next_leader = painted.get(j + 1).is_some_and(|(r, _)| r.leader);
                let r = painted[j].0;
                let before = previous_leader;
                previous_leader = r.leader;
                if let Some(object) = painted[j].1.take() {
                    let mark = r.cuts.first().and_then(|c| c.mark.clone());
                    row.pieces.push(Piece { props: self.props(r), object: Some(object), mark, ..Default::default() });
                    continue;
                }
                let mut value = paint_text(r, self.is_field(r));
                if keep && !declared_tabs {
                    let beside = value.trim().is_empty() && value != "\t" && (before || next_leader);
                    if r.leader || value == "\t" || beside {
                        let mut tab = Tab::left((r.x + r.width - edge) * self.k);
                        if r.leader {
                            tab.leader = value.trim().chars().take(1).collect()
                        }
                        row.tabs.push(tab);
                        value = Cow::Borrowed("\t");
                    }
                }
                let mut words = &*value;
                if !keep {
                    if i > 0 && j == 0 && line.repeated_hyphen {
                        words = words.strip_prefix(['-', '‐']).unwrap_or(words)
                    }
                    if j + 1 == painted.len() && line.added_hyphen {
                        words = words.strip_suffix(['-', '‐', '\u{ad}']).unwrap_or(words)
                    }
                }
                if words.is_empty() {
                    // Reflow surveys the style of an empty run (for
                    // example an unfilled chapter title) before omitting
                    // its range. This fixes first-use swatch/font order.
                    if !keep {
                        self.props(r);
                    }
                    if keep && line.vertical && r.inline.is_none() && r.width > 0. {
                        vertical::room(&mut row.pieces, r.width * self.k);
                    }
                    continue;
                }
                let target = if keep && words == "\t" { None } else { target(r) };
                let named = r.named_style.as_deref().and_then(|s| s["id"].as_str()).map(str::to_owned);
                let props = self.props(r);
                for (words, mark, variable) in cuts(r, words) {
                    let (props, target, named) = (props.clone(), target.clone(), named.clone());
                    let p = Piece { text: words.into(), props, target, named, mark, variable, ..Default::default() };
                    if line.vertical {
                        self.vertical(&mut row.pieces, line, r, p, keep)
                    } else {
                        push(&mut row.pieces, p)
                    }
                }
            }
            if keep {
                if let Some(p) = row.pieces.last_mut()
                    && p.object.is_none()
                {
                    p.text.truncate(p.text.trim_end_matches(' ').len());
                    if p.text.is_empty() {
                        row.pieces.pop();
                    }
                }
                settle(&mut row.pieces);
                rows.push(std::mem::take(&mut row))
            } else if let Some(next) = text.lines.get(i + 1)
                && !painted.is_empty()
            {
                let boundary = if line.hard_break {
                    Some("\u{2028}")
                } else if !line.added_hyphen
                    && gap(line, next)
                    && !line.text.ends_with(char::is_whitespace)
                    && !next.text.starts_with(char::is_whitespace)
                {
                    Some(" ")
                } else {
                    None
                };
                if let Some(s) = boundary {
                    let props = row.pieces.last().map(|p| p.props.clone()).unwrap_or_else(|| self.props(painted[0].0));
                    let named = row.pieces.last().and_then(|p| p.named.clone());
                    let mark = row.pieces.last().and_then(|p| p.mark.clone());
                    push(&mut row.pieces, Piece { text: s.into(), props, named, mark, ..Default::default() })
                }
            }
        }
        if !keep {
            settle(&mut row.pieces);
            rows.push(row)
        }
        rows
    }
}
