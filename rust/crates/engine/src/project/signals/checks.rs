//! What a line or a text holds, before any parser reads it.
use super::word;

/// White space as JavaScript has it.
pub(super) fn space(c: char) -> bool {
    c == '\u{feff}' || c.is_whitespace() && c != '\u{85}'
}

pub(super) fn trim_start(s: &str) -> &str {
    s.trim_start_matches(space)
}

fn trim(s: &str) -> &str {
    s.trim_matches(space)
}

/// The lines as `^` and `$` bound them. A CRLF gives an empty one between.
pub(super) fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split(['\n', '\r', '\u{2028}', '\u{2029}'])
}

/// Whether some `name` is followed by what `test` accepts, white space apart.
pub(super) fn follows(text: &str, name: &str, test: impl Fn(&str) -> bool) -> bool {
    text.match_indices(name).any(|(i, _)| test(trim_start(&text[i + name.len()..])))
}

/// What follows the mark of a list item and its space.
fn item(s: &str, digits: fn(char) -> bool) -> Option<&str> {
    let tail = s.trim_start_matches(digits);
    let tail = if tail.len() < s.len() { tail.strip_prefix(['.', ')'])? } else { s.strip_prefix(['*', '+', '-'])? };
    tail.strip_prefix(space)
}

fn plain_item(s: &str) -> bool {
    item(s, |c| c.is_ascii_digit()).is_some()
}

/// A list item, numbered in Arabic digits too. A run mixes no scripts.
fn any_item(s: &str) -> bool {
    plain_item(s)
        || s.starts_with(|c| matches!(c, '\u{660}'..='\u{669}'))
            && item(s, |c| matches!(c, '\u{660}'..='\u{669}')).is_some()
        || s.starts_with(|c| matches!(c, '\u{6f0}'..='\u{6f9}'))
            && item(s, |c| matches!(c, '\u{6f0}'..='\u{6f9}')).is_some()
}

/// The fence of a container alone on its line, with its attributes.
fn fence<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let rest = trim(line).strip_prefix(":::").map(trim_start)?.strip_prefix(name)?;
    let rest = trim_start(rest);
    let whole = |s: &str| s.strip_prefix('{').and_then(|s| s.strip_suffix('}')).is_some_and(|s| !s.contains('}'));
    (rest.is_empty() || whole(rest)).then_some(rest)
}

pub(super) fn container(line: &str, name: &str) -> bool {
    fence(line, name).is_some()
}

fn closes(line: &str) -> bool {
    trim(line) == ":::"
}

pub(super) fn embed(line: &str) -> bool {
    let id = trim(line).strip_prefix("::resource").map(trim_start).and_then(|s| s.strip_prefix("{id=\""));
    id.and_then(|s| s.strip_suffix("\"}")).is_some_and(|s| !s.is_empty() && !s.contains('"'))
}

/// A picture on its line while a box is open.
pub(super) fn embedded_in_box(text: &str) -> bool {
    const KNOWN: [&str; 17] = [
        "callout",
        "paragraphs",
        "part",
        "columns",
        "paper",
        "diecut",
        "frame",
        "module",
        "exercise",
        "solution",
        "hint",
        "abstract",
        "acknowledgments",
        "acknowledgements",
        "data-availability",
        "conflict",
        "supplementary",
    ];
    let mut open = vec![];
    for line in text.split('\n') {
        if let Some(name) = KNOWN.iter().find(|name| container(line, name)) {
            open.push(*name == "callout");
        } else if closes(line) {
            open.pop();
        } else if open.contains(&true) && embed(line) {
            return true;
        }
    }
    false
}

/// A line that sets text off the leading of the body.
pub(super) fn off_grid(line: &str) -> bool {
    let s = trim_start(line);
    [":::", "```", "~~~", ">", "$$"].iter().any(|mark| s.starts_with(mark)) || plain_item(s)
}

/// The title of a heading, its attributes left out.
pub(super) fn heading(line: &str) -> Option<&str> {
    let s = trim_start(line);
    let title = s.trim_start_matches('#');
    if !(1..=6).contains(&(s.len() - title.len())) || !title.starts_with(space) {
        return None;
    }
    let end = title.trim_end_matches(space);
    let open = end.strip_suffix('}').and_then(|s| s.rfind(['{', '}']).filter(|&i| s[i..].starts_with('{')));
    Some(open.map_or(title, |i| &title[..i]))
}

/// A task, inside a quotation too.
pub(super) fn task(line: &str) -> bool {
    let mut s = trim_start(line);
    while let Some(rest) = s.strip_prefix('>') {
        s = trim_start(rest);
    }
    let body = s.strip_prefix(['-', '*', '+']).filter(|s| s.starts_with(space)).map(trim_start);
    let after = body.and_then(|s| ["[ ]", "[x]", "[X]"].iter().find_map(|mark| s.strip_prefix(mark)));
    after.is_some_and(|s| s.starts_with(space))
}

/// A line that ends in a colon, emphasis may close after it, and a list next.
pub(super) fn colon_list(text: &str) -> bool {
    let mut colon = false;
    text.split('\n').any(|line| {
        let found = colon && plain_item(trim_start(line));
        let s = trim(line);
        if !s.is_empty() {
            colon = s.trim_end_matches(['*', '_']).ends_with(':');
        }
        found
    })
}

/// An em or en dash with no space beside it, where a line may end.
pub(super) fn closed_dash(text: &str) -> bool {
    let before = |c: char| word(c) || ".,;:!?)]}…*_`~^\\".contains(c);
    let quote = |c: char| "\"'»”’“«".contains(c);
    let after = |c: char| word(c) || "([{¿¡«“‘„\"'*_`~^:\\<".contains(c);
    text.match_indices(['–', '—']).any(|(i, dash)| {
        let mut left = text[..i].chars().rev();
        let closed = match left.next() {
            Some(c) if before(c) => true,
            Some(c) if quote(c) => left.next().is_some_and(|c| before(c) || matches!(c, '\u{a0}' | '\u{202f}')),
            _ => false,
        };
        closed && text[i + dash.len()..].starts_with(after)
    })
}

/// Drops each span between two `mark`s of one line. An `empty` one may go too.
fn without_spans(s: &str, mark: char, empty: bool) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find(mark) {
        let inner = &rest[i + 1..];
        // Code takes at least one letter, which cannot be the mark either.
        match inner.find(mark).filter(|&n| empty || n > 0) {
            Some(n) => {
                out.push_str(&rest[..i]);
                rest = &inner[n + 1..];
            }
            None => {
                out.push_str(&rest[..=i]);
                rest = inner;
            }
        }
    }
    out + rest
}

/// `\\` before a space and more text, or a backslash that ends a line of a
/// paragraph or a quotation. Code, maths, headings and poems are passed over.
pub(super) fn forced_break(text: &str) -> bool {
    if !text.contains('\\') {
        return false;
    }
    let titled = |s: &str| heading(s).is_some();
    let opens = |s: &str| {
        let resource = s.strip_prefix("::resource");
        let resource = resource.is_some_and(|s| !s.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'));
        titled(s) || s.starts_with(":::") || s.starts_with("$$") || resource || any_item(s)
    };
    let (mut verse, mut display) = (false, false);
    let mut lines = text.split('\n').map(trim).peekable();
    while let Some(line) = lines.next() {
        if display {
            display = !line.ends_with("$$");
        } else if verse {
            verse = !closes(line);
        } else if line
            .strip_prefix(":::")
            .map(trim_start)
            .and_then(|s| s.strip_prefix("verse"))
            .is_some_and(|s| !s.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))
        {
            verse = true;
        } else if line.starts_with("$$") {
            display = !(line.len() > 2 && line.ends_with("$$"));
        } else if line.contains('\\') && !titled(line) {
            let body = line.strip_prefix('>').map_or(line, |s| s.strip_prefix(space).unwrap_or(s));
            let body = without_spans(&without_spans(body, '`', false), '$', true);
            if body.match_indices("\\\\").any(|(i, _)| {
                let rest = &body[i + 2..];
                let word = rest.trim_start_matches([' ', '\t']);
                word.len() < rest.len() && word.starts_with(|c| !space(c))
            }) {
                return true;
            }
            let next = lines.peek().copied().unwrap_or("");
            if body.ends_with('\\')
                && !any_item(&body)
                && !next.is_empty()
                && !opens(next)
                && next.starts_with('>') == line.starts_with('>')
            {
                return true;
            }
        }
    }
    false
}

/// Calls `found` for each poem with the layout it names, and whether it has
/// words and no divider.
pub(super) fn poems(text: &str, mut found: impl FnMut(Option<&str>, bool)) {
    let mut lines = text.split_inclusive('\n');
    while let Some(line) = lines.next() {
        let Some(attrs) = fence(line, "verse").filter(|_| line.ends_with('\n')) else { continue };
        let body: String = lines.by_ref().take_while(|l| !closes(l)).collect();
        let divided = body.contains("||")
            || body.match_indices("\\\\").any(|(i, _)| body[..i].ends_with(space) && body[i + 2..].starts_with(space));
        let layout = attrs.match_indices("layout").find_map(|(i, name)| {
            let value = trim_start(&attrs[i + name.len()..]).strip_prefix('=')?;
            (!attrs[..i].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_')).then_some(trim_start(value))
        });
        let layout = layout.map(|s| {
            let s = s.strip_prefix('"').unwrap_or(s);
            &s[..s.len() - s.trim_start_matches(|c: char| c.is_ascii_lowercase()).len()]
        });
        found(layout, !divided && !trim(&body).is_empty());
    }
}

/// Whether `line` opens a block of code.
pub(super) fn code_fence(line: &str) -> bool {
    let s = line.trim_start_matches(' ');
    let run = |c: char| s.len() - s.trim_start_matches(c).len();
    line.len() - s.len() <= 3 && (run('~') >= 3 || run('`') >= 3 && !s.trim_start_matches('`').contains('`'))
}

/// The first word after each run of backticks or tildes, in lower case.
pub(super) fn fence_words(text: &str) -> impl Iterator<Item = String> {
    lines(text).filter_map(|line| {
        let s = line.trim_start_matches([' ', '\t']);
        let mark = s.chars().next().filter(|c| matches!(c, '`' | '~'))?;
        let rest = s.trim_start_matches(mark);
        if line.len() - s.len() > 3 || s.len() - rest.len() < 3 {
            return None;
        }
        let rest = rest.trim_start_matches([' ', '\t']);
        let n = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(rest.len());
        Some(rest[..n].to_ascii_lowercase())
    })
}

/// A line of text ending in two spaces, with another after it.
pub(super) fn space_break(text: &str) -> bool {
    let mut lines = text.split('\n').peekable();
    while let Some(line) = lines.next() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let s = line.trim_end_matches(' ');
        if line.len() - s.len() >= 2
            && !s.is_empty()
            && !s.ends_with('\t')
            && lines.peek().is_some_and(|next| !trim(next).is_empty())
        {
            return true;
        }
    }
    false
}

pub(super) fn mathml(text: &str) -> bool {
    text.match_indices("math").any(|(i, name)| {
        let left = &text[..i];
        let prefix = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-');
        let left = left.strip_suffix(':').map_or(left, |s| s.trim_end_matches(prefix));
        left.ends_with('<') && text[i + name.len()..].starts_with(|c| matches!(c, '/' | '>') || space(c))
    })
}

/// The text after its front matter.
fn body(text: &str) -> &str {
    let s = text.strip_prefix('\u{feff}').unwrap_or(text);
    let blank = |s: &str| s.trim_end_matches(['\n']).trim_end_matches('\r').trim_matches([' ', '\t']).is_empty();
    let mut at = 0;
    for (i, line) in s.split_inclusive('\n').enumerate() {
        at += line.len();
        if i == 0 {
            if !line.ends_with('\n') || !line.strip_prefix("---").is_some_and(blank) {
                return text;
            }
        } else if i > 1 && line.strip_prefix("---").or_else(|| line.strip_prefix("...")).is_some_and(blank) {
            return &s[at..];
        }
    }
    text
}

/// A table, a rule, an image on its line, a link definition or an autolink.
pub(super) fn gfm(text: &str) -> bool {
    let text = body(text);
    text.split('\n').any(gfm_line) || text.split('<').skip(1).any(autolink)
}

fn gfm_line(line: &str) -> bool {
    let s = trim_start(line);
    if line[..line.len() - s.len()].encode_utf16().count() > 3 {
        return false;
    }
    s.starts_with("![") || s.starts_with("[![") || rule(line) || delimiter_row(s) || definition(s)
}

fn rule(line: &str) -> bool {
    let line = line.strip_suffix('\r').unwrap_or(line);
    let s = line.trim_start_matches(' ');
    let marks = || s.chars().filter(|c| !matches!(c, ' ' | '\t'));
    let first = marks().next().filter(|c| matches!(c, '-' | '*' | '_'));
    s.starts_with(['-', '*', '_']) && first.is_some_and(|m| marks().all(|c| c == m)) && marks().count() >= 3
}

/// A row with a pipe whose cells hold only a rule and its colons.
fn delimiter_row(line: &str) -> bool {
    let s = trim(line);
    if !s.contains('-') || !s.contains('|') || s.contains('\\') {
        return false;
    }
    let s = s.strip_prefix('|').unwrap_or(s);
    let s = s.strip_suffix('|').unwrap_or(s);
    s.split('|').all(|cell| {
        let c = trim(cell);
        let c = c.strip_prefix(':').unwrap_or(c);
        let c = c.strip_suffix(':').unwrap_or(c);
        !c.is_empty() && c.bytes().all(|b| b == b'-')
    })
}

/// Where `s` ends its run of letters up to `close`, a backslash guards one.
fn closed(s: &str, open: Option<char>, close: char) -> Option<usize> {
    let mut chars = s.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => _ = chars.next()?,
            _ if c == close => return Some(i),
            _ if Some(c) == open => return None,
            _ => (),
        }
    }
    None
}

/// `[label]: address "title"` alone on its line.
fn definition(line: &str) -> bool {
    let line = line.strip_suffix('\r').unwrap_or(line);
    let blanks = [' ', '\t'];
    let Some(s) = line.strip_prefix('[') else { return false };
    let Some(n) = closed(s, None, ']') else { return false };
    let label = &s[..n];
    if trim(label).is_empty() || label.starts_with(['^', '@']) {
        return false;
    }
    let Some(rest) = s[n + 1..].strip_prefix(':') else { return false };
    let rest = rest.trim_start_matches(blanks);
    let titled = |s: &str| {
        let t = s.trim_start_matches(blanks);
        let end = |open: Option<char>, close: char| {
            t.len() < s.len()
                && closed(&t[1..], open, close).is_some_and(|n| t[n + 2..].trim_matches(blanks).is_empty())
        };
        match t.chars().next() {
            None => true,
            Some('"') => end(None, '"'),
            Some('\'') => end(None, '\''),
            Some('(') => end(Some('('), ')'),
            _ => false,
        }
    };
    if let Some(n) = rest.strip_prefix('<').and_then(|s| s.find(['<', '>']).filter(|&n| s[n..].starts_with('>')))
        && titled(&rest[n + 2..])
    {
        return true;
    }
    let n = rest.find(space).unwrap_or(rest.len());
    n > 0 && titled(&rest[n..])
}

/// `scheme:address>` or `name@host>`, after its first bracket.
fn autolink(s: &str) -> bool {
    let Some(s) = s.find('>').map(|n| &s[..n]) else { return false };
    let scheme = s.split_once(':').is_some_and(|(name, rest)| {
        (2..=32).contains(&name.len())
            && name.starts_with(|c: char| c.is_ascii_alphabetic())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
            && !rest.contains(space)
    });
    scheme
        || s.split_once('@').is_some_and(|(name, host)| {
            !name.is_empty()
                && name.chars().all(|c| c.is_ascii_alphanumeric() || ".!#$%&'*+/=?^_`{|}~-".contains(c))
                && !host.is_empty()
                && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))
        })
}
