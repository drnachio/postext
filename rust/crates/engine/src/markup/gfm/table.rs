//! Tables of bars: a row of headings, a row of hyphens and the rows below.
use super::super::{At, BlockKind, Inline, Options, Parser, Strip, Text, edges, extended, inline};
use super::{hash, key, named};
use crate::utf16::Utf16 as _;
use postext_parse::utf16::LineSpan;
use serde_json::{Value, json};

/// The words of the line `Table: words {#id}`, and its name.
fn caption(line: &str) -> Option<(&str, Option<&str>)> {
    let (tag, words) = edges::trim(line).split_once(':')?;
    if !tag.eq_ignore_ascii_case("table") || words.contains(['\u{2028}', '\u{2029}']) {
        return None;
    }
    let words = edges::trim(words);
    let id = words.strip_suffix('}').and_then(|s| s.rsplit_once("{#")).filter(|(_, id)| named(id));
    Some(id.map_or((words, None), |(words, id)| (edges::trim(words), Some(id))))
}

/// Byte ranges of the written cells. Keep the escapes and spaces until
/// after splitting so a gap can be located in the original chapter.
fn fields(line: &str) -> Option<Vec<std::ops::Range<usize>>> {
    let mut parts = vec![];
    let mut start = 0;
    let mut chars = line.char_indices();
    while let Some((at, c)) = chars.next() {
        if c == '\\' {
            chars.next();
        } else if c == '|' {
            if start != 0 || !edges::trim(&line[..at]).is_empty() {
                parts.push(start..at);
            }
            start = at + 1;
        }
    }
    if start == 0 {
        return None;
    }
    let text = edges::trim_end(line);
    if !text.ends_with('|') || text.ends_with("\\|") {
        parts.push(start..line.len());
    }
    Some(parts)
}

fn cells(line: &str) -> Option<Vec<String>> {
    Some(fields(line)?.into_iter().map(|r| edges::trim(&line[r]).replace("\\|", "|")).collect())
}

/// Only the questions belong in the exercise index. The prose, links
/// and formatting stay in the model and are composed in their cells.
fn questions(src: &str, lines: &[LineSpan], header: usize, columns: usize, config: &Value) -> Text {
    let mut out = Strip::default();
    for (row, line) in lines.iter().enumerate().skip(header) {
        let raw = line.slice(src);
        if row == header + 1 || !raw.contains("[[") {
            continue;
        }
        let mut start = 0;
        let mut offset = (line.u16_start - lines[0].u16_start) as usize;
        for r in fields(raw).into_iter().flatten().take(columns) {
            let cell = &raw[r.clone()];
            if !cell.contains("[[") {
                continue;
            }
            offset += raw[start..r.start].utf16_len();
            start = r.start;
            let parsed = Parser::cell_contents(cell, config, true);
            for (span, value) in parsed.runs() {
                if let Inline::Object(name, inner) = &span.role
                    && name.as_ref() == "gap"
                    && let Some(at) = parsed.original_range(span.range.clone())
                {
                    let role = Inline::Object(name.clone(), inner.replace("\\|", "|").into());
                    out.object(value, role, &span.attrs, &span.marks, offset + at.start..offset + at.end);
                }
            }
        }
    }
    out.finish()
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
            longest = longest.max(edges::trim(part).chars().count());
            for token in part.split(edges::space) {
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
        if edges::trim_end(tag.strip_suffix('/').unwrap_or(tag)).eq_ignore_ascii_case("br") {
            result.push_str(edges::trim_end(&raw[from..i]));
            result.push('\n');
            from = i + 2 + tag.len();
            from = raw.len() - edges::trim_start(&raw[from..]).len();
        }
    }
    result.push_str(&raw[from..]);
    result
}

/// The words of a cell or a caption with its reference links written in full.
/// They are read later, without the definitions of the chapter.
fn linked(text: &str, options: &Options<'_>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    let mut i = 0;
    let mut code_fuel = text.len().saturating_mul(48);
    let close = |i: usize| {
        let mut fuel = text.len();
        inline::close(&text[i..], '[', ']', &mut fuel).map(|n| i + n)
    };
    while !options.links.is_empty()
        && let Some(c) = text[i..].chars().next()
    {
        let open = i;
        i += c.len_utf8();
        if c == '\\' {
            i += text[i..].chars().next().map_or(0, char::len_utf8);
        } else if c == '\x60' {
            i = open + super::super::code::ticks(&text[open..], &mut code_fuel).1;
        }
        let own = text[i..].starts_with(['^', '@', '[']) || text[i..].starts_with("-@");
        if c != '[' || own || text[..open].ends_with([':', '!', ']']) {
            continue;
        }
        let Some(end) = close(open) else { continue };
        let words = &text[open + 1..end];
        i = end + 1;
        let mut label = words;
        if text[i..].starts_with(['(', '{']) {
            continue;
        } else if text[i..].starts_with('[') {
            let Some(stop) = close(i) else {
                i = open + 1;
                continue;
            };
            label = Some(&text[i + 1..stop]).filter(|s| !s.is_empty()).unwrap_or(words);
            i = stop + 1;
        }
        if let Some(url) = options.links.get(&key(label)).filter(|_| !edges::trim(words).is_empty()) {
            out.push_str(&text[from..open]);
            out.push_str(&format!("[{words}](<{}>)", address(url)));
            from = i;
        }
    }
    out.push_str(&text[from..]);
    out
}

/// An address without the characters that would end it.
fn address(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for c in url.chars() {
        if matches!(c, '<' | '>') || edges::space(c) {
            c.encode_utf8(&mut [0; 4]).bytes().for_each(|b| out.push_str(&format!("%{b:02X}")));
        } else {
            out.push(c);
        }
    }
    out
}

/// Whether a line opens a block of its own, and so is no row.
fn block_start(s: &str) -> bool {
    let hashes = s.len() - s.trim_start_matches('#').len();
    let named = |s: &str| s.starts_with(':') || s.starts_with(|c: char| c.is_ascii_lowercase());
    [">", "$$", "~~~", "\x60\x60\x60"].iter().any(|mark| s.starts_with(mark))
        || s.strip_prefix("::").is_some_and(named)
        || (1..=6).contains(&hashes) && s[hashes..].starts_with(edges::space)
}

fn line<'a>(src: &'a str, lines: &[LineSpan], k: usize) -> Option<&'a str> {
    lines.get(k).map(|l| l.slice(src))
}

/// The headings and the marks under them that line `k` opens a table with.
fn opening(src: &str, lines: &[LineSpan], k: usize) -> Option<(Vec<String>, Vec<String>)> {
    let (header, rule) = (line(src, lines, k)?, line(src, lines, k + 1)?);
    if !rule.contains('-') || !rule.contains('|') || !header.contains('|') || block_start(edges::trim(header)) {
        return None;
    }
    let rules = cells(rule).filter(|rules| !rules.is_empty() && rules.iter().all(|s| ruled(s)))?;
    let headings = cells(header).filter(|cells| cells.len() == rules.len())?;
    Some((headings, rules))
}

fn ruled(s: &str) -> bool {
    let core = s.strip_prefix(':').unwrap_or(s);
    let core = core.strip_suffix(':').unwrap_or(core);
    !core.is_empty() && core.bytes().all(|b| b == b'-')
}

/// Whether two lines with bars look like a table to the scanner and are none.
pub(in crate::markup) fn false_table(src: &str, lines: &[LineSpan], k: usize) -> bool {
    let bars = |k| line(src, lines, k).is_some_and(|l| l.contains('|'));
    bars(k)
        && bars(k + 1)
        && line(src, lines, k + 1).is_some_and(|l| l.contains('-'))
        && opening(src, lines, k).is_none()
        // The marks under the headings of a table.
        && k.checked_sub(1).is_none_or(|k| opening(src, lines, k).is_none())
}

/// The table that line `i` opens, or whose caption it is, and the line after.
pub(in crate::markup) fn table(
    src: &str,
    lines: &[LineSpan],
    i: usize,
    options: &Options<'_>,
    exercise: bool,
) -> Option<(At, usize)> {
    let blank = |k| line(src, lines, k).is_some_and(|l| edges::trim(l).is_empty());
    let mut cap = None;
    let (header, (headings, rules)) = match opening(src, lines, i) {
        Some(found) => (i, found),
        None => {
            cap = Some(caption(line(src, lines, i)?)?);
            let k = i + 1 + usize::from(blank(i + 1));
            (k, opening(src, lines, k)?)
        }
    };
    let mut data = vec![headings];
    let mut end = header + 2;
    while let Some(row) = line(src, lines, end) {
        if block_start(edges::trim(row)) || caption(row).is_some() {
            break;
        }
        let Some(mut row) = cells(row) else { break };
        // Ragged plain text must not amplify into an unbounded rectangle.
        if (data.len() + 1).saturating_mul(rules.len()) > 1_000_000 {
            return None;
        }
        row.resize(rules.len(), String::new());
        data.push(row);
        end += 1;
    }
    let rows_end = end;
    let source = lines[header..end].iter().map(|l| edges::trim(l.slice(src))).collect::<Vec<_>>().join("\n");
    if cap.is_none() {
        let after = end + usize::from(blank(end));
        if let Some(next) = line(src, lines, after).and_then(caption) {
            cap = Some(next);
            end = after + 1;
        }
    }
    let (words, id) = cap.unwrap_or_default();
    let words = linked(&model_cell(words), options);
    let id = id.map(str::to_owned).unwrap_or_else(|| format!("gfm-table-{}", hash(&source)));
    let rows: Vec<Vec<_>> = data
        .iter()
        .enumerate()
        .map(|(r, row)| {
            row.iter()
                .enumerate()
                .map(|(c, cell)| {
                    let mut v = json!({"content":linked(&model_cell(cell), options)});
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
    let mut item = extended::at(lines, i, end, BlockKind::Resource(id.into()));
    item.1.model = Some(model.into());
    if exercise && source.contains("[[") {
        item.1.text = questions(src, &lines[i..rows_end], header - i, rules.len(), options.config);
    }
    Some((item, end))
}
