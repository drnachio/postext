use crate::{Diagnostic, Offset, SourceRange};
use serde_json::{Value, json};
use std::{borrow::Cow, collections::BTreeMap};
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
        if let Some(number) = number(&raw).or_else(|| sexagesimal(&raw)) {
            return whole(number);
        }
        if let Some(day) = timestamp(&raw) {
            return day.into();
        }
    }
    raw.into()
}

/// A number as JavaScript keeps it: `1984.0` and `1e3` are whole, and one
/// without an end says nothing.
fn whole(n: f64) -> Value {
    if n.fract() != 0. {
        return json!(n);
    }
    // Its shortest digits, then zeros.
    format!("{n}").parse::<i64>().map_or(json!(n), Value::from)
}

/// The numbers of YAML 1.1: decimal, `0x`, `0b`, octal with a leading zero,
/// and digits parted by `_`.
fn number(raw: &str) -> Option<f64> {
    let digits = raw.strip_prefix(['-', '+']).unwrap_or(raw);
    let sign = if raw.starts_with('-') { -1. } else { 1. };
    if matches!(digits, ".inf" | ".Inf" | ".INF") || matches!(raw, ".nan" | ".NaN" | ".NAN") {
        return Some(f64::INFINITY);
    }
    let clean = digits.replace('_', "");
    let counted = |digits: &str, radix: u32| {
        let value = |n: f64, c: char| Some(n * f64::from(radix) + f64::from(c.to_digit(radix)?));
        (!digits.is_empty()).then(|| digits.chars().try_fold(0., value))?
    };
    let based = if let Some(hex) = clean.strip_prefix("0x") {
        counted(hex, 16)
    } else if let Some(bin) = clean.strip_prefix("0b") {
        counted(bin, 2)
    } else if digits.len() > 1 && digits.starts_with('0') {
        counted(&clean[1..], 8)
    } else {
        None
    };
    let float = clean.contains(['.', 'e', 'E']);
    let plain = clean.starts_with(|c: char| c.is_ascii_digit())
        || clean.strip_prefix('.').is_some_and(|c| c.starts_with(|c: char| c.is_ascii_digit()));
    let decimal = plain && !digits.starts_with('_') && (float || clean.len() == 1 || !clean.starts_with('0'));
    based.or_else(|| clean.parse::<f64>().ok().filter(|_| decimal)).map(|n| sign * n)
}

/// `12:30` is a number of base 60 in YAML 1.1.
fn sexagesimal(raw: &str) -> Option<f64> {
    let digits = raw.strip_prefix(['-', '+']).unwrap_or(raw);
    let mut parts = digits.split(':');
    let first = parts.next().filter(|p| p.starts_with(|c: char| matches!(c, '1'..='9')))?;
    let mut total = number(first)?;
    let mut parts = parts.peekable();
    parts.peek()?;
    while let Some(part) = parts.next() {
        let (whole, rest) = part.split_once('.').filter(|_| parts.peek().is_none()).unwrap_or((part, ""));
        let digits = |s: &str, also: char| s.chars().all(|c| c.is_ascii_digit() || c == also);
        let value = whole.parse::<f64>().ok().filter(|n| *n < 60. && whole.len() < 3 && digits(whole, '0'))?;
        let rest = Some(rest).filter(|r| digits(r, '_'))?.replace('_', "");
        total = total * 60. + value + format!("0.{rest}0").parse::<f64>().ok()?;
    }
    Some(if raw.starts_with('-') { -total } else { total })
}

/// The day in UTC of a date with its time. Every output of 1.x keeps only the
/// day. A date without a time stays as it is written.
fn timestamp(raw: &str) -> Option<String> {
    let digits = |s: &str, most: usize| (1..=most).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    let field = |s: &str, max: i64| s.parse::<i64>().ok().filter(|n| digits(s, 2) && *n <= max);
    let (date, time) = raw.split_once(['T', 't', ' ', '\t'])?;
    let mut date = date.split('-');
    let year = date.next().filter(|y| y.len() == 4 && digits(y, 4))?.parse::<i64>().ok()?;
    let (month, day) = (field(date.next()?, 12)?, field(date.next()?, 31)?);
    if date.next().is_some() || month == 0 || day == 0 {
        return None;
    }
    let time = time.trim_matches([' ', '\t']);
    let end = time.find(|c: char| !c.is_ascii_digit() && c != ':' && c != '.').unwrap_or(time.len());
    let (clock, zone) = time.split_at(end);
    let (clock, part) = clock.split_once('.').unwrap_or((clock, "0"));
    let mut clock = clock.split(':');
    let mut next = |max: i64, long: usize| field(clock.next().filter(|s| s.len() >= long)?, max);
    let (hour, minute, second) = (next(24, 1)?, next(59, 2)?, next(59, 2)?);
    if clock.next().is_some() || part.is_empty() || !digits(part, part.len()) {
        return None;
    }
    let zone = zone.trim_start_matches([' ', '\t']);
    let shift = if zone.is_empty() || zone.eq_ignore_ascii_case("z") {
        0
    } else {
        let sign = if zone.starts_with('-') { -1 } else { 1 };
        let zone = zone.strip_prefix(['+', '-'])?;
        let (h, m) = zone.split_once(':').unwrap_or((zone, "00"));
        sign * (field(h, 99)? * 60 + field(m, 99).filter(|_| m.len() == 2)?)
    };
    // Days are counted from March, so that a leap day ends its year.
    let (y, m) = (if month < 3 { year - 1 } else { year }, (month + 9) % 12);
    let days = 365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (153 * m + 2) / 5 + day - 1;
    let days = days + (hour * 3600 + minute * 60 + second - shift * 60).div_euclid(86_400);
    let era = days.div_euclid(146_097);
    let of = days.rem_euclid(146_097);
    let year = (of - of / 1460 + of / 36_524 - of / 146_096) / 365;
    let rest = of - (365 * year + year / 4 - year / 100);
    let month = (5 * rest + 2) / 153;
    let day = rest - (153 * month + 2) / 5 + 1;
    let year = year + era * 400 + i64::from(month > 9);
    let month = if month < 10 { month + 3 } else { month - 9 };
    (0..=9999).contains(&year).then(|| format!("{year:04}-{month:02}-{day:02}"))
}

/// The front matter with quotes around each value that begins with a sign of
/// YAML, as `title: *Emma* revisited` or `author: @ana`. Such a value is text.
fn literal(source: &str) -> Cow<'_, str> {
    let blank = |c: char| matches!(c, ' ' | '\t');
    let indent = |line: &str| line.len() - line.trim_start_matches(blank).len();
    let mut out = String::new();
    let mut done = 0;
    let mut at = 0;
    // The lines further in than this belong to a value that is open.
    let mut open = None;
    let mut lines = source.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        let start = at;
        at += line.len();
        let body = line.trim_end();
        let mut from = indent(body);
        if body.len() == from || open.is_some_and(|n| from > n) {
            continue;
        }
        open = None;
        let mut column = from;
        let mut item = false;
        while let Some(rest) = body[from..].strip_prefix("- ") {
            (column, item) = (from, true);
            from = body.len() - rest.trim_start_matches(blank).len();
        }
        let own = &body[from..];
        let colon = own.match_indices(':').map(|(i, _)| i).find(|i| own[i + 1..].starts_with(blank));
        if let Some(i) = colon.filter(|_| !own.starts_with(['"', '\'', '[', '{', '#'])) {
            column = from;
            from += i + 1 + indent(&own[i + 1..]);
        } else if !item {
            continue;
        }
        let value = &body[from..];
        let end = value.match_indices('#').map(|(i, _)| i).find(|&i| value[..i].ends_with(blank));
        let value = value[..end.unwrap_or(value.len())].trim_end();
        let folded = |v: &str| v.trim_start_matches(|c: char| matches!(c, '+' | '-' | '1'..='9')).is_empty();
        let sign = match value.chars().next() {
            Some('*' | '@' | '\x60' | '%' | '!' | '&') => true,
            Some('-' | '?') => value.len() == 1 || value[1..].starts_with(blank),
            Some('|' | '>') if !folded(&value[1..]) => true,
            Some('|' | '>' | '"' | '\'' | '[' | '{') => {
                open = Some(column);
                false
            }
            _ => false,
        };
        // A value that goes on in the next line, or holds a field, stays.
        let more = lines.peek().is_some_and(|l| !l.trim().is_empty() && indent(l) > column);
        if sign && !more && !value.contains(": ") && !value.ends_with(':') {
            let from = start + from;
            out.extend([&source[done..from], "'", &value.replace('\'', "''"), "'"]);
            done = from + value.len();
        }
    }
    if done == 0 {
        return source.into();
    }
    out.push_str(&source[done..]);
    out.into()
}

// Drive the event API directly so no alias or include can expand before
// our limits apply. Depth is checked before allocating the next node.
pub(super) fn yaml(text: &str) -> std::result::Result<Value, String> {
    if text.len() > 8 << 20 {
        return Err("metadata exceeds 8 MiB".into());
    }
    let text = literal(text);
    let mut parser = Parser::new_from_str(&text);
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
                    // Of a key written twice the last one is read.
                    map.insert(key, next);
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
