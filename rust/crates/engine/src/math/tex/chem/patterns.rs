//! The patterns of the chemistry rules, each tried at the start.
use super::super::parser::{bad, word};
use crate::Result;

#[derive(Debug)]
pub(super) struct Found {
    pub groups: Vec<String>,
    pub used: usize,
}
impl Found {
    pub fn text(&self) -> &str {
        self.groups.first().map_or("", String::as_str)
    }
}
const GREEK: &str = " alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau \
    upsilon phi chi psi omega Gamma Delta Theta Lambda Xi Pi Sigma Upsilon Phi Psi Omega ";

fn at(s: &str) -> char {
    s.chars().next().unwrap_or('\0')
}
fn spaces(s: &str) -> usize {
    s.len() - s.trim_start().len()
}
fn digits(s: &str) -> usize {
    s.bytes().take_while(u8::is_ascii_digit).count()
}
fn among(s: &str, all: &[&str]) -> Option<usize> {
    all.iter().find(|a| s.starts_with(**a)).map(|a| a.len())
}
fn letter(s: &str) -> bool {
    at(s).is_ascii_alphabetic()
}
fn sign(s: &str) -> usize {
    usize::from(s.starts_with(['+', '-']))
}
/// 1, 1.5, 1,5 and, unless a digit has to come first, .5
fn number(s: &str, bare: bool) -> Option<usize> {
    let n = digits(s);
    let tail = &s[n..];
    let point = if n > 0 { tail.starts_with(['.', ',']) } else { bare && tail.starts_with('.') };
    let part = if point { digits(&tail[1..]) } else { 0 };
    if part > 0 { Some(n + 1 + part) } else { Some(n).filter(|n| *n > 0) }
}
fn signed(s: &str, bare: bool) -> Option<usize> {
    let k = sign(s);
    number(&s[k..], bare).map(|n| n + k)
}
fn greek(s: &str) -> Option<usize> {
    let t = s.strip_prefix('\\')?;
    let n = word(t);
    if n == 0 || !GREEK.contains(&format!(" {} ", &t[..n])) {
        return None;
    }
    let tail = &t[n..];
    let gap = spaces(tail);
    Some(
        1 + n
            + if gap > 0 {
                gap
            } else if tail.starts_with("{}") {
                2
            } else {
                0
            },
    )
}
fn lowercase_greek(s: &str) -> bool {
    let t = s.strip_prefix('$').unwrap_or(s);
    let named = greek(t).filter(|_| t[1..].starts_with(|c: char| c.is_ascii_lowercase()));
    let n = match named {
        Some(n) => n,
        None if ('α'..='ω').contains(&at(t)) => at(t).len_utf8(),
        None => return false,
    };
    let tail = &t[n..];
    let tail = tail.strip_prefix('$').unwrap_or(tail);
    tail == "{}" || tail.trim().is_empty()
}
fn letters(s: &str) -> usize {
    let mut n = 0;
    while let Some(c) = s[n..].chars().next() {
        n += match c {
            'a'..='z' | 'A'..='Z' | 'α'..='ω' | 'Α'..='Ω' | '?' | '@' => c.len_utf8(),
            _ => match greek(&s[n..]) {
                Some(k) => k,
                None => break,
            },
        }
    }
    n
}
fn control(s: &str) -> Option<usize> {
    let n = word(s.strip_prefix('\\')?);
    if n > 0 { Some(n + 1) } else { None }
}
type Test = fn(&str) -> Option<usize>;
fn opener(s: &str) -> Option<usize> {
    control(s).filter(|n| s[*n..].starts_with('{')).map(|n| n + 1)
}
fn state(s: &str) -> Option<usize> {
    let t = s.strip_prefix('(')?;
    let n = t.bytes().take_while(u8::is_ascii_lowercase).count();
    ((1..=3).contains(&n) && t[n..].starts_with([')', ','])).then_some(n + 1)
}
enum Is<'a> {
    Text(&'a str),
    Test(Test),
}
use Is::{Test as By, Text};
impl Is<'_> {
    fn len(&self, s: &str) -> Option<usize> {
        match self {
            Text(t) => s.starts_with(t).then_some(t.len()),
            By(f) => f(s),
        }
    }
}
/// A balanced group: what comes before it, its first characters, and its
/// end. The end belongs to the text when `keep` is set.
fn group(s: &str, before: &str, open: Is, end: Is, keep: bool) -> Result<Option<(String, usize)>> {
    let Some(t) = s.strip_prefix(before) else { return Ok(None) };
    let Some(first) = open.len(t) else { return Ok(None) };
    let mut depth = 0;
    let mut i = first;
    while let Some(c) = t[i..].chars().next() {
        if depth == 0
            && let Some(n) = end.len(&t[i..])
        {
            let text = &t[..if keep { i + n } else { i }];
            return Ok(Some((text.to_owned(), before.len() + i + n)));
        }
        match c {
            '{' => depth += 1,
            '}' if depth == 0 => return Err(bad("extra closing brace")),
            '}' => depth -= 1,
            _ => {}
        }
        i += c.len_utf8();
    }
    Ok(None)
}
fn single(g: Option<(String, usize)>) -> Option<Found> {
    g.map(|(s, used)| Found { groups: vec![s], used })
}
/// Two groups in a row.
fn pair(s: &str, before: &str, open: Is, end: Is) -> Result<Option<Found>> {
    let Some((a, n)) = group(s, before, open, end, false)? else { return Ok(None) };
    Ok(group(&s[n..], "{", Text(""), Text("}"), false)?.map(|(b, m)| Found { groups: vec![a, b], used: n + m }))
}
fn macro_pair(s: &str, before: &str) -> Result<Option<Found>> {
    let Some((a, n)) = group(s, before, By(opener), Text("}"), true)? else { return Ok(None) };
    Ok(group(&s[n..], "", Text("{"), Text("}"), true)?.map(|(b, m)| Found { groups: vec![a + &b], used: n + m }))
}
fn plus_minus(s: &str) -> Option<usize> {
    among(s, &["\\pm", "$\\pm$", "+-", "+/-"])
}
fn oxidation(s: &str, needs_sign: bool) -> bool {
    let k = sign(s);
    let t = &s[k..];
    let roman = !t.is_empty() && t.bytes().all(|b| matches!(b, b'I' | b'V' | b'X')) && (k > 0 || !needs_sign);
    roman || plus_minus(s).is_some_and(|n| s[n..].trim_start() == "0")
}
fn variable(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    match b {
        [b'$', b'a'..=b'z', b'$', ..] => Some(3),
        [b'a'..=b'z', ..] => Some(1),
        _ => None,
    }
}
/// A numerator and its denominator, such as 1/2 or n/2.
fn ratio(s: &str) -> Option<usize> {
    let k = sign(s);
    let t = &s[k..];
    let top = Some(digits(t)).filter(|n| *n > 0).or_else(|| variable(t))?;
    let low = t[top..].strip_prefix('/').map(digits).filter(|n| *n > 0)?;
    Some(k + top + 1 + low)
}
fn amount(s: &str) -> Result<Option<Found>> {
    let capital = |s: &str| s.trim_start().starts_with(|c: char| c.is_ascii_uppercase());
    let lower = |s: &str| at(s).is_ascii_lowercase() && capital(&s[1..]);
    let k = sign(s);
    let bracketed = s.strip_prefix('(').and_then(|t| {
        let n = ratio(t).filter(|n| t[..*n].bytes().all(|b| !b.is_ascii_alphabetic() && b != b'$'))?;
        t[n..].starts_with(')').then_some(n + 2)
    });
    let size = bracketed.or_else(|| ratio(s)).or_else(|| signed(s, true));
    let n = match size {
        Some(n) => Some(n + usize::from(lower(&s[n..]))),
        None if lower(&s[k..]) => Some(k + 1),
        None if s.starts_with('+') && !s[1..].starts_with(char::is_whitespace) => Some(1),
        None => None,
    };
    if let Some(n) = n {
        return Ok(cut(s, Some(n)));
    }
    let Some((text, used)) = group(s, "", Text("$"), Text("$"), true)? else { return Ok(None) };
    let inner = &text[1..text.len() - 1];
    // One letter with a factor and a sum before or after it.
    let body = inner.strip_prefix('(').unwrap_or(inner);
    let body = body.strip_suffix(')').unwrap_or(body);
    let mut parts = body[sign(body)..].split(['+', '-']);
    let term = |t: &str| {
        let t = &t[digits(t)..];
        t.is_empty() || t.len() == 1 && at(t).is_ascii_lowercase()
    };
    let all: Vec<_> = parts.by_ref().collect();
    let named = |t: &&str| t.ends_with(|c: char| c.is_ascii_lowercase());
    let simple = all.len() <= 3
        && all.iter().all(|t| term(t))
        && match all.len() {
            1 => named(&all[0]),
            2 => all.iter().any(named),
            3 => named(&all[1]),
            _ => false,
        };
    Ok((simple || matches!(inner, "+" | "-")).then(|| Found { groups: vec![text.clone()], used }))
}
/// A letter among digits and signs, as in 2n+1.
fn formula(s: &str) -> bool {
    if s.is_empty()
        || s.starts_with('(')
            && s.ends_with(')')
            && s.len() > 2
            && s[1..s.len() - 1].bytes().all(|b| b.is_ascii_lowercase())
    {
        return false;
    }
    let sign = |b: u8| b.is_ascii_digit() || b" +-,.()".contains(&b);
    let b = s.as_bytes();
    let spaced = b.windows(2).all(|w| !(w[0].is_ascii_lowercase() && w[1].is_ascii_lowercase()));
    spaced && b.iter().all(|b| b.is_ascii_lowercase() || sign(*b)) && b.iter().any(u8::is_ascii_lowercase)
}
fn cut(s: &str, n: Option<usize>) -> Option<Found> {
    n.map(|n| Found { groups: vec![s[..n].to_owned()], used: n })
}
/// The text of a match that leaves out what surrounds it.
fn inner(s: &str, from: usize, to: usize, used: usize) -> Option<Found> {
    Some(Found { groups: vec![s[from..to].to_owned()], used })
}
fn exponent(s: &str) -> Option<usize> {
    let braced = s.starts_with('{');
    let t = &s[usize::from(braced)..];
    let k = sign(t);
    let n = k + Some(digits(&t[k..])).filter(|n| *n > 0)?;
    if !braced { Some(n) } else { t[n..].starts_with('}').then_some(n + 2) }
}
fn spread(s: &str) -> usize {
    among(s, &["+-", "+/-", "+", "-"])
        .or_else(|| s.strip_prefix("\\pm").map(|t| 3 + usize::from(t.starts_with(char::is_whitespace))))
        .unwrap_or(0)
}
fn quantity(s: &str) -> Option<Found> {
    let a = spread(s);
    let b = a + number(&s[a..], true).unwrap_or(0);
    let paren = s[b..].strip_prefix('(').and_then(|t| {
        let n = number(t, true)?;
        t[n..].starts_with(')').then_some(n + 2)
    });
    let c = b + paren.unwrap_or(0);
    let mut groups =
        vec![s[..a].to_owned(), s[a..b].to_owned(), s[b..c].to_owned(), String::new(), String::new(), String::new()];
    let mut used = c;
    let t = &s[c..];
    if t.starts_with(['e', 'E']) {
        if let Some(n) = exponent(&t[1..]) {
            groups[3] = t[..1].into();
            groups[5] = t[1..=n].into();
            used = c + 1 + n;
        }
    } else {
        let t = t.trim_start();
        if let Some(n) = among(t, &["*", "x", "\\times", "×"])
            && let Some(p) = t[n..].trim_start().strip_prefix("10^")
            && let Some(m) = exponent(p)
        {
            groups[4] = t[..n].into();
            groups[5] = p[..m].into();
            used = s.len() - p.len() + m;
        }
    }
    (used > 0).then_some(Found { groups, used })
}
fn power(s: &str) -> Option<Found> {
    let a = spread(s);
    let b = a + number(&s[a..], true).unwrap_or(0);
    let t = s[b..].strip_prefix('^')?;
    let n = exponent(t)?;
    Some(Found { groups: vec![s[..a].into(), s[a..b].into(), t[..n].into()], used: b + 1 + n })
}

pub(super) fn find(pattern: &str, s: &str) -> Result<Option<Found>> {
    let c = at(s);
    let tail = s.get(c.len_utf8()..).unwrap_or("");
    let one = |on: bool| cut(s, (on && !s.is_empty()).then(|| c.len_utf8()));
    let ends = |t: &str, marks: &str| t.is_empty() || at(t).is_whitespace() || marks.contains(at(t));
    let braces = |before: &str| group(s, before, Text(""), Text("}"), false).map(single);
    let script = |mark: &str| group(s, mark, By(opener), Text("}"), true).map(single);
    let money = |before: &str| group(s, before, Text("$"), Text("$"), true).map(single);
    let two = |before: &str, end: &str| pair(s, before, Text(""), Text(end));
    Ok(match pattern {
        "empty" => s.is_empty().then(|| Found { groups: vec![String::new()], used: 0 }),
        "else" | "else2" => one(true),
        "space" => one(c.is_whitespace()),
        "space A" => one(c.is_whitespace() && (at(tail).is_ascii_uppercase() || tail.starts_with(['\\', '$']))),
        "space$" => one(c.is_whitespace() && tail.is_empty()),
        "a-z" => one(c.is_ascii_lowercase()),
        "x" => one(c == 'x'),
        "x$" => one(s == "x"),
        "i$" => one(s == "i"),
        "letters" => cut(s, Some(letters(s)).filter(|n| *n > 0)),
        "\\greek" => cut(s, greek(s)),
        "one lowercase latin letter $" => {
            one(c.is_ascii_lowercase() && (tail.is_empty() || !letter(tail) && tail.chars().count() == 1))
        }
        "$one lowercase latin letter$ $" => {
            let b: Vec<char> = s.chars().collect();
            let fits = matches!(b.as_slice(), ['$', 'a'..='z', x, '$'] if !x.is_ascii_alphabetic());
            cut(s, fits.then_some(s.len()))
        }
        "one lowercase greek letter $" => cut(s, lowercase_greek(s).then_some(s.len())),
        "digits" => cut(s, Some(digits(s)).filter(|n| *n > 0)),
        "-9.,9" => cut(s, signed(s, true)),
        "-9.,9 no missing 0" => cut(s, signed(s, false)),
        "(-)(9.,9)(e)(99)" => quantity(s),
        "(-)(9)^(-9)" => power(s),
        "state of aggregation $" => {
            let found = single(group(s, "", By(state), Text(")"), true)?);
            let closed = |f: &Found| ends(&s[f.used..], ",;)]}");
            match found.filter(closed) {
                Some(f) => Some(f),
                None => {
                    let t = s.strip_prefix('(').unwrap_or("");
                    let t = t.strip_prefix("\\ca").map_or(t, |t| t.strip_prefix(char::is_whitespace).unwrap_or(t));
                    let b = t.as_bytes();
                    let fits = matches!(b, [b'$', b'a' | b'm' | b'o' | b't' | b'h' | b'c', b'$', b')', ..]);
                    cut(s, fits.then(|| s.len() - t.len() + 4))
                }
            }
        }
        "_{(state of aggregation)}$" => {
            let n = s.strip_prefix("_{").and_then(state).filter(|n| s[2 + n..].starts_with(")}"));
            n.and_then(|n| inner(s, 2, 3 + n, 4 + n))
        }
        "{[(" => cut(s, among(s, &["\\{", "[", "("])),
        ")]}" => cut(s, among(s, &[")", "]", "\\}"])),
        ", " => cut(s, matches!(c, ',' | ';').then(|| 1 + spaces(tail))),
        "," => one(matches!(c, ',' | ';')),
        "." => one(c == '.'),
        ". __* " => {
            let n = c.len_utf8();
            if ".⋅·•*".contains(c) && !s.is_empty() { inner(s, 0, n, n + spaces(tail)) } else { None }
        }
        "..." => cut(s, (s.starts_with("...") && !s[3..].starts_with('.')).then_some(3)),
        "^{(...)}" => braces("^{")?,
        "^($...$)" => money("^")?,
        "^a" | "^(-1)" | "_9" => {
            let mark = if pattern == "_9" { '_' } else { '^' };
            let Some(t) = s.strip_prefix(mark) else { return Ok(None) };
            let k = match pattern {
                "^(-1)" => usize::from(t.starts_with('-')),
                "_9" => sign(t),
                _ => 0,
            };
            let n = digits(&t[k..]);
            let other = match pattern {
                "^a" => !matches!(at(t), '\\' | '_'),
                "_9" => at(t) != '\\',
                _ => false,
            };
            let n = if n > 0 {
                k + n
            } else if other && !t.is_empty() {
                at(t).len_utf8()
            } else {
                return Ok(None);
            };
            inner(s, 1, 1 + n, 1 + n)
        }
        "^\\x{}{}" => macro_pair(s, "^")?,
        "_\\x{}{}" => macro_pair(s, "_")?,
        "\\x{}{}" => macro_pair(s, "")?,
        "^\\x{}" => script("^")?,
        "_\\x{}" => script("_")?,
        "\\x{}" => script("")?,
        "^\\x" | "_\\x" => {
            let n = s.strip_prefix(at(pattern)).and_then(control);
            n.and_then(|n| inner(s, 1, 1 + n, 1 + n + spaces(&s[1 + n..])))
        }
        "'" => one(c == '\''),
        "_{(...)}" => braces("_{")?,
        "_($...$)" => money("_")?,
        "^_" => one(c == '^' && (tail.is_empty() || tail.starts_with('_'))
            || c == '_' && (tail.is_empty() || tail.starts_with('^'))),
        "{}^" => cut(s, s.starts_with("{}^").then_some(2)),
        "{}" => cut(s, s.starts_with("{}").then_some(2)),
        "{...}" => single(group(s, "", Text("{"), Text("}"), true)?),
        "{(...)}" => braces("{")?,
        "$...$" => money("")?,
        "${(...)}$__$(...)$" => match group(s, "${", Text(""), Text("}$"), false)? {
            Some(g) => single(Some(g)),
            None => single(group(s, "$", Text(""), Text("$"), false)?),
        },
        "=<>" => one("=<>".contains(c)),
        "#" => one("#≡".contains(c)),
        "+" => one(c == '+'),
        "-$" => one(c == '-'
            && (ends(tail, "_},;]/") || state(tail).is_some_and(|n| tail[n..].starts_with(')')) || lower_box(tail))),
        "-9" => one(c == '-' && digits(tail) > 0),
        "- orbital overlap" => {
            let near = |n: usize| ends(&tail[n..], ",;)]}");
            one(c == '-' && (tail.starts_with("sp") && near(2) || tail.starts_with(['s', 'p', 'd']) && near(1)))
        }
        "-" => one(c == '-'),
        "pm-operator" => cut(s, plus_minus(s)),
        "operator" => {
            let after = |n: &usize| {
                let t = &s[*n..];
                ends(t, "") || digits(t.strip_prefix('-').unwrap_or(t)) > 0
            };
            let all = ["-", "=", "<", ">", "<<", ">>", "\\approx", "$\\approx$"];
            let n = all.iter().filter(|a| s.starts_with(**a)).map(|a| a.len()).find(after);
            cut(s, if c == '+' { Some(1) } else { n })
        }
        "arrowUpDown" => cut(s, among(s, &["v", "(v)", "^", "(^)"]).filter(|n| ends(&s[*n..], ",;)]}"))),
        "\\bond{(...)}" => braces("\\bond{")?,
        "->" => cut(s, among(s, &["<->", "<-->", "->", "<-", "<=>>", "<<=>", "<=>", "→", "⟶", "⇌"])),
        "CMT" => one("CMT".contains(c) && tail.starts_with('[')),
        "[(...)]" => single(group(s, "[", Text(""), Text("]"), false)?),
        "1st-level escape" => {
            let n = among(s, &["&", "\\\\", "\\hline"]);
            n.and_then(|n| inner(s, 0, n, n + spaces(&s[n..])))
        }
        "\\," => cut(s, (c == '\\' && tail.starts_with([',', ' ', ';', ':'])).then_some(2)),
        "\\ca" => {
            let n = s.strip_prefix("\\ca").filter(|t| !letter(t)).map(|t| 3 + spaces(t));
            cut(s, n)
        }
        "\\x" => {
            let named = control(s).map(|n| n + spaces(&s[n..]));
            cut(s, named.or_else(|| (c == '\\' && tail.starts_with(['_', '&', '{', '}', '%'])).then_some(2)))
        }
        "orbital" => {
            let n = digits(s);
            let t = &s[n..];
            let plain = (1..=2).contains(&n) && t.starts_with(['s', 'p', 'd', 'f', 'g', 'h']) && !letter(&t[1..]);
            let mixed = n <= 2 && t.starts_with("sp") && !letter(&t[2..]);
            cut(s, if plain { Some(n + 1) } else { mixed.then_some(n + 2) })
        }
        "others" => one("/~|".contains(c)),
        "\\frac{(...)}" => two("\\frac{", "}")?,
        "\\overset{(...)}" => two("\\overset{", "}")?,
        "\\underset{(...)}" => two("\\underset{", "}")?,
        "\\underbrace{(...)}" => two("\\underbrace{", "}_")?,
        "\\color{(...)}" => braces("\\color{")?,
        "\\color{(...)}{(...)}" => match two("\\color{", "}")? {
            Some(f) => Some(f),
            None => pair(s, "\\color", Text("\\"), By(|s| s.starts_with('{').then_some(0)))?,
        },
        "\\ce{(...)}" => braces("\\ce{")?,
        "\\pu{(...)}" => braces("\\pu{")?,
        "oxidation$" => cut(s, oxidation(s, true).then_some(s.len())),
        "d-oxidation$" => cut(s, oxidation(s, false).then_some(s.len())),
        "1/2$" => {
            let n = ratio(s).filter(|n| s[*n..].is_empty() || variable(&s[*n..]) == Some(s.len() - n));
            cut(s, n.map(|_| s.len()))
        }
        "amount" | "amount2" => amount(s)?,
        "(KV letters)," => {
            let n = usize::from(c.is_ascii_uppercase());
            let more = if n > 0 { tail.bytes().take(2).take_while(u8::is_ascii_lowercase).count() } else { 0 };
            let n = if s.starts_with("i,") { 1 } else { n + more };
            cut(s, (n > 0 && s[n..].starts_with(',')).then_some(n))
        }
        "formula$" => cut(s, formula(s).then_some(s.len())),
        "uprightEntities" => cut(s, among(s, &["pH", "pOH", "pC", "pK", "iPr", "iBu"]).filter(|n| !letter(&s[*n..]))),
        "/" | "//" | "*" => {
            let from = spaces(s);
            let t = &s[from..];
            let fits = if pattern == "*" { t.starts_with(['*', '.']) } else { t.starts_with(pattern) };
            let n = from + pattern.len();
            if !fits {
                None
            } else if pattern == "*" {
                cut(s, Some(n + spaces(&s[n..])))
            } else {
                inner(s, from, n, n + spaces(&s[n..]))
            }
        }
        _ => return Err(bad("chemistry")),
    })
}
/// Lowercase letters between brackets, as in (aq).
fn lower_box(s: &str) -> bool {
    let Some(t) = s.strip_prefix('(') else { return false };
    let n = t.bytes().take_while(u8::is_ascii_lowercase).count();
    n > 0 && t[n..].starts_with(')')
}
