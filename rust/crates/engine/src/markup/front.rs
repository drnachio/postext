use crate::{Diagnostic, Offset, SourceRange};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use yaml_rust2::parser::{Event, Parser};
use yaml_rust2::scanner::TScalarStyle;

/// Parsed front matter. The original source and its line endings remain intact.
#[derive(Clone, Debug)]
pub struct FrontMatter {
    /// Accepted YAML or JSON mapping.
    pub metadata: Value,
    /// Start of body text in the original chapter, including any BOM.
    pub body: Offset,
    /// Top-level authored fields and their value positions.
    pub fields: BTreeMap<String, SourceRange>,
}

fn scalar(raw: String) -> Value {
    match raw.as_str() {
        "" | "~" | "null" | "Null" | "NULL" => return Value::Null,
        "true" | "True" | "TRUE" => return true.into(),
        "false" | "False" | "FALSE" => return false.into(),
        _ => (),
    }
    if raw.starts_with(['-', '+', '.']) || raw.starts_with(|c: char| c.is_ascii_digit()) {
        let clean = raw.replace('_', "");
        let digits = clean.trim_start_matches(['-', '+']);
        let sign = if clean.starts_with('-') { -1 } else { 1 };
        let radix = if let Some(hex) = digits.strip_prefix("0x") {
            Some((hex, 16))
        } else if let Some(bin) = digits.strip_prefix("0b") {
            Some((bin, 2))
        } else if digits.len() > 1 && digits.starts_with('0') && !digits.contains(['.', 'e', 'E']) {
            Some((&digits[1..], 8))
        } else {
            None
        };
        if let Some((digits, radix)) = radix {
            if let Ok(n) = i64::from_str_radix(digits, radix) {
                return (sign * n).into();
            }
        } else if let Ok(n) = clean.parse::<i64>() {
            return n.into();
        } else if let Ok(n) = clean.parse::<f64>()
            && n.is_finite()
        {
            return n.into();
        }
    }
    raw.into()
}

// Drive the event API directly so no alias or include can expand before
// our limits apply. Depth is checked before allocating the next node.
pub(super) fn yaml(text: &str) -> std::result::Result<Value, String> {
    if text.len() > 8 << 20 {
        return Err("metadata exceeds 8 MiB".into());
    }
    let mut parser = Parser::new_from_str(text);
    let mut stack: Vec<(Value, Option<String>)> = vec![];
    let mut root = None;
    for _ in 0..250_000 {
        let (event, mark) = parser.next_token().map_err(|error| error.to_string())?;
        let problem = |s: &str| format!("{s} at line {}", mark.line());
        let next = match event {
            Event::StreamStart | Event::DocumentStart | Event::DocumentEnd => continue,
            Event::StreamEnd => return Ok(root.unwrap_or(Value::Null)),
            Event::Alias(_)
            | Event::Scalar(_, _, _, Some(_))
            | Event::MappingStart(_, Some(_))
            | Event::SequenceStart(_, Some(_)) => return Err(problem("aliases and explicit tags are not supported")),
            Event::Scalar(raw, style, _, _) => {
                if style == TScalarStyle::Plain
                    && !stack.last().is_some_and(|(node, key)| node.is_object() && key.is_none())
                {
                    scalar(raw)
                } else {
                    Value::String(raw)
                }
            }
            Event::MappingStart(..) | Event::SequenceStart(..) => {
                if stack.len() >= 64 {
                    return Err(problem("metadata nesting exceeds 64 levels"));
                }
                stack.push((if matches!(event, Event::MappingStart(..)) { json!({}) } else { json!([]) }, None));
                continue;
            }
            Event::MappingEnd | Event::SequenceEnd => stack.pop().ok_or_else(|| problem("unmatched collection"))?.0,
            Event::Nothing => return Err(problem("empty event")),
        };
        match stack.last_mut() {
            Some((Value::Array(a), _)) => a.push(next),
            Some((Value::Object(map), key)) => {
                if let Some(key) = key.take() {
                    if map.insert(key, next).is_some() {
                        return Err(problem("duplicate field"));
                    }
                } else if let Value::String(s) = next {
                    *key = Some(s);
                } else {
                    return Err(problem("expected a scalar field name"));
                }
            }
            None if root.is_none() => root = Some(next),
            _ => return Err(problem("expected one metadata document")),
        }
    }
    Err("metadata event limit exceeded".into())
}

pub(crate) fn read(chapter: usize, text: &str, issues: &mut Vec<Diagnostic>) -> FrontMatter {
    let source = text.strip_prefix('\u{feff}').unwrap_or(text);
    let bom = text.len() - source.len();
    let mut out = FrontMatter { metadata: json!({}), body: Offset::len_of(&text[..bom]), fields: BTreeMap::new() };
    if !source.starts_with("---") || source.starts_with("----") {
        return out;
    }
    let mut lines = source.split_inclusive('\n');
    let head = lines.next().unwrap();
    let lang = head[3..].trim().to_ascii_lowercase();
    let start = bom + head.len();
    let mut end = start;
    let mut finish = text.len();
    for line in lines {
        if matches!(line.trim_end_matches([' ', '\t', '\r', '\n']), "---" | "...") {
            finish = end + line.len();
            break;
        }
        end += line.len();
    }
    out.body = Offset::len_of(&text[..finish]);
    let data = &text[start..end];
    let parsed = match lang.as_str() {
        "js" | "javascript" => Err("JavaScript front matter is never evaluated".into()),
        _ if data.len() > 8 << 20 => Err("metadata exceeds 8 MiB".into()),
        "json" if !data.trim().is_empty() => serde_json::from_str(data).map_err(|e| e.to_string()),
        _ => yaml(data),
    };
    match parsed {
        Ok(value) if value.is_object() => out.metadata = value,
        Ok(_) => return out,
        Err(error) => {
            issues.push(Diagnostic::warning("invalidFrontmatter", error).at(SourceRange {
                chapter,
                start: Offset::len_of(&text[..bom]),
                end: out.body,
            }));
            return out;
        }
    }
    let mut position = Offset::len_of(&text[..start]);
    for line in data.split_inclusive('\n') {
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim_end();
            if out.metadata.get(key).is_some() {
                let mut value = value.trim();
                let mut byte = line.len() - line.split_once(':').unwrap().1.trim_start_matches([' ', '\t']).len();
                if value.len() >= 2
                    && value.starts_with(['\'', '"'])
                    && value.as_bytes().first() == value.as_bytes().last()
                {
                    byte += 1;
                    value = &value[1..value.len() - 1];
                }
                let start = position + Offset::len_of(&line[..byte]);
                out.fields.insert(key.to_owned(), SourceRange { chapter, start, end: start + Offset::len_of(value) });
            }
        }
        position = position + Offset::len_of(line);
    }
    out
}
