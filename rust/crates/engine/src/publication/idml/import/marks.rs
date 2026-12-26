//! Render structured character runs into balanced Postext Markdown.
//! Ignoring a layer or trimming an edge borrows the original run text.
use super::super::super::literal::{bracketed, url};
use super::{escape::JOIN, escape_story, guard_block_start};
use crate::utf16::Utf16 as _;
use std::fmt::Write;
#[cfg(test)]
mod tests;

pub(super) const LINE: char = '\u{2028}';

#[derive(Clone, Debug, Default)]
pub(super) struct Segment {
    pub text: String,
    pub raw: bool,
    pub href: Option<String>,
    pub span: Option<String>,
    pub mark: Option<String>,
    pub when: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub small_caps: bool,
    pub underline: bool,
    pub strike: bool,
    pub script: Option<&'static str>,
    pub dir: Option<&'static str>,
    pub ruby: Option<(String, bool)>,
    pub tcy: bool,
    pub dots: Option<&'static str>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Layer {
    When,
    Span,
    Mark,
    Bold,
    Italic,
    Small,
    Under,
    Strike,
    Script,
    Dir,
    Href,
}
use Layer::*;
const LAYERS: [Layer; 11] = [When, Span, Mark, Bold, Italic, Small, Under, Strike, Script, Dir, Href];
impl Segment {
    pub fn raw(s: impl Into<String>) -> Self {
        Self { text: s.into(), raw: true, ..Default::default() }
    }
    fn value(&self, layer: Layer) -> Option<&str> {
        match layer {
            When => self.when.as_deref(),
            Span => self.span.as_deref(),
            Mark => self.mark.as_deref(),
            Bold => self.bold.then_some("b"),
            Italic => self.italic.then_some("i"),
            Small => self.small_caps.then_some("sc"),
            Under => self.underline.then_some("u"),
            Strike => self.strike.then_some("s"),
            Script => self.script,
            Dir => self.dir,
            Href => self.href.as_deref(),
        }
        .filter(|v| !v.is_empty())
    }
    fn decorated(&self) -> bool {
        self.ruby.is_some() || self.tcy || self.dots.is_some()
    }
    fn inherit(&mut self, prev: &Segment) {
        self.when.clone_from(&prev.when);
        self.span.clone_from(&prev.span);
        self.mark.clone_from(&prev.mark);
        self.bold = prev.bold;
        self.italic = prev.italic;
        self.small_caps = prev.small_caps;
        self.underline = prev.underline;
        self.strike = prev.strike;
        self.script = prev.script;
        self.dir = prev.dir;
    }
}
fn pieces<'a>(s: &'a str, mut predicate: impl FnMut(char) -> bool, mut emit: impl FnMut(&'a str, bool)) {
    let mut at = 0;
    let mut active = false;
    for (i, c) in s.char_indices() {
        let select = predicate(c);
        if select != active {
            if at < i {
                emit(&s[at..i], active)
            }
            at = i;
            active = select;
        }
    }
    if at < s.len() {
        emit(&s[at..], active)
    }
}
fn tidy(input: Vec<Segment>) -> Vec<Segment> {
    let mut out: Vec<Segment> = Vec::with_capacity(input.len());
    for mut seg in input {
        if seg.text.is_empty() {
            continue;
        }
        if seg.raw
            && seg.href.is_none()
            && let Some(prev) = out.last()
        {
            seg.inherit(prev)
        }
        if !seg.raw && seg.href.is_some() && seg.text.contains(['[', ']']) {
            let text = std::mem::take(&mut seg.text);
            pieces(
                &text,
                |c| matches!(c, '[' | ']'),
                |piece, brackets| {
                    let mut part = seg.clone();
                    part.text = piece.into();
                    if brackets {
                        part.href = None
                    }
                    out.push(part);
                },
            );
            continue;
        }
        if let Some(prev) = out.last_mut()
            && prev.raw == seg.raw
            && !prev.decorated()
            && !seg.decorated()
            && LAYERS.into_iter().all(|l| prev.value(l) == seg.value(l))
        {
            prev.text.push_str(&seg.text);
        } else {
            out.push(seg)
        }
    }
    out
}
#[derive(Clone, Copy)]
struct Part<'a> {
    seg: &'a Segment,
    text: &'a str,
    no_script: bool,
}
impl<'a> Part<'a> {
    fn key(self, l: Layer) -> Option<&'a str> {
        if self.no_script && l == Script { None } else { self.seg.value(l) }
    }
    fn room(self) -> bool {
        if !self.seg.raw {
            return false;
        }
        let s = self.text;
        if s.trim().is_empty() {
            return true;
        }
        let s = s.strip_prefix(' ').unwrap_or(s);
        let s = s.strip_suffix(' ').unwrap_or(s);
        s == ":tab"
            || s.strip_prefix(":tab{")
                .and_then(|v| v.strip_suffix('}'))
                .is_some_and(|v| !v.contains(['{', '}']) && v.utf16_len() <= 120)
    }
}
fn fixed(c: char) -> bool {
    matches!(c, '\u{a0}' | '\u{2000}'..='\u{200a}' | '\u{202f}')
}
fn edges<'a>(input: &[Part<'a>], layer: Layer) -> (String, Vec<Part<'a>>, String) {
    let strip = |c: char| c.is_whitespace() && (layer != Span || !fixed(c));
    let mut group = input.to_vec();
    let mut lead = String::new();
    let mut start = 0;
    for p in &mut group {
        if p.room() {
            lead.push_str(p.text)
        } else if p.seg.raw {
            break;
        } else {
            let rest = p.text.trim_start_matches(strip);
            lead.push_str(&p.text[..p.text.len() - rest.len()]);
            p.text = rest;
            if !p.text.is_empty() {
                break;
            }
        }
        start += 1;
    }
    group.drain(..start);
    let mut suffix = Vec::new();
    while let Some(p) = group.last_mut() {
        if p.room() {
            suffix.push(p.text)
        } else if p.seg.raw {
            break;
        } else {
            let rest = p.text.trim_end_matches(strip);
            suffix.push(&p.text[rest.len()..]);
            p.text = rest;
            if !p.text.is_empty() {
                break;
            }
        }
        group.pop();
    }
    (lead, group, suffix.into_iter().rev().collect())
}
fn leaf(segs: &[Part<'_>], brackets: bool, out: &mut String) {
    for (i, p) in segs.iter().enumerate() {
        let s = p.seg;
        if s.raw {
            out.push_str(p.text);
            continue;
        }
        let next = segs.get(i + 1).filter(|v| !v.seg.raw).and_then(|p| p.text.chars().next());
        let mut text = escape_story(p.text, out.chars().next_back(), next);
        if brackets || s.decorated() {
            text = bracketed(&text)
        }
        if let Some((ruby, group)) = &s.ruby {
            let rt = ruby.replace(['"', '{', '}'], "");
            let flag = if *group { " group" } else { "" };
            write!(out, r#":ruby[{text}]{{rt="{rt}"{flag}}}"#).unwrap();
        } else if s.tcy {
            write!(out, ":tcy[{text}]").unwrap()
        } else if let Some(dots) = s.dots {
            write!(out, ":dots[{text}]{dots}").unwrap()
        } else {
            out.push_str(&text)
        }
    }
}
fn wrap(out: &mut String, layer: Layer, value: &str, body: &str) {
    match layer {
        When => write!(out, ":when[{body}]{{{value}}}"),
        Href => write!(out, "[{body}]({})", url(value)),
        Span => write!(out, r#":span[{body}]{{style="{value}"}}"#),
        Mark => write!(out, r#":mark[{body}]{{style="{value}"}}"#),
        Bold => write!(out, "**{body}**"),
        Italic => write!(out, "*{body}*"),
        Small => write!(out, ":smallcaps[{body}]"),
        Under => write!(out, ":underline[{body}]"),
        Strike => write!(out, "~~{body}~~"),
        Script if value == "sup" => write!(out, "^{body}^"),
        Script => write!(out, "~{body}~"),
        Dir => write!(out, ":{value}[{body}]"),
    }
    .expect("String writer");
}
fn render(mut parts: &[Part<'_>], depth: usize, brackets: bool, out: &mut String) {
    let Some(&layer) = LAYERS.get(depth) else { return leaf(parts, brackets, out) };
    while let Some(first) = parts.first() {
        let value = first.key(layer);
        let n = 1 + parts[1..].iter().take_while(|p| p.key(layer) == value).count();
        let group = &parts[..n];
        parts = &parts[n..];
        let Some(value) = value else {
            render(group, depth + 1, brackets, out);
            continue;
        };
        let (lead, inner, trail) = edges(group, layer);
        out.push_str(&lead);
        if layer == Script && inner.iter().any(|p| !p.seg.raw && p.text.contains(char::is_whitespace)) {
            let mut chunks = Vec::new();
            for p in inner {
                if p.seg.raw {
                    chunks.push(p)
                } else {
                    pieces(p.text, char::is_whitespace, |text, no_script| chunks.push(Part { text, no_script, ..p }))
                }
            }
            render(&chunks, depth, brackets, out);
        } else if !inner.is_empty() {
            if matches!(layer, Bold | Italic) && out.ends_with(['*', '_']) {
                out.push(JOIN)
            }
            let mut body = String::new();
            render(&inner, depth + 1, brackets || matches!(layer, When | Span | Mark | Small | Under | Dir), &mut body);
            if layer == Span && body.starts_with(fixed) && out.trim().is_empty() {
                body.insert(0, JOIN)
            }
            wrap(out, layer, value, &body);
        }
        out.push_str(&trail);
    }
}
pub(super) fn markdown(input: Vec<Segment>) -> String {
    let segs = tidy(input);
    let parts: Vec<_> = segs.iter().map(|s| Part { seg: s, text: &s.text, no_script: false }).collect();
    let mut out = String::new();
    render(&parts, 0, false, &mut out);
    out
}
pub(super) fn line_breaks(text: String, inline: bool) -> String {
    if !text.contains(LINE) {
        return text;
    }
    let mut out = String::new();
    let mut lines = text.split(LINE).peekable();
    let mut first = true;
    while let Some(s) = lines.next() {
        let s = if first { s } else { s.trim_start_matches([' ', '\t']) };
        let s = if lines.peek().is_some() { s.trim_end_matches([' ', '\t']) } else { s };
        first = false;
        if s.trim().is_empty() {
            continue;
        }
        if out.is_empty() {
            out.push_str(s)
        } else if inline {
            out.push_str(" \\\\ ");
            out.push_str(s)
        } else {
            out.push_str("\\\n");
            out.push_str(&guard_block_start(s))
        }
    }
    out
}
