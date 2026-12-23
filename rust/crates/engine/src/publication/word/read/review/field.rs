//! Independent fields may share a single facsimile block id. Resolve the
//! original UTF-16 value using the same grammar as the Markdown parser.
use super::{Edit, Result, Value, utf16};
use postext_parse::{attrs::match_heading_attrs, edges::is_js_whitespace};
use std::ops::Range;

#[derive(Clone, Debug, Eq, PartialEq)]
struct Figure {
    resource: std::sync::Arc<str>,
    role: crate::ResourceField,
    bracketed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Field {
    marker: usize,
    range: Range<usize>,
    delimiter: Option<char>,
    flag_or_id: bool,
    figure: Option<Figure>,
}

#[derive(Default)]
pub(super) struct Fields {
    line: Range<usize>,
    fields: Vec<Field>,
    figures: Option<Vec<Field>>,
}
impl Fields {
    pub fn at(&mut self, f: &Value, original: &[u16]) -> Result<Option<Field>> {
        let role = f["role"].as_str().unwrap_or_default();
        let picture = matches!(role, "caption" | "note") && f["target"]["kind"] == "markdown";
        if !(picture || role == "opener" || role.starts_with("heading") || role.starts_with("attr:heading:")) {
            return Ok(None);
        }
        let Some(start) = f["range"][0].as_u64().and_then(|i| usize::try_from(i).ok()) else { return Ok(None) };
        let Some(end) = f["range"][1].as_u64().and_then(|i| usize::try_from(i).ok()) else { return Ok(None) };
        // Validation of the complete map still happens in View::new.
        if start >= end || end > original.len() {
            return Ok(None);
        }
        if picture {
            let field = if role == "caption" { crate::ResourceField::Caption } else { crate::ResourceField::Note };
            return Ok(self
                .figure(original, &(start..end))?
                .filter(|v| v.figure.as_ref().is_some_and(|g| g.role == field)));
        }
        self.find(original, start..end)
    }

    fn figure(&mut self, original: &[u16], at: &Range<usize>) -> Result<Option<Field>> {
        if self.figures.is_none() {
            let source = crate::Source::new(utf16(original)?);
            let chapter = crate::Parser::new().read(0, &source, &Value::Null)?;
            let mut found = Vec::new();
            for (index, block) in chapter.blocks().enumerate() {
                let crate::BlockKind::Resource(key) = &block.kind else { continue };
                let Some(words) = block.figure.as_ref().and_then(|f| f.authored.as_ref()) else { continue };
                let Some(base) = chapter.range(index) else { continue };
                for role in [crate::ResourceField::Caption, crate::ResourceField::Note] {
                    let Some(word) = words.word(role).filter(|w| w.verbatim) else { continue };
                    let start = base.start.utf16 + word.source.start;
                    let end = base.start.utf16 + word.source.end;
                    if start == 0
                        || end > original.len()
                        || !original[start..end].iter().copied().eq(word.text.encode_utf16())
                    {
                        continue;
                    }
                    let prefix = char::from_u32(u32::from(original[start - 1]));
                    found.push(Field {
                        marker: start,
                        range: start..end,
                        delimiter: prefix.filter(|c| matches!(c, '"' | '\'' | '“' | '「')),
                        flag_or_id: false,
                        figure: Some(Figure { resource: key.clone(), role, bracketed: prefix == Some('[') }),
                    });
                }
            }
            found.sort_unstable_by_key(Field::start);
            self.figures = Some(found);
        }
        let fields = self.figures.as_deref().unwrap_or_default();
        Ok(at_range(fields, at).cloned())
    }

    pub fn live_figures(&self) -> &[Field] {
        self.figures.as_deref().unwrap_or_default()
    }

    fn find(&mut self, original: &[u16], at: Range<usize>) -> Result<Option<Field>> {
        let start = at.start;
        if !self.line.contains(&start) {
            let from = original[..start].iter().rposition(|&n| n == 10).map_or(0, |p| p + 1);
            let to = original[start..].iter().position(|&n| n == 10).map_or(original.len(), |p| start + p);
            self.line = from..to;
            self.fields.clear();
            let raw = utf16(&original[self.line.clone()])?;
            let mut attrs = Vec::new();
            if let Some((_, pos, _)) = match_heading_attrs(&raw, &mut attrs) {
                let base = from + raw[..pos].encode_utf16().count();
                for a in attrs {
                    let range = if a.has_value {
                        base + a.val_start_u16 as usize..base + a.val_end_u16 as usize
                    } else {
                        base + a.start_u16 as usize..base + a.end_u16 as usize
                    };
                    let delimiter = a.quoted.then(|| char::from_u32(u32::from(original[range.start - 1]))).flatten();
                    self.fields.push(Field {
                        marker: base + a.start_u16 as usize,
                        range,
                        delimiter,
                        flag_or_id: a.flag || a.is_id_shorthand,
                        figure: None,
                    });
                }
            }
        }
        let i = self.fields.partition_point(|a| a.range.end < start);
        Ok(self.fields.get(i).filter(|a| a.range.start <= start && at.end <= a.range.end).cloned())
    }

    /// The local diff can move unchanged text into a different property
    /// or change its delimiter. Compare the surrounding token too.
    pub fn compatible(
        &mut self,
        original: &[u16],
        old: &[Field],
        at: &Range<usize>,
        live: &[u16],
        pos: &Range<usize>,
    ) -> Result<bool> {
        let Some(field) = at_range(old, at) else {
            return Ok(true);
        };
        if field.figure.is_some() {
            return Ok(self
                .figure(live, pos)?
                .is_some_and(|new| new.figure == field.figure && new.delimiter == field.delimiter));
        }
        let current = self.find(live, pos.clone())?;
        Ok(current.is_some_and(|new| original[field.marker..field.range.start] == live[new.marker..new.range.start]))
    }
}

fn at_range<'a>(fields: &'a [Field], at: &Range<usize>) -> Option<&'a Field> {
    let i = fields.partition_point(|a| a.range.end < at.start);
    fields.get(i).filter(|a| a.range.start <= at.start && at.end <= a.range.end)
}

/// Check the prospective value, including unchanged text on both
/// sides of each hunk. A bracket in a link or an escaped bracket
/// does not close the word.
pub(super) fn check_lines(
    fields: &[Field],
    source: &[u16],
    changes: &mut [super::Change],
    order: &[usize],
) -> Result<()> {
    if !fields.iter().any(Field::bracketed) {
        return Ok(());
    }
    let mut groups = std::collections::BTreeMap::<usize, (&Field, Vec<usize>)>::new();
    for &i in order {
        let c = &changes[i];
        if let Some(field) = at_range(fields, &(c.start.utf16..c.end.utf16)).filter(|f| f.bracketed()) {
            groups.entry(field.range.start).or_insert_with(|| (field, vec![])).1.push(i);
        }
    }
    for (field, indices) in groups.into_values() {
        let mut next = Vec::<u16>::new();
        let mut pos = field.range.start;
        let mut safe = true;
        for &i in &indices {
            let c = &changes[i];
            if c.start.utf16 < pos {
                safe = false;
                break;
            }
            next.extend_from_slice(&source[pos..c.start.utf16]);
            next.extend(c.after.encode_utf16());
            pos = c.end.utf16;
        }
        next.extend_from_slice(&source[pos..field.range.end]);
        if !safe || !crate::markup::FigureWord::valid_line(&utf16(&next)?) {
            for i in indices {
                changes[i].status = super::ChangeStatus::Rejected;
                changes[i].reason = Some("figure-syntax");
            }
        }
    }
    Ok(())
}

impl Field {
    fn bracketed(&self) -> bool {
        self.figure.as_ref().is_some_and(|v| v.bracketed)
    }
    pub fn syntax(&self) -> &'static str {
        if self.figure.is_some() { "figure-syntax" } else { "heading-attribute" }
    }
    pub fn start(&self) -> usize {
        self.range.start
    }
}

impl Field {
    /// A quote typed inside the same straight delimiter uses its
    /// typographic form. Consider the character just outside this hunk.
    pub fn quote(&self, text: &mut String, previous: Option<u16>) {
        let Some(q @ ('"' | '\'')) = self.delimiter else { return };
        if !text.contains(q) {
            return;
        }
        let mut open = previous.is_none_or(|u| char::from_u32(u.into()).is_some_and(opens));
        *text = text
            .chars()
            .map(|c| {
                let val = if c != q {
                    c
                } else {
                    match (q, open) {
                        ('"', true) => '“',
                        ('"', false) => '”',
                        (_, true) => '‘',
                        (_, false) => '’',
                    }
                };
                open = opens(c);
                val
            })
            .collect();
    }

    /// Reject the whole field if a hunk would escape its syntax. A
    /// partial quote conversion must never strand a malformed property.
    pub fn safe(&self, edits: &[Edit]) -> bool {
        let mut len = self.range.len();
        for e in edits.iter().filter(|e| e.issue.is_none()) {
            if self.bracketed() {
                if e.at.start < self.range.start || e.at.end > self.range.end {
                    return false;
                }
                continue;
            }
            if self.flag_or_id
                || e.at.start < self.range.start
                || e.at.end > self.range.end
                || e.text.contains(['{', '}', '\r', '\n', '\u{2028}', '\u{2029}'])
            {
                return false;
            }
            match self.delimiter {
                Some('“') if e.text.contains('”') => return false,
                Some('「') if e.text.contains('」') => return false,
                Some(q @ ('\'' | '"')) if e.text.contains(q) => return false,
                None if e.text.chars().any(|c| is_js_whitespace(c) || matches!(c, '\'' | '"' | '“' | '「')) => {
                    return false;
                }
                _ => {}
            }
            len = len.saturating_sub(e.at.len()) + e.text.encode_utf16().count();
        }
        self.bracketed() || len > 0 || self.delimiter.is_some()
    }
}

fn opens(c: char) -> bool {
    is_js_whitespace(c) || matches!(c, '(' | '[' | '{' | '—' | '–' | '-')
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::publication::word::ChangeKind;
    use serde_json::json;

    #[test]
    fn only_boxes_inside_the_same_value_share_a_diff() {
        let line = "😀 other\n# 山{#p lead＝「Blue Moon」 first='Blue Moon' field=unquoted draft}";
        let src: Vec<_> = line.encode_utf16().collect();
        let mut fields = Fields::default();
        let mut field = |key: &str| {
            let at = line[..line.find(key).unwrap()].encode_utf16().count();
            fields.at(&json!({"role":"opener", "range":[at, at+1]}), &src).unwrap()
        };
        assert_eq!(field("山"), None);
        let same = field("Blue").unwrap();
        assert_eq!(same, field("Moon").unwrap());
        let other = field("Blue Moon'").unwrap();
        assert_ne!(same, other);
        assert!(field("draft").unwrap().flag_or_id);
        assert!(field("p lead").unwrap().flag_or_id);
        let bare = field("unquoted").unwrap();
        let accepts = |f: &Field, value: &str| {
            f.safe(&[Edit { at: f.range.clone(), text: value.into(), kind: ChangeKind::Text, issue: None }])
        };
        assert!(!accepts(&bare, ""));
        assert!(!accepts(&bare, "a b"));
        assert!(!accepts(&same, "before」after"));
        assert!(accepts(&same, "a b"));
        assert!(accepts(&other, ""));
        for before in [None, Some(32), Some(45), Some(0x2014), Some(0x2013), Some(0x3000)] {
            let mut s = "'sea'".to_string();
            other.quote(&mut s, before);
            assert_eq!(s, "‘sea’");
        }
        let mut s = "'s island".to_string();
        other.quote(&mut s, Some(u16::from(b'n')));
        assert_eq!(s, "’s island");
    }
}
