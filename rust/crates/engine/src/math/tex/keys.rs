//! Names of attributes a formula can give by hand.
const TOKEN: [&str; 32] = [
    "mathvariant",
    "mathsize",
    "mathcolor",
    "mathbackground",
    "dir",
    "form",
    "fence",
    "separator",
    "lspace",
    "rspace",
    "stretchy",
    "symmetric",
    "maxsize",
    "minsize",
    "largeop",
    "movablelimits",
    "accent",
    "linebreak",
    "lineleading",
    "linebreakstyle",
    "indentalign",
    "fontfamily",
    "fontsize",
    "fontweight",
    "fontstyle",
    "color",
    "background",
    "id",
    "class",
    "href",
    "style",
    "width",
];
const ENCLOSE: [&str; 7] =
    ["data-arrowhead", "color", "mathcolor", "background", "mathbackground", "data-padding", "data-thickness"];

pub(super) fn token(name: &str) -> Option<&'static str> {
    TOKEN.into_iter().find(|k| *k == name)
}
pub(super) fn enclose(name: &str) -> Option<&'static str> {
    ENCLOSE.into_iter().find(|k| *k == name)
}

/// One name or value of a list, without its braces, and the character that
/// ends it.
fn piece<'a>(s: &'a str, ends: &[char]) -> Option<(&'a str, Option<char>, &'a str)> {
    let mut depth = 0usize;
    let mut found = None;
    for (i, c) in s.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            c if depth == 0 && ends.contains(&c) => {
                found = Some((i, c));
                break;
            }
            _ => {}
        }
    }
    if depth > 0 {
        return None;
    }
    let (head, end, tail) = found.map_or((s, None, ""), |(i, c)| (&s[..i], Some(c), &s[i + 1..]));
    let mut head = head.trim();
    while head.starts_with('{') && super::source::closing(&head[1..], '}').is_some_and(|i| i + 2 == head.len()) {
        head = head[1..head.len() - 1].trim()
    }
    Some((head, end, tail))
}
/// A list of names with values. A name alone stands for true.
pub(super) fn list(s: &str) -> Option<Vec<(String, String)>> {
    let mut out: Vec<(String, String)> = vec![];
    let mut rest = s;
    while !rest.is_empty() {
        let (key, end, tail) = piece(rest, &['=', ','])?;
        rest = tail;
        let mut value = "true".to_owned();
        if end == Some('=') {
            let (v, _, tail) = piece(rest, &[','])?;
            value = v.to_owned();
            rest = tail;
        } else if key.is_empty() {
            continue;
        }
        match out.iter_mut().find(|o| o.0 == key) {
            Some(o) => o.1 = value,
            None => out.push((key.to_owned(), value)),
        }
    }
    Some(out)
}
