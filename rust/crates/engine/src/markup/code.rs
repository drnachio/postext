//! Listings: the fences around them, their information and indented code.
use super::{
    At, Attributes, BlockKind, Options, Text, edges,
    extended::{Extra, Issue, at, attrs},
    gfm,
    text::Builder,
};
use postext_parse::{arena::*, edges::is_blank_line, utf16::LineSpan};
use serde_json::json;

/// Width of a backtick run and total bytes through its matching close.
/// For an unmatched run both lengths are equal. Never reopen halfway
/// through a longer run. Bound the work on a succession of distinct,
/// unmatched lengths by the caller's inline scanning budget.
pub(super) fn ticks(s: &str, fuel: &mut usize) -> (usize, usize) {
    debug_assert!(s.starts_with('\x60'));
    let run = |t: &str| t.bytes().take_while(|&b| b == b'\x60').count();
    let open = run(s);
    let mut at = open;
    while *fuel > 0 {
        let Some(next) = s[at..].find('\x60') else {
            *fuel = fuel.saturating_sub(s.len() - at);
            break;
        };
        let width = run(&s[at + next..]);
        at += next + width;
        *fuel = fuel.saturating_sub(next + width);
        if width == open {
            return (open, at);
        }
    }
    (open, open)
}

/// The marker that opens a listing, what follows it and its indentation.
pub(super) fn fence(line: &str) -> Option<(&str, &str, usize)> {
    let trimmed = line.trim_start_matches(' ');
    let indent = line.len() - trimmed.len();
    let marker = trimmed.chars().next()?;
    if indent > 3 || !matches!(marker, '~' | '\x60') {
        return None;
    }
    let info = trimmed.trim_start_matches(marker);
    let size = trimmed.len() - info.len();
    if size < 3 || marker == '\x60' && info.contains(marker) {
        return None;
    }
    Some((&trimmed[..size], edges::trim(info), indent))
}

/// Whether a line closes the listing that `marker` opened.
pub(super) fn closes(line: &str, marker: &str) -> bool {
    let t = line.trim_start_matches(' ');
    line.len() - t.len() <= 3
        && t.strip_prefix(marker).is_some_and(|rest| {
            edges::trim(rest.trim_start_matches(marker.chars().next().unwrap_or_default())).is_empty()
        })
}

/// The language that opens the information, in lower case, and its attributes,
/// in braces or bare. Words that are no attribute are the title.
fn described(info: &str) -> (String, Attributes) {
    // A language does not stand in braces.
    let end = info.find(|c| c == '{' || edges::space(c)).unwrap_or(info.len());
    let (lang, rest) = info.split_at(end);
    let rest = edges::trim(rest);
    let braces = rest.strip_suffix('}').and_then(|s| s.rsplit_once('{')).filter(|(_, blob)| !blob.contains('}'));
    let (mut found, title) = if let Some((title, blob)) = braces {
        (attrs(blob), edges::trim(title))
    } else if rest.contains(['=', '＝']) {
        (attrs(rest), "")
    } else {
        (Attributes::new(), rest)
    };
    if !title.is_empty() {
        found.entry("title".into()).or_insert_with(|| title.into());
    }
    (lang.to_lowercase(), found)
}

/// How many bytes of white space reach the fourth column.
fn indentation(line: &str) -> Option<usize> {
    let mut column = 0;
    for (i, b) in line.bytes().enumerate() {
        column = match b {
            b' ' => column + 1,
            b'\t' => column - column % 4 + 4,
            _ => return None,
        };
        if column >= 4 {
            return Some(i + 1);
        }
    }
    None
}

fn lined(
    src: &str,
    lines: &[LineSpan],
    range: std::ops::Range<usize>,
    start: u32,
    cut: impl Fn(&str) -> usize,
) -> Text {
    let mut b = Builder::default();
    let (first, blank) = (range.start, !range.is_empty());
    for k in range {
        let raw = lines[k].slice(src);
        let cut = cut(raw);
        if k > first {
            b.plain("\n", (lines[k - 1].u16_end - start) as usize);
        }
        b.plain(&raw[cut..], (lines[k].u16_start - start) as usize + cut);
    }
    let text = b.finish();
    match lines.get(first) {
        // One line without words has a place, and no line has none.
        Some(line) if blank && text.value.is_empty() => Text::plain("", (line.u16_start - start) as usize),
        _ => text,
    }
}

const DIGITS: [std::ops::RangeInclusive<char>; 3] = ['0'..='9', '\u{660}'..='\u{669}', '\u{6f0}'..='\u{6f9}'];

/// Whether line `i` stands under an item of a list and is one too. The blocks
/// from `done` on are the scanner's.
fn continues_list(src: &str, lines: &[LineSpan], i: usize, done: usize) -> bool {
    let gap = |s: &str| s.starts_with([' ', '\t', '\u{3000}']);
    // An unordered item, or one with a number.
    let item = |k: usize| {
        let t = lines[k].slice(src).trim_start_matches([' ', '\t', '\u{3000}']);
        let number = |digits: &std::ops::RangeInclusive<char>| {
            let rest = t.trim_start_matches(|c| digits.contains(&c));
            rest.len() < t.len() && rest.strip_prefix(['.', ')']).is_some_and(gap)
        };
        (t.strip_prefix(['-', '*', '+']).is_some_and(gap), DIGITS.iter().any(number))
    };
    if !matches!(item(i), (true, _) | (_, true)) {
        return false;
    }
    let mut k = i;
    while let Some((above, _)) = edges::before(src, lines, k) {
        if above < done {
            return false;
        }
        match item(above) {
            (true, _) => return true,
            (_, true) => {
                // A number does not interrupt a paragraph.
                let Some(line) = above.checked_sub(1).filter(|&k| k >= done).map(|k| lines[k].slice(src)) else {
                    return true;
                };
                if is_blank_line(line) || postext_parse::edges::trim_line(line).starts_with(['#', '>']) {
                    return true;
                }
                if !matches!(item(above - 1), (true, _) | (_, true)) {
                    return false;
                }
                k = above;
            }
            _ => return false,
        }
    }
    false
}

impl Extra {
    pub(super) fn code(&mut self, src: &str, lines: &[LineSpan], i: usize, options: &Options<'_>) -> Option<usize> {
        let raw = lines[i].slice(src);
        if options.has(OPT_FENCES)
            && let Some((marker, info, indent)) = fence(raw)
        {
            return self.listing(src, lines, i, options, (marker, info, indent));
        }
        if !options.has(OPT_INDENTED_CODE)
            || i > 0 && !is_blank_line(lines[i - 1].slice(src))
            || indentation(raw).is_none()
            || continues_list(src, lines, i, self.done)
        {
            return None;
        }
        let mut end = i + 1;
        for (k, span) in lines.iter().enumerate().skip(end) {
            let s = span.slice(src);
            if is_blank_line(s) {
                continue;
            }
            if indentation(s).is_none() {
                break;
            }
            end = k + 1;
        }
        let mut item = at(lines, i, end, BlockKind::Code("".into()));
        item.1.text = lined(src, lines, i..end, lines[i].u16_start, |s| indentation(s).unwrap_or(0));
        self.save(i, end, item)
    }

    fn listing(
        &mut self,
        src: &str,
        lines: &[LineSpan],
        i: usize,
        options: &Options<'_>,
        (marker, info, indent): (&str, &str, usize),
    ) -> Option<usize> {
        let n = lines.len();
        let end = (i + 1..n).find(|&k| closes(lines[k].slice(src), marker)).unwrap_or(n);
        let stop = (end + 1).min(n);
        let (language, attrs) = described(info);
        let mut item: At = at(lines, i, stop, BlockKind::Code(language.as_str().into()));
        item.1.attrs = attrs;
        let lead = |s: &str| indent.min(s.len() - s.trim_start_matches(' ').len());
        let text = lined(src, lines, i + 1..end, lines[i].u16_start, lead);
        let format = match language.as_str() {
            "graphviz" => "dot",
            "puml" => "plantuml",
            "kern" => "humdrum",
            s => s,
        };
        let allowed =
            options.config["diagrams"]["inputs"].as_array().is_none_or(|a| a.iter().any(|entry| entry == format));
        let shown = item.1.attrs.contains_key("listing");
        if end == n {
            self.issues.push(Issue::new("unclosedCodeBlock", lines[i].u16_start as usize, lines[i].u16_end as usize));
            item.1.text = text;
        } else if !shown && options.has(OPT_SCORES) && matches!(format, "abc" | "musicxml" | "mei" | "humdrum") {
            item.1.kind = BlockKind::Score(format.into());
            item.1.model = Some(json!({"format":format,"source":&*text.value}).into());
        } else if !shown
            && options.has(OPT_DIAGRAMS)
            && allowed
            && matches!(format, "mermaid" | "plantuml" | "d2" | "dot")
        {
            let id = item.1.attrs.get("id").filter(|id| !id.is_empty()).cloned().unwrap_or_else(|| {
                let id = format!("diagram-{}", gfm::hash(&text.value));
                let count = self.diagrams.entry(id.clone()).or_default();
                *count += 1;
                if *count == 1 { id } else { format!("{id}-{count}") }
            });
            item.1.kind = BlockKind::Resource(id.as_str().into());
            item.1.model = Some(json!({"kind":"diagram","format":format,"source":&*text.value,"id":id}).into());
        } else {
            item.1.text = text;
            super::callouts::read(&mut item.1, &options.config["codeStyle"]["callouts"]);
        }
        self.save(i, stop, item)
    }
}
