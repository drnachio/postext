use super::{
    Kind::{self, *},
    Language::{self, *},
    Runs, first, space, spaces, starts, take, through, word,
};

const JS_KEYS: &str = "break case catch class const continue debugger default delete do else export extends finally for from function if import in instanceof let new of return static super switch this throw try typeof var void while with yield async await as interface type enum implements private protected public readonly declare namespace abstract keyof infer satisfies get set";
const PY_KEYS: &str = "and as assert async await break class continue def del elif else except finally for from global if import in is lambda nonlocal not or pass raise return try while with yield match case";
const SH_KEYS: &str = "if then else elif fi for in do done while until case esac function select time return";
const SH_BUILTIN: &str = "echo cd export local read set unset shift source alias exit test printf pwd eval exec trap wait declare readonly let type umask";
const SQL_KEYS: &str = "select from where insert into values update set delete create table drop alter add primary key foreign references not null and or in is like join left right inner outer full cross on group by order having limit offset as distinct union all case when then else end exists between index view default unique check constraint begin commit rollback with returning asc desc if replace";
const SQL_TYPES: &str = "int integer bigint smallint serial varchar char text date time timestamp boolean real float double decimal numeric json jsonb blob uuid";

fn member(word: &str, list: &str) -> bool {
    word.len() <= 16 && list.split_ascii_whitespace().any(|key| key == word)
}
fn named(lang: Language, text: &str, rest: &str) -> Kind {
    // Match the bounded lookahead used by the public highlighter.
    let limit = rest.char_indices().take(65).nth(64).map_or(rest.len(), |(i, _)| i);
    let next = rest[..limit].trim_start_matches(space);
    let call = next.starts_with('(');
    let capital = text.as_bytes()[0].is_ascii_uppercase() && text.bytes().any(|c| c.is_ascii_lowercase());
    match lang {
        JavaScript if member(text, JS_KEYS) => Keyword,
        JavaScript if matches!(text, "true" | "false" | "null" | "undefined" | "NaN" | "Infinity") => Number,
        JavaScript if member(text, "string number boolean any unknown never object symbol bigint") => Type,
        Python if member(text, PY_KEYS) => Keyword,
        Python if matches!(text, "True" | "False" | "None") => Number,
        Python if matches!(text, "self" | "cls") => Variable,
        Shell if member(text, SH_KEYS) => Keyword,
        Shell
            if member(text, SH_BUILTIN)
                || next.strip_prefix('(').is_some_and(|s| s.trim_start_matches(space).starts_with(')')) =>
        {
            Function
        }
        Shell => Plain,
        Sql if text.len() <= 16 => {
            let mut s = [0; 16];
            let buf = &mut s[..text.len()];
            buf.copy_from_slice(text.as_bytes());
            buf.make_ascii_lowercase();
            let lower = std::str::from_utf8(buf).unwrap_or_default();
            if member(lower, SQL_KEYS) {
                Keyword
            } else if member(lower, SQL_TYPES) {
                Type
            } else if matches!(lower, "true" | "false") {
                Number
            } else if call {
                Function
            } else {
                Plain
            }
        }
        _ if call => Function,
        Python if capital => Type,
        JavaScript if capital && !text.contains('$') => Type,
        _ => Plain,
    }
}

fn number(s: &str, lang: Language) -> Option<usize> {
    let bytes = s.as_bytes();
    if lang == Shell {
        let n = take(s, |b| b.is_ascii_digit());
        return (n > 0 && !bytes.get(n).is_some_and(|&b| word(b) || b == b'.')).then_some(n);
    }
    let rich = matches!(lang, JavaScript | Python | Sql);
    let start = usize::from(!rich && s.starts_with('-'));
    let digit = |b: u8| b.is_ascii_digit() || rich && b == b'_';
    let mut n = start;
    if rich && s.starts_with('0') && s.len() > 2 {
        let radix = match bytes[1] {
            b'x' | b'X' => 16,
            b'b' | b'B' => 2,
            b'o' | b'O' => 8,
            _ => 0,
        };
        if radix != 0 {
            let size = take(&s[2..], |b| b == b'_' || char::from(b).is_digit(radix));
            if size > 0 {
                n = 2 + size;
            }
        }
    }
    let mut fallback = None;
    if n == start {
        let whole = bytes.get(n).is_some_and(u8::is_ascii_digit);
        if whole {
            n += take(&s[n..], digit);
        }
        if bytes.get(n) == Some(&b'.') {
            if !whole && !bytes.get(n + 1).is_some_and(u8::is_ascii_digit) {
                return None;
            }
            if whole {
                fallback = Some(n);
            }
            n += 1;
            n += take(&s[n..], digit);
        } else if !whole {
            return None;
        }
        if lang == Css {
            if bytes.get(n) == Some(&b'%') {
                return Some(n + 1);
            }
            return Some(n + take(&s[n..], |b| b.is_ascii_alphabetic()));
        }
        if matches!(bytes.get(n), Some(b'e' | b'E')) {
            let i = n + 1 + usize::from(matches!(bytes.get(n + 1), Some(b'+' | b'-')));
            if bytes.get(i).is_some_and(u8::is_ascii_digit) {
                n = i + take(&s[i..], |b| b.is_ascii_digit());
            }
        }
    }
    if rich {
        n += usize::from(bytes.get(n) == Some(&b'n'));
        if bytes.get(n).is_some_and(|&b| word(b) || b == b'$') {
            return fallback;
        }
    }
    Some(n)
}

fn quoted(s: &str, lang: Language) -> Option<(usize, Kind)> {
    let prefix = if lang == Python { s.bytes().take(2).take_while(|c| b"rRbBuUfF".contains(c)).count() } else { 0 };
    let text = &s[prefix..];
    let quote = *text.as_bytes().first()?;
    if !(quote == b'"' || quote == b'\'' && lang != Json || quote == b'\x60' && lang == JavaScript) {
        return None;
    }
    if lang == Python && text.as_bytes().starts_with(&[quote; 3]) {
        return Some((prefix + 3 + through(&text[3..], &text[..3]), String));
    }
    let multiline = matches!(lang, Shell | Sql) || quote == b'\x60';
    let escapes = lang != Sql && !(lang == Shell && quote == b'\'');
    let mut n = 1;
    let bytes = text.as_bytes();
    let mut key_end = None;
    while n < bytes.len() {
        let c = bytes[n];
        if c == quote {
            n += 1;
            if lang == Sql && bytes.get(n) == Some(&quote) {
                n += 1;
                continue;
            }
            break;
        }
        if c == b'\n' && !multiline {
            break;
        }
        if lang == Json && c == b':' {
            key_end = Some(n);
        }
        if c == b'\\' && escapes {
            if n + 1 == bytes.len() || !multiline && text[n + 1..].starts_with(['\n', '\r', '\u{2028}', '\u{2029}']) {
                break;
            }
            n += 1;
        }
        n += 1;
    }
    let variable =
        quote == b'"' && (lang == Sql || lang == Json && text[n..].trim_start_matches(space).starts_with(':'));
    // An unfinished JSON key can end at its last unescaped colon.
    // Prefer a complete key before backtracking, as in the host grammar.
    if !variable && let Some(i) = key_end {
        return Some((i, Variable));
    }
    Some((prefix + n, if variable { Variable } else { String }))
}

fn variable(s: &str) -> Option<usize> {
    let after = s.strip_prefix('$')?;
    let ch = *after.as_bytes().first()?;
    if ch == b'{' {
        let rest = &after[1..];
        let len = rest.find(['}', '\n']).unwrap_or(rest.len());
        return Some(len + 2 + usize::from(rest[len..].starts_with('}')));
    }
    if starts(ch) {
        return Some(1 + take(after, word));
    }
    b"0123456789#?@*!$-".contains(&ch).then_some(2)
}

fn css(s: &str) -> Option<(usize, Kind)> {
    let b = s.as_bytes()[0];
    let ident = |b| word(b) || b == b'-';
    if b == b'@' {
        let n = take(&s[1..], ident);
        if n > 0 {
            return Some((n + 1, Keyword));
        }
    }
    if s.starts_with("!important") {
        return Some((10, Keyword));
    }
    if b == b'#' {
        let n = take(&s[1..], |c| c.is_ascii_hexdigit());
        if (3..=8).contains(&n) && !s.as_bytes().get(n + 1).is_some_and(|&c| ident(c)) {
            return Some((n + 1, Number));
        }
    }
    let skip = usize::from(matches!(b, b'.' | b'#'));
    let id = &s[skip..];
    let n = take(id, ident);
    if n == 0 {
        return None;
    }
    if skip == 0 {
        let dashes = take(id, |c| c == b'-');
        let suffix = &s[n..];
        if dashes <= 2 && id.as_bytes().get(dashes).is_some_and(|&b| starts(b)) {
            let tail = suffix.trim_start_matches(space);
            if tail.starts_with(':') && (dashes > 0 || !tail.starts_with("::")) {
                return Some((n, Variable));
            }
        }
        if suffix.starts_with('(') {
            return Some((n, Function));
        }
        // Retest at most two dashes as a possible property name or
        // negative number. Rechecking the entire suffix is quadratic.
        if dashes > 2 {
            return Some((dashes - 2, Plain));
        }
    }
    if starts(id.as_bytes()[0]) { Some((skip + n, Type)) } else { None }
}

fn piece(s: &str, lang: Language, prev: Option<char>) -> (usize, Kind) {
    let b = s.as_bytes()[0];
    let gap = spaces(s);
    if gap != 0 {
        return (gap, Plain);
    }
    let comment = match lang {
        JavaScript | Json => s.starts_with("//"),
        Python => b == b'#',
        Sql => s.starts_with("--"),
        Shell => b == b'#' && prev.is_none_or(|c| space(c) || ";|&(".contains(c)),
        _ => false,
    };
    if comment {
        return (s.find(['\r', '\n', '\u{2028}', '\u{2029}']).unwrap_or(s.len()), Comment);
    }
    if matches!(lang, JavaScript | Json | Css | Sql) && s.starts_with("/*") {
        return (2 + through(&s[2..], "*/"), Comment);
    }
    if let Some(q) = quoted(s, lang) {
        return q;
    }
    if b == b'@'
        && matches!(lang, JavaScript | Python)
        && s.as_bytes().get(1).is_some_and(|&c| starts(c) || lang == JavaScript && c == b'$')
    {
        return (1 + take(&s[1..], |c| word(c) || c == if lang == JavaScript { b'$' } else { b'.' }), Meta);
    }
    if lang == Shell {
        if let Some(n) = variable(s) {
            return (n, Variable);
        }
        if b == b'-' && prev.is_none_or(space) {
            let start = if s.starts_with("--") { 2 } else { 1 };
            if s.as_bytes().get(start).is_some_and(u8::is_ascii_alphanumeric) {
                return (start + take(&s[start..], |c| word(c) || c == b'-'), Meta);
            }
        }
        if s.starts_with("$(") {
            return (2, Operator);
        }
    }
    if (b.is_ascii_digit() || matches!(b, b'.' | b'-'))
        && let Some(n) = number(s, lang)
    {
        return (n, Number);
    }
    if b.is_ascii_digit() {
        // A trailing identifier invalidates the run. Retain the last
        // digit as a potential base prefix and skip the other failures.
        return (take(s, |c| c.is_ascii_digit()).saturating_sub(1).max(1), Plain);
    }
    match lang {
        Json => {
            if let Some(t) = ["true", "false", "null"].iter().find(|t| s.starts_with(**t)) {
                return (t.len(), Number);
            }
        }
        Css => {
            if let Some(t) = css(s) {
                return t;
            }
        }
        _ if starts(b) || lang == JavaScript && b == b'$' => {
            let n =
                take(s, |c| word(c) || lang == JavaScript && c == b'$' || lang == Shell && matches!(c, b'.' | b'-'));
            return (n, named(lang, &s[..n], &s[n..]));
        }
        JavaScript if s.starts_with("...") => return (3, Operator),
        _ => (),
    }
    let (operators, punctuation): (&[u8], &[u8]) = match lang {
        Json => (b"", b"{}[],:"),
        Css => (b"", b"{}();,:>+~*[]="),
        Shell => (b"|&;<>()", b"=[]{}\\"),
        Sql => (b"<>=!+-*/%|", b"(),;."),
        JavaScript => (b"+-*/%=<>!&|^~?:", b"{}()[];,.@#\\"),
        _ => (b"+-*/%=<>!&|^~:", b"{}()[];,.@#\\"),
    };
    if operators.contains(&b) {
        let size = match lang {
            JavaScript if s.starts_with("=>") => 2,
            Python if s.starts_with("->") || s.starts_with("**") || s.starts_with("//") => 2,
            JavaScript | Python => take(s, |c| operators.contains(&c)),
            _ => 1,
        };
        return (size, Operator);
    }
    let kind = if punctuation.contains(&b) { Punctuation } else { Plain };
    (first(s), kind)
}

pub(super) fn scan(code: &str, lang: Language, out: &mut Runs<'_>) {
    while out.at < code.len() {
        let rest = &code[out.at..];
        let (n, k) = piece(rest, lang, code[..out.at].chars().next_back());
        debug_assert!(n > 0 && rest.is_char_boundary(n));
        out.merge(n, k);
    }
}
