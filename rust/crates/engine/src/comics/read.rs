//! Match comic delimiters only in fences selected by the block parser.
//! The caller can also parse an isolated fence directly in a page editor.
use super::{Kind, Panel, Properties, Role, Script, Split, Utterance, parse::space};
use crate::{Offset, Parser, Result, markup::Text};
use postext_parse::attrs::scan_directive_attrs;
use std::{borrow::Cow, ops::Range};
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

/// Read inline lettering. Tabs and runs of spaces become one space.
/// Code delimiters protect punctuation without switching the lettering
/// face. [Text::original] points into the supplied UTF-16 content.
pub fn balloon_text(content: &str) -> Text {
    inline_text(content).0
}

pub(super) fn inline_text(content: &str) -> (Text, Box<[crate::markup::Isolate]>) {
    if content.contains('\t') { Parser::balloon(&content.replace('\t', " ")) } else { Parser::balloon(content) }
}

fn units(s: &str) -> usize {
    Offset::len_of(s).utf16
}

fn properties(blob: &str, at: usize, mut styles: Option<&mut Vec<String>>) -> Properties {
    let mut tokens = Vec::new();
    scan_directive_attrs(blob, &mut tokens);
    let mut props = Properties { range: Some(at..at + units(blob)), ..Properties::default() };
    for t in tokens {
        let key = if t.is_id_shorthand { "id" } else { &blob[t.key_start..t.key_end] };
        let (value, range) = if t.has_value {
            (&blob[t.val_start..t.val_end], at + t.val_start_u16 as usize..at + t.val_end_u16 as usize)
        } else {
            let end = at + t.end_u16 as usize;
            ("", end..end)
        };
        props.sources.insert(key.into(), range);
        if t.flag
            && let Some(flags) = styles.as_mut()
            && !matches!(
                key,
                "at" | "to"
                    | "tail"
                    | "join"
                    | "break"
                    | "rotate"
                    | "skew"
                    | "size"
                    | "color"
                    | "font"
                    | "style"
                    | "id"
                    | "vertical"
                    | "horizontal"
                    | "mode"
            )
        {
            flags.push(key.into());
        } else {
            props.values.insert(key.into(), value.into());
        }
    }
    props
}

fn suffix(after_name: &str, at: usize) -> Option<Properties> {
    let s = after_name.trim_matches(space);
    if s.is_empty() {
        return Some(Properties::default());
    }
    let blob = s.strip_prefix('{')?.strip_suffix('}')?;
    if blob.contains('}') {
        return None;
    }
    Some(properties(blob, at + units(after_name) - units(s) + 1, None))
}

// Match the chapter's UTF-16 offsets even when a hidden comment contains
// supplementary characters. Keep the original line structure and skip any
// allocation for the common case of uncommented scripts.
fn blank_comments(mut s: &str) -> Cow<'_, str> {
    let Some(mut at) = s.find("<!--") else { return Cow::Borrowed(s) };
    let mut blank = String::with_capacity(s.len());
    loop {
        blank.push_str(&s[..at]);
        let end = s[at + 4..].find("-->").map_or(s.len(), |i| at + 4 + i + 3);
        blank.extend(s[at..end].encode_utf16().map(|u| if u == 10 { '\n' } else { ' ' }));
        s = &s[end..];
        let Some(next) = s.find("<!--") else { break };
        at = next;
    }
    blank.push_str(s);
    Cow::Owned(blank)
}

#[derive(Clone, Copy)]
struct Line<'a> {
    raw: &'a str,
    start: Offset,
}
impl Line<'_> {
    fn trimmed(self) -> Range<usize> {
        let lead = self.raw.len() - self.raw.trim_start_matches(space).len();
        let first = self.start.utf16 + units(&self.raw[..lead]);
        first..first + units(self.raw.trim_matches(space))
    }
    fn header(self) -> Option<Panel> {
        let after = self.raw.trim_matches(space).strip_prefix("::panel")?;
        let header = self.trimmed();
        let properties = suffix(after, header.start + 7)?;
        let text = properties.enabled("text") == Some(true);
        Some(Panel { source: header.clone(), header, text: text.then_some(0..0), properties, items: Vec::new() })
    }
}

impl Script {
    /// Read the first page or strip at the beginning of a slice. An unrelated
    /// opening line returns `Ok(None)`. An incomplete script remains editable.
    pub fn parse(raw: &str) -> Result<Option<Self>> {
        let (opening, rest) = raw.split_once('\n').unwrap_or((raw, ""));
        let Some(label) = opening.trim_matches(space).strip_prefix(":::") else { return Ok(None) };
        let name = label.trim_start_matches(space);
        let (kind, after) = if let Some(after) = name.strip_prefix("page") {
            (Kind::Page, after)
        } else if let Some(after) = name.strip_prefix("strip") {
            (Kind::Strip, after)
        } else {
            return Ok(None);
        };
        let at = units(opening.trim_end_matches(space)) - units(after);
        let Some(mut properties) = suffix(after, at) else { return Ok(None) };
        properties.range.get_or_insert(at..at);

        let begin = raw.len() - rest.len();
        let mut stop = raw.len();
        let mut end = begin;
        let mut closed = false;
        for line in rest.split_inclusive('\n') {
            if line.trim_matches(space) == ":::" {
                closed = true;
                stop = end + line.trim_end_matches('\n').len();
                break;
            }
            end += line.len();
        }
        let body = blank_comments(&raw[begin..end]);
        let (panels, stray) = panels(&body, units(&raw[..begin]));
        let split = if let Some(authored) = properties.values.get("split") {
            Split::parse(authored)?
        } else {
            let mut s = String::from("*");
            for _ in 1..panels.len() {
                s.push_str(if kind == Kind::Page { " / *" } else { " | *" });
            }
            Split::parse(&s)?
        };
        Ok(Some(Self { kind, properties, panels, split, stray, closed, length: Offset::len_of(&raw[..stop]) }))
    }
}

fn panels(body: &str, start: usize) -> (Vec<Panel>, Vec<Range<usize>>) {
    let mut offset = Offset { utf8: 0, utf16: start };
    let mut authored = Vec::new();
    let mut stray = Vec::new();
    let mut before = Vec::new();
    let mut current = None;
    let mut lines = Vec::new();
    for raw in body.split_inclusive('\n') {
        let line = Line { raw: raw.trim_end_matches('\n'), start: offset };
        offset = offset + Offset::len_of(raw);
        if let Some(panel) = line.header() {
            if let Some(previous) = current.replace(panel) {
                authored.push(finish(previous, body, &lines));
            } else if !lines.is_empty() {
                before = items(body, &lines, true);
            }
            lines.clear();
        } else if !line.raw.trim_matches(space).is_empty() {
            if current.is_none() {
                stray.push(line.trimmed());
            }
            lines.push(line);
        }
    }
    if let Some(panel) = current {
        authored.push(finish(panel, body, &lines));
        if !before.is_empty() {
            before.append(&mut authored[0].items);
            authored[0].items = before;
        }
    } else if let (Some(first), Some(last)) = (stray.first(), stray.last()) {
        authored.push(Panel {
            source: first.start..last.end,
            header: first.start..first.start,
            properties: Properties::default(),
            text: None,
            items: items(body, &lines, true),
        });
    }
    (authored, stray)
}

fn finish(mut panel: Panel, body: &str, lines: &[Line<'_>]) -> Panel {
    let end = lines.last().map_or(panel.header.end, |line| line.trimmed().end);
    panel.source.end = end;
    if panel.text.is_some() {
        panel.text = Some(lines.first().map_or(end, |line| line.start.utf16)..end);
    } else {
        panel.items = items(body, lines, false);
    }
    panel
}

fn items(body: &str, mut lines: &[Line<'_>], stray: bool) -> Vec<Utterance> {
    let mut result = Vec::new();
    while let Some((&line, rest)) = lines.split_first() {
        let mut last = line;
        lines = rest;
        while let Some((next, rest)) = lines.split_first() {
            if !next.raw.starts_with("  ") && !next.raw.starts_with('\t') {
                break;
            }
            last = *next;
            lines = rest;
        }
        let value = line.raw.trim_start_matches(space);
        let label = line.trimmed().start;
        let header = head(value, label);
        let unlabelled = header.is_none();
        let (key, properties, styles, words) =
            header.unwrap_or_else(|| ("caption", Properties::default(), vec![], value));
        let role = match key {
            "caption" => Role::Caption,
            "note" => Role::Note,
            "sfx" => Role::Sound,
            _ => Role::Speech,
        };
        let start = label + units(&value[..value.len() - words.len()]);
        let end = last.trimmed().end.max(start);
        let from = line.start.utf8 + line.raw.len() - words.len();
        let to = last.start.utf8 + last.raw.trim_end_matches(space).len();
        let (text, isolates) = inline_text(&body[from..to.max(from)]);
        result.push(Utterance {
            key: key.into(),
            role,
            properties,
            styles,
            label: label..if unlabelled { label } else { label + units(key) },
            content: start..end,
            text,
            isolates,
            stray: stray || unlabelled,
        });
    }
    result
}

fn head(value: &str, label: usize) -> Option<(&str, Properties, Vec<String>, &str)> {
    let end = value.trim_start_matches(|c: char| {
        matches!(c, '_' | '.' | '-')
            || matches!(c.general_category_group(), GeneralCategoryGroup::Letter | GeneralCategoryGroup::Number)
    });
    let key = &value[..value.len() - end.len()];
    if key.is_empty() {
        return None;
    }
    let mut rest = end.trim_start_matches([' ', '\t']);
    let mut styles = vec![];
    let props = if let Some(attrs) = rest.strip_prefix('{') {
        let (blob, tail) = attrs.split_once('}')?;
        rest = tail.trim_start_matches([' ', '\t']);
        properties(blob, label + units(&value[..value.len() - attrs.len()]), Some(&mut styles))
    } else {
        Properties::default()
    };
    let text = rest.strip_prefix([':', '：'])?.trim_start_matches([' ', '\t', '\u{3000}']);
    Some((key, props, styles, text))
}
