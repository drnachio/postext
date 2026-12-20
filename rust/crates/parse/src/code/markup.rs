use super::{Kind::*, Language, Runs, first, space, spaces, starts, take, through, word};

fn prompt(line: &str) -> bool {
    let ends = |tail: &str| tail.is_empty() || tail.starts_with(' ');
    if ["$", "%", "#", ">", ">>>", "..."].iter().any(|s| line.strip_prefix(s).is_some_and(ends)) {
        return true;
    }
    if let Some((_before, rest)) = line.strip_prefix("PS ").and_then(|s| s.split_once('>'))
        && ends(rest)
    {
        return true;
    }
    let name = take(line, |b| word(b) || b".@-".contains(&b));
    name > 0
        && line[name..].starts_with([':', '~'])
        && line[name + 1..].split_once(['$', '#']).is_some_and(|(_, s)| ends(s))
}

pub(super) fn lines(code: &str, lang: Language, runs: &mut Runs<'_>) {
    let mut fenced = false;
    for (i, line) in code.split('\n').enumerate() {
        if i > 0 {
            runs.push(1, Plain);
        }
        if lang == Language::Console {
            runs.push(line.len(), if prompt(line) { Prompt } else { Output });
            continue;
        }
        let gap = spaces(line);
        let tail = &line[gap..];
        let short = line[..gap].chars().take(4).count() <= 3;
        let heading = take(tail, |c| c == b'#');
        if short && (tail.starts_with("\x60\x60\x60") || tail.starts_with("~~~")) {
            runs.push(line.len(), Meta);
            fenced = !fenced;
        } else if fenced {
            runs.push(line.len(), String);
        } else if short && (1..=6).contains(&heading) && tail[heading..].starts_with(space) {
            runs.push(line.len(), Keyword);
        } else {
            let end = runs.at + line.len();
            runs.push(gap, Plain);
            let digits = take(tail, |b| b.is_ascii_digit());
            let mark = if tail.starts_with(['-', '*', '+']) {
                1
            } else if digits > 0 && tail[digits..].starts_with(['.', ')']) {
                digits + 1
            } else {
                0
            };
            if mark > 0 && tail[mark..].starts_with(space) {
                runs.push(mark, Punctuation);
                runs.push(spaces(&tail[mark..]), Plain);
            } else if let Some(rest) = tail.strip_prefix('>') {
                runs.push(1, Comment);
                if rest.starts_with(space) {
                    runs.push(first(rest), Plain);
                }
            }
            inline(&code[runs.at..end], runs);
        }
    }
}

// Remember the next closing delimiter while testing nested openers.
// A run of unmatched brackets is visited at most twice.
fn closing(src: &[u8], start: usize, needle: u8, next: &mut usize) -> usize {
    if *next < start {
        *next = src[start..].iter().position(|&b| b == needle).map_or(src.len(), |i| start + i);
    }
    *next
}
fn inline(s: &str, runs: &mut Runs<'_>) {
    let mut at = 0;
    let mut plain = 0;
    let mut bracket = 0;
    let mut paren = 0;
    let b = s.as_bytes();
    while at < b.len() {
        let token = match b[at] {
            b'\x60' => s[at + 1..].find('\x60').filter(|&i| i > 0).map(|i| (at + 2 + i, String)),
            b'[' | b'!' if b[at] == b'[' || b.get(at + 1) == Some(&b'[') => {
                let start = at + 1 + usize::from(b[at] == b'!');
                let end = closing(b, start, b']', &mut bracket);
                if b.get(end + 1) == Some(&b'(') {
                    let to = closing(b, end + 2, b')', &mut paren);
                    (to < b.len()).then_some((to + 1, Function))
                } else {
                    None
                }
            }
            b'*' | b'_' => Some((at + 1 + usize::from(b.get(at + 1) == Some(&b[at])), Operator)),
            _ => None,
        };
        if let Some((end, k)) = token {
            runs.push(at - plain, Plain);
            runs.push(end - at, k);
            plain = end;
            at = end;
        } else {
            at += 1;
        }
    }
    runs.push(s.len() - plain, Plain);
}

fn name(b: u8) -> bool {
    word(b) || b":.-".contains(&b)
}
fn entity(s: &str) -> Option<usize> {
    let s = s.strip_prefix('&')?;
    let (skip, n) = if let Some(rest) = s.strip_prefix("#x") {
        (2, take(rest, |b| b.is_ascii_hexdigit()))
    } else if let Some(rest) = s.strip_prefix('#') {
        (1, take(rest, |b| b.is_ascii_digit()))
    } else {
        (0, take(s, |b| b.is_ascii_alphabetic()))
    };
    (n > 0 && s[skip + n..].starts_with(';')).then_some(skip + n + 2)
}
pub(super) fn html(code: &str, runs: &mut Runs<'_>) {
    let mut attr = false;
    while runs.at < code.len() {
        let s = &code[runs.at..];
        let ch = s.as_bytes()[0];
        if attr {
            let (n, k) = if s.starts_with(space) {
                (spaces(s), Plain)
            } else if ch == b'>' || s.starts_with("/>") || s.starts_with("?>") {
                attr = false;
                (if ch == b'>' { 1 } else { 2 }, Punctuation)
            } else if ch == b'=' {
                (1, Operator)
            } else if ch == b'"' || ch == b'\'' {
                (1 + through(&s[1..], &s[..1]), String)
            } else if starts(ch) || ch == b':' {
                (take(s, name), Variable)
            } else {
                (first(s), Punctuation)
            };
            runs.push(n, k);
        } else if let Some(rest) = s.strip_prefix("<!--") {
            runs.push(4 + through(rest, "-->"), Comment);
        } else if ch == b'<' {
            let lead = 1 + usize::from(matches!(s.as_bytes().get(1), Some(b'/' | b'!' | b'?')));
            if s.as_bytes().get(lead).is_some_and(u8::is_ascii_alphabetic) {
                runs.push(lead, Punctuation);
                runs.push(take(&s[lead..], name), if matches!(&s[..lead], "<?" | "<!") { Meta } else { Keyword });
                attr = true;
            } else {
                runs.push(1, Plain);
            }
        } else if let Some(n) = entity(s) {
            runs.push(n, Number);
        } else {
            runs.push(s.find(['<', '&']).unwrap_or(s.len()).max(1), Plain);
        }
    }
}
