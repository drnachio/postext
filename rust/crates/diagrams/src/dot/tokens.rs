//! The words of a DOT source: names, numbers, strings, edge operators and
//! punctuation, each with its line. Comments are left out.
use crate::{
    pattern::re,
    text::{first_units, trim},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sign {
    /// A name, a number or a string.
    Id,
    /// `->` or `--`.
    Op,
    /// One of `{}[];,=:`.
    Mark(char),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Token {
    pub sign: Sign,
    pub value: String,
    /// A string is never a keyword.
    pub quoted: bool,
    /// A label between angle brackets.
    pub html: bool,
    pub line: usize,
}

impl Token {
    fn new(sign: Sign, value: impl Into<String>, line: usize) -> Self {
        Self { sign, value: value.into(), quoted: false, html: false, line }
    }
    pub fn is_id(&self) -> bool {
        self.sign == Sign::Id
    }
    pub fn is_word(&self, word: &str) -> bool {
        self.is_id() && !self.quoted && self.value.eq_ignore_ascii_case(word)
    }
}

/// The longest name read as one word, in UTF-16 units.
const LONGEST: usize = 256;

fn breaks(s: &str) -> usize {
    s.bytes().filter(|b| *b == b'\n').count()
}

/// The words of a string that opens before `s`, and how much of `s` it takes.
fn string(s: &str) -> (String, usize) {
    let mut out = String::new();
    let mut signs = s.char_indices();
    while let Some((i, c)) = signs.next() {
        match c {
            '"' => return (out, i + 1),
            '\\' => match signs.next() {
                Some((_, 'n' | 'l' | 'r')) => out.push('\n'),
                // The string goes on in the next line.
                Some((_, '\n')) => {}
                Some((_, '"')) => out.push('"'),
                Some((_, c)) => out.extend(['\\', c]),
                None => out.push('\\'),
            },
            c => out.push(c),
        }
    }
    (out, s.len())
}

/// Where the bracket that opens `s` closes.
fn closing(s: &str) -> usize {
    let mut depth = 0usize;
    for (i, c) in s.char_indices() {
        match c {
            '<' => depth += 1,
            '>' if depth == 1 => return i,
            '>' => depth -= 1,
            _ => {}
        }
    }
    s.len()
}

fn name(s: &str) -> Option<&str> {
    let near = first_units(s, LONGEST);
    if let Some(m) = re!(r"^-?(?:\.\d+|\d+(?:\.\d*)?)").find(near) {
        return Some(m.at(0));
    }
    let starts = |c: char| c.is_ascii_alphabetic() || c == '_' || c >= '\u{80}';
    match near.chars().next()? {
        '+' => Some("+"),
        c if starts(c) => Some(&near[..near.find(|c: char| !starts(c) && !c.is_ascii_digit()).unwrap_or(near.len())]),
        _ => None,
    }
}

pub(super) fn tokens(source: &str) -> Vec<Token> {
    let source = source.replace("\r\n", "\n").replace('\r', "\n");
    let mut out: Vec<Token> = Vec::new();
    let mut line = 1;
    let mut at = 0;
    while let Some(c) = source[at..].chars().next() {
        let rest = &source[at..];
        let end_of_line = rest.find('\n').unwrap_or(rest.len());
        let mut taken = c.len_utf8();
        let mut lines = 0;
        match c {
            '\n' => lines = 1,
            ' ' | '\t' => {}
            '/' if rest.starts_with("//") => taken = end_of_line,
            '#' if matches!(source[..at].trim_end_matches([' ', '\t']).chars().last(), None | Some('\n')) => {
                taken = end_of_line;
            }
            '/' if rest.starts_with("/*") => {
                taken = rest[2..].find("*/").map_or(rest.len(), |i| i + 4);
                lines = breaks(&rest[..taken]);
            }
            '-' if rest.starts_with("->") || rest.starts_with("--") => {
                taken = 2;
                out.push(Token::new(Sign::Op, &rest[..2], line));
            }
            '{' | '}' | '[' | ']' | ';' | ',' | '=' | ':' => out.push(Token::new(Sign::Mark(c), c, line)),
            '"' => {
                let (value, length) = string(&rest[1..]);
                taken = 1 + length;
                lines = breaks(&rest[..taken]);
                // `"a" + "b"` is one string.
                if let [.., before, last] = &mut out[..]
                    && last.is_id()
                    && last.value == "+"
                    && before.quoted
                {
                    before.value.push_str(&value);
                    out.pop();
                } else {
                    out.push(Token { quoted: true, ..Token::new(Sign::Id, value, line) });
                }
            }
            '<' => {
                let end = closing(rest);
                taken = (end + 1).min(rest.len());
                lines = breaks(&rest[..end]);
                out.push(Token { quoted: true, html: true, ..Token::new(Sign::Id, &rest[1..end], line) });
            }
            // A stray sign stands as a name, so that its line is reported.
            _ => {
                let word = name(rest).unwrap_or(&rest[..taken]);
                taken = word.len();
                out.push(Token::new(Sign::Id, word, line));
            }
        }
        line += lines;
        at += taken;
    }
    out
}

/// An HTML label as plain words: rows and breaks as lines, tags dropped and
/// entities read.
pub(super) fn html_text(html: &str) -> String {
    let s = re!(r"<br\s*\/?>", "i").replace(html, |_| "\n".into());
    let s = re!(r"<\/(?:tr|p|div)>", "i").replace(&s, |_| "\n".into());
    let s = re!(r"<[^>]*>").replace(&s, |_| " ".into());
    let s = re!(r"&(amp|lt|gt|quot|nbsp|#\d+);").replace(&s, |m| match m.at(1) {
        "amp" => "&".into(),
        "lt" => "<".into(),
        "gt" => ">".into(),
        "quot" => "\"".into(),
        "nbsp" => " ".into(),
        code => code[1..].parse().ok().and_then(char::from_u32).map_or_else(|| m.at(0).into(), String::from),
    });
    let lines = s.split('\n').map(|l| re!(r"\s+").replace(trim(l), |_| " ".into()));
    lines.filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}
