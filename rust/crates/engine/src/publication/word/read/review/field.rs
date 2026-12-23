//! Independent fields may share a single facsimile block id. Resolve the
//! original UTF-16 value using the same grammar as the Markdown parser.
use super::{Edit, Result, Value, utf16};
use postext_parse::{attrs::match_heading_attrs, edges::is_js_whitespace};
use std::ops::Range;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Field {
    marker: usize,
    range: Range<usize>,
    delimiter: Option<char>,
    flag_or_id: bool,
}

#[derive(Default)]
pub(super) struct Fields {
    line: Range<usize>,
    fields: Vec<Field>,
}
impl Fields {
    pub fn at(&mut self, f: &Value, original: &[u16]) -> Result<Option<Field>> {
        let role = f["role"].as_str().unwrap_or_default();
        if !(role == "opener" || role.starts_with("heading") || role.starts_with("attr:heading:")) {
            return Ok(None);
        }
        let Some(start) = f["range"][0].as_u64().and_then(|i| usize::try_from(i).ok()) else { return Ok(None) };
        let Some(end) = f["range"][1].as_u64().and_then(|i| usize::try_from(i).ok()) else { return Ok(None) };
        // Validation of the complete map still happens in View::new.
        if start >= end || end > original.len() {
            return Ok(None);
        }
        self.find(original, start..end)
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
        let i = old.partition_point(|a| a.range.end < at.start);
        let Some(field) = old.get(i).filter(|a| a.range.start <= at.start && at.end <= a.range.end) else {
            return Ok(true);
        };
        let current = self.find(live, pos.clone())?;
        Ok(current.is_some_and(|new| original[field.marker..field.range.start] == live[new.marker..new.range.start]))
    }
}

impl Field {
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
        for e in edits.iter().filter(|e| e.reject.is_none()) {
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
        len > 0 || self.delimiter.is_some()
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
            f.safe(&[Edit { at: f.range.clone(), text: value.into(), kind: ChangeKind::Text, reject: None }])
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
