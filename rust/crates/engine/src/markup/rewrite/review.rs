//! A review of every version of a book. The text that the active version
//! leaves out is kept, and each part with a condition is marked: a box
//! around blocks, a label and a band around a phrase. The marks are Markdown
//! that the parser reads as any other, in styles made from the colours of
//! the axes.
use super::{Projection, Run, Segment, Writer};
use crate::markup::{
    code::fence,
    conditions::{Outline, Scope},
};
use serde_json::{Value, json};
use std::{borrow::Cow, fmt::Write};

/// Colours of the axes that have none, in turn.
const PALETTE: [&str; 8] = ["#2563eb", "#c2410c", "#15803d", "#9333ea", "#be123c", "#0e7490", "#a16207", "#4d7c0f"];
/// The colour of a condition on an axis that the book does not declare.
const OTHER: &str = "#6b7280";
const LEFT_OUT: &str = "#8a8a8a";
/// The containers that a box may surround. Inside the others, whose models
/// read their own children, a review keeps the text of the active version.
const WRAPS: [&str; 3] = ["callout", "paragraphs", "columns"];
const ONE_LINE: [&str; 8] =
    ["pagebreak", "numbering", "columnbreak", "space", "toc", "index", "bibliography", "solutions"];

/// Whether a book is composed as a review.
pub(crate) fn asked(config: &Value) -> bool {
    config["conditions"]["review"] == true
}

/// Name of the style of a mark.
fn style(axis: Option<&str>, shown: bool) -> String {
    let mut out = String::from("postext-review-");
    if let Some(axis) = axis {
        out.push_str("axis-");
        let mut gap = false;
        for c in axis.chars() {
            let plain = c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
            if plain {
                out.push(c);
            } else if !gap {
                out.push('_');
            }
            gap = !plain;
        }
    } else {
        out.push_str("other");
    }
    if !shown {
        out.push_str("-out");
    }
    out
}

/// The axes of a review: those of the book, then the two that every book has.
fn axes(config: &Value) -> Vec<&str> {
    let own = config["conditions"]["axes"].as_object();
    let own: Vec<_> = own.into_iter().flatten().map(|(name, _)| name.as_str()).collect();
    let more = ["output", "locale"].into_iter().filter(|name| !own.contains(name)).collect::<Vec<_>>();
    own.into_iter().chain(more).collect()
}

fn tint<'a>(config: &'a Value, axis: &str, index: usize) -> &'a str {
    let own = config["conditions"]["axes"][axis]["color"].as_str().map(str::trim).filter(|text| {
        text.strip_prefix('#').is_some_and(|s| (3..=8).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit()))
    });
    own.unwrap_or(PALETTE[index % PALETTE.len()])
}

/// The colour that tells an axis of the book from the others.
pub(crate) fn color<'a>(config: &'a Value, axis: &str) -> &'a str {
    axes(config).iter().position(|name| *name == axis).map_or(OTHER, |i| tint(config, axis, i))
}

/// The styles of the marks for a list of the settings: `markStyles`,
/// `chipStyles` or `calloutStyles`. Two for each axis, shown and left out,
/// and two for the other conditions.
pub(crate) fn styles(config: &Value, list: &str) -> Vec<Value> {
    let pt = |v: f64| json!({"value":v, "unit":"pt"});
    let em = |v: f64| json!({"value":v, "unit":"em"});
    let hex = |v: &str| json!({"hex":v, "model":"hex"});
    let mut out = Vec::new();
    let names = axes(config);
    for (i, axis) in names.iter().map(|name| Some(*name)).chain([None]).enumerate() {
        let color = hex(axis.map_or(OTHER, |axis| tint(config, axis, i)));
        for shown in [true, false] {
            let id = style(axis, shown);
            let line = |at: &str| json!({"position":at, "style":"solid", "color":color, "thickness":pt(0.6)});
            out.push(match list {
                "markStyles" if shown => {
                    json!({"id":id, "background":color, "opacity":22, "paddingX":em(0.05), "line":line("under")})
                }
                "markStyles" => {
                    json!({"id":id, "backgroundEnabled":false, "color":hex(LEFT_OUT), "line":line("through")})
                }
                "chipStyles" => {
                    let white = hex("#ffffff");
                    let (ground, ink) = if shown { (&color, &white) } else { (&white, &color) };
                    json!({"id":format!("{id}-label"), "background":ground, "color":ink, "borderColor":color,
                        "borderWidth":pt(0.5), "borderRadius":em(0.2), "paddingX":em(0.25), "fontSize":em(0.62)})
                }
                _ => {
                    let mut item = json!({"id":id, "name":id, "backgroundEnabled":!shown,
                        "background":hex("#f1f1f1"), "border":{"enabled":false},
                        "stripe":{"enabled":true, "side":"start", "width":pt(2.5), "color":color},
                        "padding":{"top":pt(2.), "right":pt(4.), "bottom":pt(2.), "left":pt(6.)},
                        "titleStyle":{"fontSize":em(0.7), "fontWeight":600, "color":color, "gap":pt(2.)}});
                    if !shown {
                        let ink = hex(LEFT_OUT);
                        item["body"] = json!({"color":ink, "boldColor":ink, "italicColor":ink});
                    }
                    item["marginTop"] = pt(3.);
                    item["marginBottom"] = pt(3.);
                    item["keepTogether"] = false.into();
                    item
                }
            });
        }
    }
    out
}

/// A condition with what its mark says.
struct Mark<'a> {
    axis: Option<&'a str>,
    label: String,
}

impl<'a> Mark<'a> {
    fn read(source: &'a str, scope: &Scope<'a>) -> Self {
        let outline = Outline::read(source);
        // A declared axis gives its colour before another one does.
        let named: Vec<_> = outline.axes(scope);
        let axis = named.iter().find(|a| !scope.axes[**a].is_null()).or(named.first()).copied();
        let written = || source.split_whitespace().collect::<Vec<_>>().join(" ");
        let label = match outline.single() {
            Some(test) => match test.axis.or(named.first().copied()) {
                Some(name) => {
                    let declared = &scope.axes[name];
                    let word = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(str::to_owned);
                    let values: Vec<_> =
                        test.values().map(|v| word(&declared["labels"][v]).unwrap_or_else(|| v.to_owned())).collect();
                    let name = word(&declared["label"]).unwrap_or_else(|| name.to_owned());
                    format!("{name}{}{}", if test.negate { " ≠ " } else { ": " }, values.join(" / "))
                }
                None => written(),
            },
            None => written(),
        };
        Self { axis, label }
    }
}

/// The line that opens the box of a mark.
fn open(axis: Option<&str>, label: &str, shown: bool, colons: usize) -> String {
    let title = match (label.contains('"'), label.contains('\'')) {
        (false, _) => format!("\"{label}\""),
        (true, false) => format!("'{label}'"),
        _ => format!("\"{}\"", label.replace('"', "”")),
    };
    format!("{}callout{{type=\"{}\" title={title}}}", ":".repeat(colons), style(axis, shown))
}

impl Writer {
    /// A phrase with its label and its band.
    pub(super) fn phrase<'a>(
        &mut self,
        words: &str,
        test: &'a str,
        at: usize,
        scope: &Scope<'a>,
        depth: usize,
        hidden: bool,
    ) {
        let mark = Mark::read(test, scope);
        let whole = at..at + 9 + super::units(words) + super::units(test);
        let shown = scope.check(test, whole, true) && !hidden;
        let mut label = String::new();
        for c in mark.label.chars() {
            if matches!(c, '\\' | '[' | ']') {
                label.push('\\');
            }
            label.push(c);
        }
        let name = style(mark.axis, shown);
        self.push(&format!(":chip[{label}]{{style=\"{name}-label\"}}\u{a0}:mark["), at, true);
        self.inline(words, at + 6, scope, depth + 1, Some(!shown));
        self.push(&format!("]{{style=\"{name}\"}}"), at + 6 + super::units(words), true);
    }
}

struct Frame<'a> {
    colons: usize,
    keep: bool,
    chain: Option<bool>,
    name: &'a str,
    /// Its content is kept, marked, whatever the version shows.
    reviewed: bool,
    /// A box was opened before it, to close after it.
    wrap: bool,
    labels: Vec<String>,
    axis: Option<&'a str>,
}

struct Skip {
    level: usize,
    depth: usize,
    reviewed: bool,
}

struct Chain<'a> {
    depth: usize,
    satisfied: bool,
    labels: Vec<String>,
    axis: Option<&'a str>,
}

struct Review<'a> {
    stack: Vec<Frame<'a>>,
    /// The section of a heading that the version leaves out.
    skip: Option<Skip>,
    /// Level and depth of the headings whose sections have a box.
    sections: Vec<(usize, usize)>,
}

impl Review<'_> {
    fn visible(&self) -> bool {
        self.skip.is_none() && self.stack.iter().all(|f| f.keep)
    }
    fn kept(&self) -> bool {
        self.skip.as_ref().is_none_or(|s| s.reviewed) && self.stack.iter().all(|f| f.keep || f.reviewed)
    }
    fn can_wrap(&self) -> bool {
        self.stack.iter().all(|f| f.name == "when" || WRAPS.contains(&f.name))
    }
    /// Close the boxes of the sections from the last one that stays open.
    fn close(&mut self, stays: impl Fn((usize, usize)) -> bool) -> String {
        let mut out = String::new();
        while self.sections.pop_if(|s| !stays(*s)).is_some() {
            out.push_str(":::\n");
        }
        out
    }
}

enum Line {
    Keep,
    Drop,
    Replace(String),
}

/// `:::name {attributes}`: colons, name and what the braces hold.
pub(super) fn container(t: &str) -> Option<(usize, &str, Option<&str>)> {
    let rest = t.trim_start_matches(':');
    let colons = t.len() - rest.len();
    let rest = rest.trim_start();
    let end = rest.find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')).unwrap_or(rest.len());
    let (name, tail) = rest.split_at(end);
    let tail = tail.trim();
    let inner = tail.strip_prefix('{').and_then(|s| s.strip_suffix('}'));
    (colons >= 3 && name.starts_with(|c: char| c.is_ascii_lowercase()) && (tail.is_empty() || inner.is_some()))
        .then_some((colons, name, inner))
}

/// The attributes of a directive of one line, or of a heading.
fn line_attrs(t: &str, heading: usize) -> Option<&str> {
    let inner = t.strip_suffix('}')?;
    if heading > 0 {
        return inner.rsplit_once('{').map(|(_, s)| s).filter(|s| !s.contains('}'));
    }
    let rest = t.strip_prefix("::")?;
    let end = rest.find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))?;
    let mut tail = &rest[end..];
    if !rest.starts_with(|c: char| c.is_ascii_lowercase()) {
        return None;
    }
    if let Some(after) = tail.strip_prefix('[') {
        tail = after.split_once(']')?.1;
    }
    tail.strip_prefix('{')?.strip_suffix('}')
}

/// The condition of a `when` attribute, without its quotes.
fn condition(attrs: &str) -> Option<&str> {
    let mut from = 0;
    while let Some(i) = attrs[from..].find("when") {
        let at = from + i;
        from = at + 4;
        if attrs[..at].chars().next_back().is_some_and(|c| !c.is_whitespace()) {
            continue;
        }
        let Some(value) = attrs[from..].trim_start().strip_prefix('=').map(str::trim_start) else { continue };
        for quote in ['"', '\''] {
            if let Some((inside, _)) = value.strip_prefix(quote).and_then(|s| s.split_once(quote)) {
                return Some(inside);
            }
        }
        let end = value.find(|c: char| c.is_whitespace() || c == '}').unwrap_or(value.len());
        if end > 0 {
            return Some(&value[..end]);
        }
    }
    None
}

/// The text of a chapter with every version, marked.
pub(super) fn read<'a>(body: &'a str, scope: &Scope<'a>) -> Projection<'a> {
    let mut r = Review { stack: Vec::new(), skip: None, sections: Vec::new() };
    let mut chain: Option<Chain<'a>> = None;
    let mut code: Option<&str> = None;
    let mut out = Writer::new(scope);
    let mut run = Run { body, scope, start: None };
    let mut at = 0;
    let mut next = 0;
    for raw in body.split_inclusive('\n') {
        let byte = next;
        next += raw.len();
        let line = raw.strip_suffix('\n').unwrap_or(raw);
        let t = line.trim();
        let (mut before, mut after) = (String::new(), false);
        let mut literal = false;
        let action;
        let mut hidden = false;
        if let Some(marker) = code {
            if t.starts_with(marker) && t.trim_matches(marker.chars().next().unwrap_or('`')).is_empty() {
                code = None;
            }
            literal = true;
            action = if r.kept() { Line::Keep } else { Line::Drop };
        } else if let Some((marker, ..)) = fence(line) {
            code = Some(marker);
            literal = true;
            action = if r.kept() { Line::Keep } else { Line::Drop };
        } else {
            let place = || {
                let start = at + super::units(&line[..line.len() - line.trim_start().len()]);
                start..start + super::units(t)
            };
            let level = t.len() - t.trim_start_matches('#').len();
            let heading =
                if (1..=6).contains(&level) && t[level..].starts_with(char::is_whitespace) { level } else { 0 };
            let depth = r.stack.len();
            if heading > 0 {
                if r.skip.as_ref().is_some_and(|s| heading <= s.level && depth == s.depth) {
                    r.skip = None;
                }
                before = r.close(|(level, at)| at != depth || heading > level);
            }
            let (was, was_kept) = (r.visible(), r.kept());
            let close = t.len() >= 3 && t.bytes().all(|b| b == b':');
            match container(t) {
                Some((colons, name @ ("when" | "otherwise"), source)) => {
                    let source = source.unwrap_or("");
                    let mut mark = Mark::read(source, scope);
                    let mut labels = Vec::new();
                    let (keep, satisfied);
                    match (name, chain.take()) {
                        ("when", _) => {
                            keep = was && scope.check(source, place(), false);
                            satisfied = keep;
                            labels.push(mark.label.clone());
                        }
                        (_, Some(last)) if last.depth == depth => {
                            let bare = source.trim().is_empty();
                            let holds = bare || was && scope.check(source, place(), false);
                            keep = !last.satisfied && holds;
                            satisfied = last.satisfied || keep;
                            let earlier = format!("not {}", last.labels.join(" · "));
                            labels = last.labels;
                            labels.push(mark.label.clone());
                            mark.label = if bare { earlier } else { format!("{earlier} · {}", mark.label) };
                            mark.axis = last.axis.or(mark.axis);
                        }
                        _ => {
                            scope.stray(place());
                            (keep, satisfied) = (false, true);
                            mark.label = "otherwise".into();
                        }
                    }
                    let reviewed = r.can_wrap();
                    action = if reviewed && was_kept {
                        Line::Replace(open(mark.axis, &mark.label, keep && was, colons))
                    } else {
                        Line::Drop
                    };
                    let axis = mark.axis;
                    r.stack.push(Frame {
                        colons,
                        keep,
                        chain: Some(satisfied),
                        name: "when",
                        reviewed,
                        wrap: false,
                        labels,
                        axis,
                    });
                }
                Some((colons, name, attrs)) => {
                    chain = None;
                    let source = attrs.filter(|_| scope.read_attrs).and_then(condition);
                    let keep = source.is_none_or(|s| !was || scope.check(s, place(), false));
                    let one_line = ONE_LINE.contains(&name);
                    let wrap =
                        source.filter(|_| !one_line && was_kept && WRAPS.contains(&name) && r.can_wrap()).is_some();
                    if !one_line {
                        let (labels, axis) = (Vec::new(), None);
                        r.stack.push(Frame { colons, keep, chain: None, name, reviewed: wrap, wrap, labels, axis });
                    }
                    if let Some(source) = source.filter(|_| wrap) {
                        let mark = Mark::read(source, scope);
                        before = open(mark.axis, &mark.label, keep && was, 3) + "\n";
                        action = Line::Keep;
                    } else {
                        let base = if one_line { was } else { was_kept };
                        action = if base && keep { Line::Keep } else { Line::Drop };
                    }
                    hidden = !r.visible();
                }
                None if close => {
                    let colons = t.len();
                    let found = r.stack.iter().rposition(|f| colons == 3 || f.colons == colons);
                    let from = found.unwrap_or(0);
                    before = r.close(|(_, depth)| depth <= from);
                    let branch = found.is_some_and(|i| r.stack[i].chain.is_some());
                    let keep = if branch {
                        r.stack[from].reviewed
                            && r.stack[..from].iter().all(|f| f.keep || f.reviewed)
                            && r.skip.as_ref().is_none_or(|s| s.reviewed || s.depth > from)
                    } else {
                        was_kept
                    };
                    after = keep && found.is_some_and(|i| r.stack[i].wrap);
                    hidden = !was;
                    action = if keep { Line::Keep } else { Line::Drop };
                    if let Some(i) = found {
                        let frame = r.stack.drain(i..).next().expect("the frame found");
                        if r.skip.as_ref().is_some_and(|s| i < s.depth) {
                            r.skip = None;
                        }
                        let Frame { labels, axis, chain: state, .. } = frame;
                        chain = state.map(|satisfied| Chain { depth: i, satisfied, labels, axis });
                    }
                }
                None => {
                    let source = line_attrs(t, heading).filter(|_| scope.read_attrs && was).and_then(condition);
                    let mut keep = true;
                    let mut wrap = false;
                    if let Some(source) = source {
                        keep = scope.check(source, place(), false);
                        wrap = r.can_wrap();
                        if !keep && heading > 0 {
                            r.skip = Some(Skip { level: heading, depth, reviewed: wrap });
                        }
                    }
                    if let Some(source) = source.filter(|_| wrap) {
                        let mark = Mark::read(source, scope);
                        writeln!(before, "{}", open(mark.axis, &mark.label, keep, 3)).expect("in memory");
                        if heading > 0 {
                            r.sections.push((heading, depth));
                        }
                        after = heading == 0;
                        action = Line::Keep;
                    } else {
                        action = if was_kept && (keep || !was) { Line::Keep } else { Line::Drop };
                    }
                    hidden = !r.visible();
                    if !t.is_empty() {
                        chain = None;
                    }
                }
            }
        }
        let end = at + super::units(line);
        if !before.is_empty() {
            run.flush(&mut out, byte);
            out.push(&before, at, true);
        }
        if matches!(action, Line::Keep) && !literal {
            run.add(&mut out, byte, at, Some(hidden));
            if !after {
                at = end + raw.len() - line.len();
                continue;
            }
            run.flush(&mut out, byte + line.len());
        } else {
            run.flush(&mut out, byte);
        }
        match action {
            Line::Keep if literal => out.push(line, at, false),
            Line::Keep => (),
            Line::Replace(text) => out.push(&text, at, true),
            Line::Drop => scope.leave(line),
        }
        if after {
            out.push("\n:::", end, true);
        }
        at = end;
        if raw.ends_with('\n') {
            out.push("\n", at, false);
            at += 1;
        }
    }
    run.flush(&mut out, body.len());
    if !r.sections.is_empty() {
        let closing = ":::\n".repeat(r.sections.len());
        out.push(&format!("{}{closing}", if body.ends_with('\n') { "" } else { "\n" }), at, true);
    }
    let versions = out.versions.take();
    if out.text == body {
        return Projection { versions, ..Projection::unchanged(body) };
    }
    out.map.push(Segment { unit: out.units, source: at, fixed: false });
    Projection { text: Cow::Owned(out.text), map: out.map, versions, ..Projection::unchanged(body) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(fault: &super::super::faults::Fault) -> Value {
        use super::super::faults::ConditionProblem::*;
        let mut out = json!({"problem": fault.problem.code()});
        match &fault.problem {
            UnknownAxis(axis) => out["axis"] = axis.as_ref().into(),
            UnknownValue { axis, value } => {
                if let Some(axis) = axis {
                    out["axis"] = axis.as_ref().into();
                }
                out["value"] = value.as_ref().into();
            }
            VariableUndefined(name) | VariableWithoutValue(name) | ReferenceLeftOut(name) => {
                out["name"] = name.as_ref().into();
            }
            _ => (),
        }
        if let Some(text) = &fault.condition {
            out["text"] = text.as_ref().into();
        }
        out["sourceStart"] = fault.range.start.into();
        out["sourceEnd"] = fault.range.end.into();
        out
    }

    /// Texts and styles written by 1.x, see `migration/review/cases.ts`.
    #[test]
    fn marks_the_versions_as_1_x_does() {
        let stored: Value = serde_json::from_str(include_str!("../../../../../migration/review/cases.json")).unwrap();
        let mut wrong = Vec::new();
        for (i, case) in stored["cases"].as_array().unwrap().iter().enumerate() {
            let config = json!({"variables":stored["variables"],
                "conditions":{"axes":stored["axes"], "active":case["active"], "review":true}});
            let text = case["text"].as_str().unwrap();
            let made = super::super::conditions(text, &config);
            if made.text != case["review"].as_str().unwrap() {
                wrong.push(i);
                if wrong.len() == 1 {
                    println!("{text}\n=== 1.x\n{}\n=== here\n{}", case["review"].as_str().unwrap(), made.text);
                }
            }
            let mut usual = config.clone();
            usual["conditions"]["review"] = false.into();
            let version = super::super::conditions(text, &usual);
            if version.text != case["usual"].as_str().unwrap() {
                wrong.push(i);
                if wrong.len() == 1 {
                    println!("{text}\n=== 1.x\n{}\n=== here\n{}", case["usual"].as_str().unwrap(), version.text);
                }
            }
            for (settings, list) in [(&config, "review"), (&usual, "usual")] {
                let mut settings = settings.clone();
                settings["conditions"]["variants"] = stored["variants"].clone();
                let found: Vec<_> = super::super::faults::read(text, &settings).iter().map(told).collect();
                let expected = case["warnings"][list].as_array().unwrap();
                if found != *expected {
                    wrong.push(i);
                    if wrong.len() == 1 {
                        println!("{list} {text}\n=== 1.x\n{expected:#?}\n=== here\n{found:#?}");
                    }
                }
            }
            // Each unit that was copied has the place that it came from.
            let source: Vec<u16> = text.encode_utf16().collect();
            let mut last = 0;
            for (unit, code) in made.text.encode_utf16().enumerate() {
                let at = made.original(unit);
                assert!(at >= last && at <= source.len());
                last = at;
                let segment = made.map.partition_point(|s| s.unit <= unit);
                if segment > 0 && !made.map[segment - 1].fixed {
                    assert_eq!(source[at], code);
                }
            }
        }
        assert!(wrong.is_empty(), "{} cases differ: {wrong:?}", wrong.len());
        let config = json!({"conditions":{"axes":stored["axes"]}});
        for list in ["markStyles", "chipStyles", "calloutStyles"] {
            let number = |v: &Value| serde_json::from_str::<Value>(&v.to_string().replace(".0,", ",")).unwrap();
            assert_eq!(number(&styles(&config, list).into()), stored["styles"][list], "{list}");
        }
    }
}
