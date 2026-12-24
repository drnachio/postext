//! Listing callouts retain line numbers and the authored escapes separately
//! from the code that is measured and printed.
use super::{Block, text::Builder};
use crate::Offset;
use serde_json::{Value, json};

fn enabled(v: &str) -> bool {
    !matches!(v.to_ascii_lowercase().trim(), "0" | "off" | "no" | "false")
}

fn integer(s: &str) -> bool {
    (1..=4).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit())
}

fn last(text: &str) -> Option<(&str, &str)> {
    let (a, b) = if let Some(s) = text.strip_suffix("-->") {
        s.rsplit_once("<!--")?
    } else {
        text.strip_suffix('>')?.rsplit_once('<')?
    };
    let mark = b.trim();
    (mark == "." || integer(mark)).then_some((a, mark))
}

fn comment<'a>(s: &'a str, extra: Option<&str>) -> Option<&'a str> {
    let set = ["//", "#", "--", ";;", ";", "%", "'"];
    let trim = s.trim_end();
    let before = if let Some(extra) = extra.filter(|s| !s.is_empty()) {
        trim.strip_suffix(extra)
    } else {
        set.iter().find_map(|c| trim.strip_suffix(c))
    }?;
    (before.is_empty() || before.ends_with(char::is_whitespace)).then_some(before.trim_end())
}

fn markers<'a>(line: &'a str, strip: bool, extra: Option<&str>) -> (&'a str, Vec<&'a str>) {
    let body = line.trim_end();
    let mut before = body.strip_suffix("*/").unwrap_or(body).trim_end();
    let mut found = vec![];
    while let Some((rest, mark)) = last(before) {
        if !rest.is_empty() && !rest.ends_with(char::is_whitespace) {
            break;
        }
        found.push(mark);
        before = rest.trim_end();
    }
    if !found.is_empty() {
        found.reverse();
        if body.ends_with("*/") {
            if let Some(prefix) = before.strip_suffix("/*") {
                return (if strip { prefix.trim_end() } else { body }, found);
            }
            return (line, vec![]);
        }
        if strip && let Some(prefix) = comment(before, extra) {
            return (prefix, found);
        }
        return (before, found);
    }
    if let Some(s) = body.strip_suffix('!').unwrap_or(body).strip_suffix(')')
        && let Some((left, n)) = s.rsplit_once('(')
        && integer(n)
        && let Some(prefix) = comment(left, extra)
    {
        return (if strip || body.ends_with('!') { prefix } else { left.trim_end() }, vec![n]);
    }
    (line, vec![])
}

pub(super) fn read(block: &mut Block, cfg: &Value) {
    let setting = block.attrs.get("callouts");
    if !setting.map_or_else(|| cfg["enabled"] == true, |s| enabled(s)) {
        return;
    }
    let mut result = vec![];
    if let Some(ranges) =
        setting.filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || ", -".contains(c)))
    {
        let rows = block.text.value.split('\n').count();
        for (i, s) in ranges.split([',', ' ']).filter(|s| !s.is_empty()).enumerate() {
            let (a, b) = s.split_once('-').unwrap_or((s, s));
            if let (Ok(a), Ok(b)) = (a.parse::<usize>(), b.parse::<usize>())
                && a > 0
                && b > 0
                && a.max(b) <= rows
            {
                result.push(json!({"line":a.min(b)-1,"lastLine":a.max(b)-1,"numbers":[i+1]}));
            }
        }
    } else {
        let strip = block.attrs.get("stripComment").map_or_else(|| cfg["stripComment"] != false, |s| enabled(s));
        let extra = block.attrs.get("calloutComment").map(String::as_str);
        let mut out = Builder::default();
        let mut start = 0;
        let mut auto = 0u32;
        for (index, line) in block.text.value.split('\n').enumerate() {
            if index > 0 {
                out.plain("\n", block.text.original(start - 1).unwrap());
            }
            let at = block.text.original(start).unwrap();
            let (kept, marks) = markers(line, strip, extra);
            if let Some((prefix, _)) = last(line.trim_end())
                && let Some(s) = prefix.strip_suffix('\\')
            {
                out.plain(s, at);
                out.plain(&line[prefix.len()..], at + Offset::len_of(prefix).utf16);
            } else {
                out.plain(kept, at);
            }
            if !marks.is_empty() {
                let mut numbers = vec![];
                for n in marks {
                    let n = n.parse::<u32>().unwrap_or(auto + 1);
                    auto = auto.max(n);
                    if !numbers.contains(&n) {
                        numbers.push(n);
                    }
                }
                result.push(json!({"line":index,"numbers":numbers}));
            }
            start += Offset::len_of(line).utf16 + 1;
        }
        block.text = out.finish();
    }
    if !result.is_empty() {
        block.model = Some(json!({"callouts":result}).into());
    }
}
