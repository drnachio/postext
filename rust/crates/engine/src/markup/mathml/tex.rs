//! Pieces of TeX: what stands alone, what needs braces, and how two of them
//! follow each other.
use super::symbols::sign;
use crate::markup::edges::{space, trim};

/// Where the group that opens `s` ends, after its brace.
fn group_end(s: &str) -> Option<usize> {
    if !s.starts_with('{') {
        return None;
    }
    let (mut depth, mut escaped) = (0, false);
    for (i, c) in s.bytes().enumerate() {
        match c {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => (),
        }
    }
    None
}

/// Whether `s` is one group in braces.
pub(super) fn is_group(s: &str) -> bool {
    group_end(s) == Some(s.len())
}

/// Whether `s` is a command with a name of letters, and nothing else.
pub(super) fn is_command(s: &str) -> bool {
    s.strip_prefix('\\').is_some_and(|name| !name.is_empty() && name.bytes().all(|c| c.is_ascii_alphabetic()))
}

pub(super) fn single(s: &str) -> Option<char> {
    let mut chars = s.chars();
    chars.next().filter(|_| chars.next().is_none())
}

/// Whether TeX takes `s` for one argument: a character, a command with its
/// arguments, or a group.
pub(super) fn is_atom(s: &str) -> bool {
    if let Some(c) = single(s) {
        return !space(c) && !matches!(c, '{' | '}' | '^' | '_' | '&');
    }
    if is_group(s) {
        return true;
    }
    let Some(name) = s.strip_prefix('\\') else { return false };
    if single(name).is_some_and(|c| c.len_utf16() == 1) {
        return true;
    }
    let mut rest = name.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    if rest.len() == name.len() {
        return false;
    }
    while !rest.is_empty() {
        let Some(end) = group_end(rest) else { return false };
        rest = &rest[end..];
    }
    true
}

/// `s` as an argument, in braces unless it stands alone.
pub(super) fn argument(s: &str) -> String {
    if is_atom(s) { s.into() } else { format!("{{{s}}}") }
}

/// Pieces one after another. A space parts a command, or a script of one
/// character, from the letter that would join it.
#[derive(Default)]
pub(super) struct Row {
    text: String,
    /// The text ends in the letters of a command.
    command: bool,
}

impl Row {
    pub fn push(&mut self, piece: &str) {
        if piece.starts_with(|c: char| c.is_ascii_alphanumeric()) && (self.command || self.scripted()) {
            self.text.push(' ');
            self.command = false;
        }
        let head = piece.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        self.command = if head.is_empty() {
            self.command || !piece.is_empty() && self.text.ends_with('\\')
        } else {
            head.len() < piece.len() && head.ends_with('\\')
        };
        self.text += piece;
    }
    fn scripted(&self) -> bool {
        let base = self.text.strip_suffix(|c: char| c.is_ascii_alphanumeric());
        base.is_some_and(|s| s.ends_with(['^', '_']))
    }
    pub fn finish(self) -> String {
        self.text
    }
}

pub(super) fn join<T: AsRef<str>>(pieces: impl IntoIterator<Item = T>) -> String {
    let mut row = Row::default();
    pieces.into_iter().for_each(|p| row.push(p.as_ref()));
    row.finish()
}

/// Words of `\text`. A backslash is the sign it looks like.
pub(super) fn words(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push('∖'),
            '{' | '}' | '$' | '%' | '#' | '&' | '_' => out.extend(['\\', c]),
            _ => out.push(c),
        }
    }
    out
}

/// What `\left` and `\right` take for a fence.
pub(super) fn delimiter(fence: &str) -> &str {
    match fence {
        "" => ".",
        "{" | "}" | "⟨" | "⟩" | "〈" | "〉" | "‖" | "⌊" | "⌋" | "⌈" | "⌉" => sign(fence),
        _ => fence,
    }
}

/// A colour of MathML as the arguments of `\textcolor` before its text. A
/// hexadecimal one is written in RGB: 1.x names a model `HTML` that its own
/// reader of TeX refuses, so that the whole formula is lost.
pub(super) fn color(value: &str) -> Option<String> {
    let value = trim(value);
    if let Some(hex) = value.strip_prefix('#') {
        let digits: Option<Vec<u32>> = hex.chars().map(|c| c.to_digit(16)).collect();
        let [r, g, b] = match digits?[..] {
            [r, g, b] => [r, g, b].map(|n| n * 17),
            [a, b, c, d, e, f] => [a * 16 + b, c * 16 + d, e * 16 + f],
            _ => return None,
        };
        return Some(format!("[RGB]{{{r},{g},{b}}}"));
    }
    (!value.is_empty() && value.bytes().all(|c| c.is_ascii_alphabetic())).then(|| format!("{{{value}}}"))
}

/// A width of MathML in em. `None` for a unit that is not read.
pub(super) fn em(width: &str) -> Option<f64> {
    let width = trim(width);
    let named = |n: f64| Some(n / 18.);
    match width {
        "veryverythinmathspace" => return named(1.),
        "verythinmathspace" => return named(2.),
        "thinmathspace" => return named(3.),
        "mediummathspace" => return named(4.),
        "thickmathspace" => return named(5.),
        "verythickmathspace" => return named(6.),
        "veryverythickmathspace" => return named(7.),
        _ => (),
    }
    let end = width.trim_end_matches(|c: char| c.is_ascii_alphabetic()).len();
    let (number, unit) = (trim(&width[..end]), &width[end..]);
    let digits = number.strip_prefix('-').unwrap_or(number);
    if !digits.ends_with(|c: char| c.is_ascii_digit()) || !digits.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return None;
    }
    let n: f64 = number.parse().ok()?;
    Some(match unit {
        "" | "em" => n,
        "ex" => n / 2.,
        "pt" => n / 10.,
        "px" => n / 16.,
        "mu" => n / 18.,
        _ => return None,
    })
}

/// The space of TeX nearest to a width in em.
pub(super) fn gap(em: f64) -> &'static str {
    match em {
        n if n <= -0.1 => "\\!",
        n if n < 0.1 => "",
        n if n >= 1.9 => "\\qquad",
        n if n >= 0.9 => "\\quad",
        n if n >= 0.5 => "\\ ",
        n if n >= 0.26 => "\\;",
        n if n >= 0.2 => "\\:",
        _ => "\\,",
    }
}

/// TeX on one line, without its comments.
pub(super) fn one_line(tex: &str) -> String {
    if !tex.contains(['\n', '%']) {
        return trim(tex).into();
    }
    let code = |line: &str| {
        let mut escaped = false;
        let end = line.bytes().position(|c| {
            let comment = c == b'%' && !escaped;
            escaped = c == b'\\' && !escaped;
            comment
        });
        end.unwrap_or(line.len())
    };
    let lines = tex.split('\n').map(|line| trim(&line[..code(line)])).filter(|line| !line.is_empty());
    lines.collect::<Vec<_>>().join(" ")
}
