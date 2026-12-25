use super::{BlockKind, Links, Options};
use postext_parse::utf16::LineSpan;
use serde_json::{Value, json};

pub(crate) fn key(label: &str) -> String {
    label.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

pub(super) fn definition(line: &str) -> Option<(String, String)> {
    let line = line.trim_start().strip_prefix('[')?;
    if line.starts_with(['^', '@']) {
        return None;
    }
    let (label, url) = line.split_once("]:")?;
    if label.is_empty() || label.contains(['[', ']']) {
        return None;
    }
    let url = url.split_whitespace().next()?.trim_matches(['<', '>']);
    Some((key(label), url.to_owned()))
}

pub(crate) fn definitions(src: &str) -> Links {
    let mut links = Links::new();
    let mut marker = "";
    for line in src.lines() {
        let t = line.trim_start();
        if !marker.is_empty() {
            if t.starts_with(marker) && t.trim_end_matches(char::is_whitespace).chars().all(|c| marker.starts_with(c)) {
                marker = "";
            }
        } else if let Some((m, _, _)) = super::extended::fence(line) {
            marker = m;
        } else if let Some((k, url)) = definition(line) {
            links.entry(k).or_insert(url);
        }
    }
    links
}

pub(super) fn hash(source: &str) -> String {
    let (mut h, mut n) = (5381u32, 0);
    for unit in source.encode_utf16() {
        h = h.wrapping_mul(33).wrapping_add(unit as u32);
        n += 1;
    }
    format!("{h:08x}{n:x}")
}

fn label(text: &str) -> (&str, Option<&str>) {
    if let Some((prefix, id)) = text.strip_suffix('}').and_then(|s| s.rsplit_once("{#"))
        && !id.is_empty()
        && id.chars().all(|c| c.is_alphanumeric() || "_:.-".contains(c))
    {
        return (prefix.trim_end(), Some(id));
    }
    (text, None)
}

fn caption(text: &str) -> Option<(&str, Option<&str>)> {
    let (tag, words) = text.split_once(':')?;
    if tag.eq_ignore_ascii_case("table") { Some(label(words.trim())) } else { None }
}

fn cells(text: &str) -> Option<Vec<String>> {
    let mut parts = vec![];
    let mut part = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(escaped) = chars.next()
        {
            if escaped != '|' {
                part.push('\\');
            }
            part.push(escaped);
        } else if c == '|' {
            parts.push(part.trim().to_owned());
            part.clear();
        } else {
            part.push(c);
        }
    }
    if parts.is_empty() {
        return None;
    }
    if !part.is_empty() || !text.ends_with('|') {
        parts.push(part.trim().to_owned());
    }
    if text.starts_with('|') {
        parts.remove(0);
    }
    Some(parts)
}

// A link contributes its label to the intrinsic column weight. Keep
// the destination in the authored cell, but do not reserve its length
// on the page. Consume each bracketed region at most once.
fn visible(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let label = &rest[open + 1..];
        let Some((words, after)) = label.split_once(']') else { break };
        let Some(target) = after.strip_prefix('(') else {
            out.push_str(&rest[..rest.len() - after.len()]);
            rest = after;
            continue;
        };
        let Some((_, suffix)) = target.split_once(')') else { break };
        let before = &rest[..open];
        out.push_str(before.strip_suffix('!').unwrap_or(before));
        out.push_str(words);
        rest = suffix;
    }
    out.push_str(rest);
    let mut remaining = out.chars().count();
    out.retain(|c| {
        remaining -= 1;
        !matches!(c, '*' | '_' | '\x60' | '~') && (c != '\\' || remaining == 0)
    });
    out
}

fn weight(cells: impl Iterator<Item = String>) -> f64 {
    let (mut longest, mut word) = (0, 0);
    for line in cells {
        let visible = visible(&line);
        for part in visible.split('\n') {
            longest = longest.max(part.trim().chars().count());
            for token in part.split_whitespace() {
                word = word.max(token.chars().count());
            }
        }
    }
    (word + 5) as f64 + longest.min(30).saturating_sub(word) as f64 * 0.5
}

fn model_cell(raw: &str) -> String {
    let mut result = String::new();
    let mut from = 0;
    for (i, _) in raw.match_indices('<') {
        if i < from {
            continue;
        }
        let Some((tag, _)) = raw[i + 1..].split_once('>') else { break };
        if tag.trim_end_matches('/').trim_end().eq_ignore_ascii_case("br") {
            result.push_str(raw[from..i].trim_end());
            result.push('\n');
            from = i + 2 + tag.len();
            from = raw.len() - raw[from..].trim_start().len();
        }
    }
    result.push_str(&raw[from..]);
    result
}

fn block_start(s: &str) -> bool {
    s.starts_with('>')
        || s.starts_with("::")
        || s.starts_with("$$")
        || s.starts_with("~~~")
        || s.starts_with("\x60\x60\x60")
        || s.starts_with('#') && s.trim_start_matches('#').starts_with(char::is_whitespace)
}

pub(super) fn table(src: &str, lines: &[LineSpan], i: usize) -> Option<(BlockKind, Value, usize)> {
    let line = |k| lines.get(k).map(|l: &LineSpan| l.slice(src).trim()).unwrap_or("");
    let mut cap = caption(line(i));
    let header = if cap.is_some() { i + 1 + usize::from(line(i + 1).is_empty()) } else { i };
    if !line(header).contains('|') || !line(header + 1).contains('-') || block_start(line(header)) {
        return None;
    }
    let headings = cells(line(header))?;
    let rules = cells(line(header + 1))?;
    if rules.is_empty()
        || headings.len() != rules.len()
        || !rules.iter().all(|s| {
            let core = s.strip_prefix(':').unwrap_or(s);
            let core = core.strip_suffix(':').unwrap_or(core);
            !core.is_empty() && core.bytes().all(|b| b == b'-')
        })
    {
        return None;
    }
    let mut data = vec![headings];
    let mut end = header + 2;
    while end < lines.len() && !block_start(line(end)) && caption(line(end)).is_none() {
        let Some(mut row) = cells(line(end)) else {
            break;
        };
        // Ragged plain text must not amplify into an unbounded rectangle.
        if (data.len() + 1).saturating_mul(rules.len()) > 1_000_000 {
            return None;
        }
        row.resize(rules.len(), String::new());
        data.push(row);
        end += 1;
    }
    let source = (header..end).map(line).collect::<Vec<_>>().join("\n");
    if cap.is_none() {
        let after = end + usize::from(line(end).is_empty());
        if let Some(next) = caption(line(after)) {
            cap = Some(next);
            end = after + 1;
        }
    }
    let (words, id) = cap.unwrap_or_default();
    let id = id.map(str::to_owned).unwrap_or_else(|| format!("gfm-table-{}", hash(&source)));
    let rows: Vec<Vec<_>> = data
        .iter()
        .enumerate()
        .map(|(r, row)| {
            row.iter()
                .enumerate()
                .map(|(c, cell)| {
                    let mut v = json!({"content":model_cell(cell)});
                    if r == 0 {
                        v["isHeader"] = true.into();
                    }
                    let rule = &rules[c];
                    match (rule.starts_with(':'), rule.ends_with(':')) {
                        (true, true) => v["align"] = "center".into(),
                        (true, false) => v["align"] = "left".into(),
                        (false, true) => v["align"] = "right".into(),
                        _ => (),
                    }
                    v
                })
                .collect()
        })
        .collect();
    let widths: Vec<_> = (0..rules.len()).map(|i| weight(data.iter().map(|row| model_cell(&row[i])))).collect();
    let mut model = json!({"id":id,"kind":"table","typeId":"unnumbered","table":{"model":{"rows":rows,"headerRowCount":1,"columnWidths":widths}}});
    if words.is_empty() {
        model["placement"] = json!({"position":"here"});
    } else {
        model["typeId"] = "table".into();
        model["caption"] = words.into();
    }
    Some((BlockKind::Resource(id.into()), model, end))
}

/// Text with the character after each backslash alone.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        out.extend(if c == '\\' { chars.next().or(Some(c)) } else { Some(c) });
    }
    out
}

/// Where the parenthesis of an address closes. The text starts after the
/// one that opens it.
fn destination_end(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let blank = |i: usize| matches!(bytes.get(i), Some(b' ' | b'\t' | b'\n' | b'\r'));
    let mut i = (0..).find(|i| !blank(*i))?;
    if bytes.get(i) == Some(&b'<') {
        i += 1;
        while *bytes.get(i)? != b'>' {
            if matches!(bytes[i], b'\n' | b'<') {
                return None;
            }
            i += if bytes[i] == b'\\' { 2 } else { 1 };
        }
        i += 1;
    } else {
        let mut depth = 0;
        while let Some(c) = bytes.get(i) {
            match c {
                b'\\' => i += 1,
                c if *c <= b' ' || *c == 0x7f => break,
                b'(' => depth += 1,
                b')' if depth == 0 => break,
                b')' => depth -= 1,
                _ => (),
            }
            i += 1;
        }
        if depth != 0 {
            return None;
        }
    }
    let after = (i..).find(|i| !blank(*i))?;
    let close = match bytes.get(after)? {
        c @ (b'"' | b'\'') if after > i => Some(*c),
        b'(' if after > i => Some(b')'),
        _ => None,
    };
    let mut end = after;
    if let Some(close) = close {
        end += 1;
        while *bytes.get(end)? != close {
            end += if bytes[end] == b'\\' { 2 } else { 1 };
        }
        end = (end + 1..).find(|i| !blank(*i))?;
    }
    (bytes.get(end) == Some(&b')')).then_some(end)
}

/// The alternative text and the address of the image at the start, and
/// what follows it.
fn image_at(text: &str) -> Option<(&str, &str, &str)> {
    let words = text.strip_prefix("![")?;
    let mut depth = 1;
    let mut escaped = false;
    let close = words.find(|c| {
        match c {
            _ if escaped => {
                escaped = false;
                return false;
            }
            '\\' => escaped = true,
            '[' => depth += 1,
            ']' => depth -= 1,
            _ => (),
        }
        depth == 0
    })?;
    let address = words[close + 1..].strip_prefix('(')?;
    let end = destination_end(address)?;
    Some((&words[..close], &address[..end], &address[end + 1..]))
}

/// The address and the title of a destination.
fn destination(text: &str) -> (String, Option<String>) {
    let text = text.trim();
    let (file, rest) = match text.strip_prefix('<') {
        Some(inner) => inner.split_once('>').unwrap_or((inner, "")),
        None => text.split_once(char::is_whitespace).unwrap_or((text, "")),
    };
    let rest = rest.trim();
    let title = rest
        .strip_prefix(['"', '\'', '('])
        .and_then(|s| s.strip_suffix(['"', '\'', ')']))
        .map(|s| plain(s).trim().to_owned())
        .filter(|s| !s.is_empty());
    (plain(file), title)
}

pub(super) fn image(source: &str, options: &Options<'_>) -> Option<(BlockKind, Value)> {
    let (original, name) = label(source);
    let mut href = None;
    let (alt, file, title) = if let Some(inner) = original.strip_prefix('[').filter(|s| s.starts_with("![")) {
        let (alt, address, rest) = image_at(inner)?;
        let link = rest.strip_prefix("](")?;
        let end = destination_end(link).filter(|end| end + 1 == link.len())?;
        href = Some(destination(&link[..end]).0);
        let (file, title) = destination(address);
        (alt, file, title)
    } else if let Some((alt, address, "")) = image_at(original) {
        let (file, title) = destination(address);
        (alt, file, title)
    } else {
        let (alt, rest) = original.strip_prefix("![")?.split_once(']')?;
        let label = rest.strip_prefix('[')?.strip_suffix(']')?;
        (alt, options.links.get(&key(if label.is_empty() { alt } else { label }))?.clone(), None)
    };
    if file.is_empty() {
        return None;
    }
    let id = name.map(str::to_owned).unwrap_or_else(|| format!("gfm-image-{}", hash(source)));
    let mut model = json!({"id":id,"kind":"image","typeId":"unnumbered","file":file,"alt":plain(alt).trim(),"placement":{"position":"here"}});
    if let Some(href) = href {
        model["link"] = href.into();
    }
    if let Some(title) = title {
        model["title"] = title.into();
    }
    Some((BlockKind::Resource(id.into()), model))
}
