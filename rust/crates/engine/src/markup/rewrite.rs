//! Conditional text is a view of one immutable source. Keep a sparse map
//! for edited regions, and borrow all ordinary chapters unchanged.
use super::{Annotation, At, BlockKind, code::fence, conditions::Scope, delta, edges, extended::attrs};
use crate::{Offset, Result, Source};
use serde_json::Value;
use std::borrow::Cow;
use std::sync::Arc;

#[derive(Clone, Copy)]
struct Segment {
    unit: usize,
    source: usize,
    fixed: bool,
}

pub(super) struct Projection<'a> {
    pub text: Cow<'a, str>,
    map: Vec<Segment>,
    layers: Vec<Vec<Segment>>,
    pending: Vec<(usize, Annotation)>,
    /// Uses of a term that no glossary defines, in units of the body.
    pub undefined: Vec<(std::ops::Range<usize>, String)>,
    /// Where its versions stand, if somebody asks for it.
    versions: Option<Box<versions::Versions>>,
}

impl<'a> Projection<'a> {
    fn unchanged(body: &'a str) -> Self {
        Self {
            text: Cow::Borrowed(body),
            map: vec![],
            layers: vec![],
            pending: vec![],
            undefined: vec![],
            versions: None,
        }
    }
    pub fn changed(&self) -> bool {
        !self.map.is_empty() || !self.layers.is_empty()
    }
    pub fn original(&self, unit: usize) -> usize {
        let n = self.layers.iter().rev().fold(unit, |n, layer| Self::lookup(layer, n));
        Self::lookup(&self.map, n)
    }
    fn lookup(map: &[Segment], unit: usize) -> usize {
        let i = map.partition_point(|j| j.unit <= unit);
        if i == 0 {
            return unit;
        }
        let segment = map[i - 1];
        segment.source + if segment.fixed { 0 } else { unit - segment.unit }
    }
    pub fn restore(&self, source: &Source, front: Offset, blocks: &mut [At]) -> Result<()> {
        let mut expansions = Vec::new();
        // An inserted word can cover just one position in the exchange
        // source map. Retain the whole expression for native selections.
        for (index, map) in std::iter::once(&self.map).chain(self.layers.iter()).enumerate() {
            for pair in map.windows(2).filter(|pair| pair[0].fixed && pair[1].source > pair[0].source) {
                let original = |n| {
                    if index == 0 {
                        return n;
                    }
                    let n = self.layers[..index - 1].iter().rev().fold(n, |n, layer| Self::lookup(layer, n));
                    Self::lookup(&self.map, n)
                };
                expansions.push(original(pair[0].source)..original(pair[1].source));
            }
        }
        expansions.sort_unstable_by_key(|r| r.start);
        expansions.dedup();
        let mut pending = self.pending.iter().peekable();
        let last = blocks.iter().rposition(|(_, b)| is_text(&b.kind));
        for (i, (start, block)) in blocks.iter_mut().enumerate() {
            let from = start.utf16;
            let base = if matches!(block.kind, BlockKind::Paragraph) && from > 0 {
                // A note added after the text stands at its end.
                (self.original(from - 1) + 1).min(source.len().utf16 - front.utf16)
            } else {
                self.original(from)
            };
            let block_end = block.length.utf16;
            let end = self.original(from + block_end);
            let original = |n: usize| self.original(from + n).saturating_sub(base);
            if let Some(figure) = &mut block.figure {
                super::figure::restore(figure, original);
            }
            *start = source.at_utf16(front.utf16 + base)?;
            block.length = delta(*start, source.at_utf16(front.utf16 + end)?);
            let first = expansions.partition_point(|r| r.start < base);
            let stop = expansions.partition_point(|r| r.start < end);
            if first < stop {
                block.text.expansions = expansions[first..stop].iter().map(|r| r.start - base..r.end - base).collect();
            }
            let text = block.text.clone();
            block.text.set_map((0..text.units()).map(|i| original(text.original(i).unwrap())));
            if text.jumps.iter().any(|j| j.reading) {
                for jump in Arc::make_mut(&mut block.text.jumps) {
                    jump.reading = text.reading_across(jump.display as usize);
                }
            }
            if text.spans.iter().any(|s| s.replacement.is_some()) {
                for span in Arc::make_mut(&mut block.text.spans) {
                    if let Some(r) = &mut span.replacement {
                        *r = original(r.start)..original(r.end);
                    }
                }
            }
            if !block.annotations.is_empty() {
                for a in Arc::make_mut(&mut block.annotations) {
                    a.range = original(a.range.start as usize) as i64..original(a.range.end as usize) as i64;
                    a.anchor = original(a.anchor as usize) as i64;
                }
            }
            if is_text(&block.kind) && pending.peek().is_some_and(|(at, _)| *at <= from + block_end || last == Some(i))
            {
                let mut marks = block.annotations.to_vec();
                while pending.peek().is_some_and(|(at, _)| *at <= from + block_end || last == Some(i)) {
                    let (_, mark) = pending.next().unwrap();
                    let mut mark = mark.clone();
                    if mark.range.is_empty()
                        && let Some(interval) =
                            expansions.get(expansions.partition_point(|r| r.start < mark.range.start as usize))
                        && interval.start == mark.range.start as usize
                    {
                        mark.range.end = interval.end as i64;
                    }
                    mark.range = (mark.range.start - base as i64)..(mark.range.end - base as i64);
                    mark.anchor -= base as i64;
                    marks.push(mark);
                }
                // One-line marks were projected out before reading the block.
                // Reunite them with the entries read after joining its lines.
                if block.annotations.iter().any(|m| matches!(&*m.name, "anchor" | "index")) {
                    marks.sort_by_key(|m| m.range.start);
                }
                block.annotations = marks.into();
            }
        }
        Ok(())
    }

    fn install(&mut self, mut out: Writer) {
        let n = units(&self.text);
        out.map.push(Segment { unit: out.units, source: n, fixed: false });
        self.text = Cow::Owned(out.text);
        self.layers.push(out.map);
    }
}
fn is_text(kind: &BlockKind) -> bool {
    matches!(kind, BlockKind::Heading(_) | BlockKind::Paragraph | BlockKind::Quote | BlockKind::ListItem(..))
}
mod anchors;
pub(super) use anchors::wrapped;
pub(crate) mod faults;
pub(crate) mod glossary;
pub(crate) mod mathml;
pub(crate) mod review;
pub(crate) mod unmarked;
pub(crate) mod versions;

#[derive(Default)]
struct Writer {
    text: String,
    units: usize,
    map: Vec<Segment>,
    /// The conditions of the text that is copied, and where they are told.
    holds: Vec<String>,
    versions: Option<Box<versions::Versions>>,
}

fn units(text: &str) -> usize {
    Offset::len_of(text).utf16
}

impl Writer {
    fn new(scope: &Scope<'_>) -> Self {
        Self { versions: scope.record.then(Box::default), ..Default::default() }
    }
    /// Text that stands under the current conditions.
    fn part(&mut self, range: std::ops::Range<usize>) {
        if let Some(versions) = &mut self.versions
            && !self.holds.is_empty()
            && !range.is_empty()
        {
            versions.parts.push(versions::Part { range, when: self.holds.clone() });
        }
    }
    fn push(&mut self, text: &str, at: usize, fixed: bool) {
        if text.is_empty() {
            return;
        }
        if self.map.last().is_none_or(|j| fixed || j.fixed || at != j.source + self.units - j.unit) {
            self.map.push(Segment { unit: self.units, source: at, fixed });
        }
        self.text.push_str(text);
        self.units += units(text);
    }
    /// Copy a line with the values of its variables and its phrases with a
    /// condition. In a review of every version `hidden` says whether the
    /// active one leaves the line out.
    fn inline<'a>(&mut self, mut s: &'a str, mut at: usize, scope: &Scope<'a>, depth: usize, hidden: Option<bool>) {
        if depth >= 32 {
            self.push(s, at, false);
            return;
        }
        while let Some(i) = s.find([':', '\x60', '\\']) {
            let before = &s[..i];
            self.push(before, at, false);
            at += units(before);
            s = &s[i..];
            let mut end = 1;
            let mut copy = true;
            if let Some(escaped) = s.strip_prefix('\\') {
                end += escaped.chars().next().map_or(0, char::len_utf8);
            } else if s.starts_with('\x60') {
                let rest = s.trim_start_matches('\x60');
                end = s.len() - rest.len();
                if let Some(n) = rest.find(&s[..end]) {
                    end = 2 * end + n;
                }
            } else if let Some(rest) = s.strip_prefix(":var{")
                && let Some((name, _)) = rest.split_once('}')
                && !name.contains('\n')
            {
                end = 6 + name.len();
                if let Some(value) = scope.variable(name.trim()) {
                    self.push(value, at, true);
                    if let Some(versions) = &mut self.versions {
                        versions.variables.push((at..at + units(&s[..end]), name.trim().to_owned()));
                    }
                    copy = false;
                } else if !name.trim().is_empty() {
                    scope.no_value(name.trim(), at..at + units(&s[..end]));
                    self.push(&format!("[{}]", name.trim()), at, true);
                    copy = false;
                }
            } else if let Some(rest) = s.strip_prefix(":when[")
                && let Some(close) = bracket(rest)
                && let Some(tail) = rest[close + 1..].strip_prefix('{')
                && let Some((test, _)) = tail.split_once('}')
            {
                end = 9 + close + test.len();
                if let Some(hidden) = hidden {
                    self.phrase(&rest[..close], test, at, scope, depth, hidden);
                } else if scope.check(test, at..at + units(&s[..end]), true) {
                    let open = scope.open(test);
                    let (inner, outer) = (open.is_some(), self.holds.len());
                    self.holds.extend(open);
                    if inner {
                        self.part(at + 6..at + 6 + units(&rest[..close]));
                    }
                    self.inline(&rest[..close], at + 6, scope, depth + 1, None);
                    self.holds.truncate(outer);
                } else {
                    scope.leave(&s[..end]);
                }
                copy = false;
            }
            if copy {
                self.push(&s[..end], at, false);
            }
            at += units(&s[..end]);
            s = &s[end..];
        }
        self.push(s, at, false);
    }
}

/// The end of a phrase. A blank line ends the search.
fn bracket(s: &str) -> Option<usize> {
    let mut nesting = 0;
    let mut escaped = false;
    for (i, c) in s.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            '\n' if s[i + 1..].starts_with('\n') => return None,
            '[' => nesting += 1,
            ']' if nesting == 0 => return Some(i),
            ']' => nesting -= 1,
            _ => (),
        }
    }
    None
}

/// Lines that follow each other, read together: a phrase may run over the end
/// of a line.
struct Run<'a, 's> {
    body: &'a str,
    scope: &'s Scope<'a>,
    /// First byte and unit, and the state of the lines in a review.
    start: Option<(usize, usize, Option<bool>)>,
}

impl<'a> Run<'a, '_> {
    fn add(&mut self, out: &mut Writer, byte: usize, unit: usize, hidden: Option<bool>) {
        if self.start.is_some_and(|(_, _, state)| state != hidden) {
            self.flush(out, byte);
        }
        self.start.get_or_insert((byte, unit, hidden));
    }
    fn flush(&mut self, out: &mut Writer, end: usize) {
        if let Some((byte, unit, hidden)) = self.start.take() {
            out.inline(&self.body[byte..end], unit, self.scope, 0, hidden);
        }
    }
}

#[derive(Clone, Copy)]
struct Frame {
    colons: usize,
    visible: bool,
    chain: Option<bool>,
}

pub(super) fn read<'a>(
    body: &'a str,
    config: &'a Value,
    context: Option<(&crate::Document, usize)>,
    notes: &glossary::Footnoted,
    formulas: bool,
) -> Projection<'a> {
    let mut p = conditions(body, config);
    if glossary::has_uses(&p.text) {
        glossary::expand(&mut p, &config["glossary"], context, notes);
    }
    // The value of a variable can hold a formula too.
    if formulas && super::mathml::found(&p.text) {
        mathml::expand(&mut p);
    }
    if p.text.contains(":index") || p.text.contains(":anchor{") || p.text.contains("]{#") {
        anchors::extract(&mut p, config["codeStyle"]["blocks"] != false);
    }
    blank(&mut p);
    p
}

/// Take the lines `::section{…}` for blank ones.
fn blank(p: &mut Projection<'_>) {
    let lines = edges::sections(&p.text);
    if lines.is_empty() {
        return;
    }
    let text = std::mem::take(&mut p.text);
    let mut out = Writer::default();
    let mut from = 0;
    for line in lines {
        out.push(&text[from..line.start], out.units, false);
        out.push(&" ".repeat(units(&text[line.clone()])), out.units, false);
        from = line.end;
    }
    out.push(&text[from..], out.units, false);
    p.text = text;
    p.install(out);
}

fn conditions<'a>(body: &'a str, config: &'a Value) -> Projection<'a> {
    if faults::marked(body) { project(body, config, &Scope::new(config)) } else { Projection::unchanged(body) }
}

fn project<'a>(body: &'a str, config: &'a Value, scope: &Scope<'a>) -> Projection<'a> {
    if review::asked(config) {
        return review::read(body, scope);
    }
    let mut stack = Vec::<Frame>::new();
    let mut section = None;
    let mut code: Option<&str> = None;
    let mut last = None;
    let mut out = Writer::new(scope);
    let mut terms = scope.plain.then(versions::Terms::default);
    let mut run = Run { body, scope, start: None };
    let mut at = 0;
    let mut end = 0;
    for raw in body.split_inclusive('\n') {
        let byte = end;
        end += raw.len();
        let line = raw.strip_suffix('\n').unwrap_or(raw);
        let t = line.trim();
        let heading = t.len() - t.trim_start_matches('#').len();
        let heading =
            if (1..=6).contains(&heading) && t[heading..].starts_with(char::is_whitespace) { heading } else { 0 };
        if code.is_none()
            && section.is_some_and(|(level, depth)| heading > 0 && heading <= level && depth == stack.len())
        {
            section = None;
        }
        if let Some(terms) = terms.as_mut().filter(|_| code.is_none() && heading > 0) {
            terms.heading(heading);
        }
        // The conditions of a line, if they are not those after it.
        let (mut own, mut within) = (None, None);
        let visible = stack.last().is_none_or(|f| f.visible) && section.is_none();
        let mut keep = visible;
        let mut literal = true;
        if let Some(marker) = code {
            if t.starts_with(marker) && t.trim_matches(marker.chars().next().unwrap()).is_empty() {
                code = None;
            }
        } else if let Some((marker, ..)) = fence(line) {
            code = Some(marker);
        } else {
            literal = false;
            let place = || {
                let start = at + units(&line[..line.len() - line.trim_start().len()]);
                start..start + units(t)
            };
            let rest = t.trim_start_matches(':');
            let n = t.len() - rest.len();
            let (_, name, inner) = review::container(t).unwrap_or_default();
            let blob = t.strip_suffix('}').and_then(|s| s.rsplit_once('{')).map_or("", |(_, x)| x);
            if matches!(name, "when" | "otherwise") {
                let blob = inner.unwrap_or_default();
                if name == "otherwise" && last.is_none() {
                    scope.stray(place());
                }
                let already = name == "otherwise" && last.take().unwrap_or(true);
                let show = visible && scope.check(blob, place(), false) && !already;
                let every = terms.as_mut().is_some_and(|t| t.branch(name == "otherwise", scope.open(blob)));
                stack.push(Frame { colons: n, visible: show, chain: Some(already || show && !every) });
                keep = false;
                last = None;
            } else if n >= 3 && rest.is_empty() {
                if let Some(i) = stack.iter().rposition(|f| n == 3 || f.colons == n) {
                    let frame = stack[i];
                    last = frame.chain;
                    keep &= last.is_none();
                    stack.truncate(i);
                    if let Some(terms) = &mut terms {
                        within = Some(terms.here(None));
                        terms.close(i);
                    }
                    if section.is_some_and(|(_, d)| d > i) {
                        section = None;
                    }
                }
            } else {
                if !t.is_empty() {
                    last = None;
                    if let Some(terms) = &mut terms {
                        terms.end_chain();
                    }
                }
                if visible
                    && scope.read_attrs
                    && (heading != 0 || n >= 2)
                    && blob.contains("when")
                    && let Some(test) = attrs(blob).get("when")
                {
                    if scope.check(test, place(), false) {
                        own = scope.open(test);
                    } else {
                        if heading != 0 {
                            section = Some((heading, stack.len()));
                        }
                        keep = false;
                    }
                }
                if heading != 0
                    && let Some(terms) = &mut terms
                {
                    terms.section(heading, own.take());
                }
                if !name.is_empty()
                    && !matches!(
                        name,
                        "pagebreak"
                            | "numbering"
                            | "columnbreak"
                            | "space"
                            | "toc"
                            | "index"
                            | "bibliography"
                            | "solutions"
                    )
                {
                    stack.push(Frame { colons: n, visible: keep, chain: None });
                    if let Some(terms) = &mut terms {
                        terms.open(own.take());
                    }
                }
            }
        }
        if keep && let Some(terms) = &terms {
            let here = within.unwrap_or_else(|| terms.here(own));
            if here != out.holds {
                run.flush(&mut out, byte);
                out.holds = here;
            }
            out.part(at..at + units(line));
        }
        if keep && !literal {
            run.add(&mut out, byte, at, None);
            at += units(raw);
            continue;
        }
        run.flush(&mut out, byte);
        if keep {
            out.push(line, at, false);
        } else {
            scope.leave(line);
        }
        at += units(line);
        if raw.ends_with('\n') {
            out.push("\n", at, false);
            at += 1;
        }
    }
    run.flush(&mut out, body.len());
    let versions = out.versions.take();
    if out.text == body {
        return Projection { versions, ..Projection::unchanged(body) };
    }
    out.map.push(Segment { unit: out.units, source: at, fixed: false });
    Projection { text: Cow::Owned(out.text), map: out.map, versions, ..Projection::unchanged(body) }
}
