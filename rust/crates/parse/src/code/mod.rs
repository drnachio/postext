//! Built-in, lossless token classification for code listings.
//!
//! The output partitions the original UTF-8 string into contiguous runs.
//! The caller owns the source, font selection, token colors and wrapping.
//! All scanners advance even on incomplete language constructs.
mod markup;
mod stage;
#[cfg(test)]
mod tests;
pub use stage::TokenBuffer;
mod words;
use Kind::*;

/// The stable numeric representation is shared with the staging ABI.
/// A plain token carries the surrounding listing's face and color.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Kind {
    /// Plain code or whitespace.
    Plain = 0,
    /// Language keyword.
    Keyword,
    /// Quoted text, including multiline literals.
    String,
    /// Numeric literal or language constant.
    Number,
    /// Comment or quotation mark.
    Comment,
    /// Function or command name.
    Function,
    /// Type or selector.
    Type,
    /// Operator.
    Operator,
    /// Delimiter.
    Punctuation,
    /// Variable, property or attribute name.
    Variable,
    /// Directive or annotation.
    Meta,
    /// Shell input with its prompt.
    Prompt,
    /// Terminal output.
    Output,
}
impl Kind {
    /// The corresponding key in the listing style's token dictionary.
    pub fn name(self) -> Option<&'static str> {
        Some(match self {
            Plain => return None,
            Keyword => "keyword",
            String => "string",
            Number => "number",
            Comment => "comment",
            Function => "function",
            Type => "type",
            Operator => "operator",
            Punctuation => "punctuation",
            Variable => "variable",
            Meta => "meta",
            Prompt => "prompt",
            Output => "output",
        })
    }
}

/// A nonempty span from the preceding end (initially zero) to this end.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Token {
    /// Exclusive UTF-8 byte boundary in the original listing.
    pub end: usize,
    /// Classification independent of the chosen theme.
    pub kind: Kind,
}

/// The built-in scanners. Unknown languages remain plain.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Language {
    /// JavaScript and TypeScript.
    JavaScript,
    /// JSON with optional comments.
    Json,
    /// Python.
    Python,
    /// POSIX and Bash-like shell commands.
    Shell,
    /// Shell sessions.
    Console,
    /// Cascading style sheets.
    Css,
    /// HTML and XML.
    Html,
    /// Markdown.
    Markdown,
    /// Structured query language.
    Sql,
}
impl Language {
    /// Resolve a fence's case-insensitive language identifier.
    pub fn from_name(name: &str) -> Option<Self> {
        if name.len() > 16 {
            return None;
        }
        let mut lower = [0u8; 16];
        let key = &mut lower[..name.len()];
        key.copy_from_slice(name.as_bytes());
        key.make_ascii_lowercase();
        Some(match std::str::from_utf8(key).ok()? {
            "js" | "javascript" | "jsx" | "mjs" | "cjs" | "node" | "ts" | "typescript" | "tsx" | "mts" | "cts" => {
                Self::JavaScript
            }
            "json" | "jsonc" | "json5" => Self::Json,
            "py" | "python" | "python3" | "py3" => Self::Python,
            "sh" | "bash" | "zsh" | "shell" | "ksh" => Self::Shell,
            "console" | "shell-session" | "shellsession" | "terminal" => Self::Console,
            "css" | "scss" | "less" => Self::Css,
            "html" | "xml" | "svg" | "xhtml" | "vue" => Self::Html,
            "md" | "markdown" => Self::Markdown,
            "sql" | "psql" | "mysql" | "sqlite" | "postgresql" => Self::Sql,
            _ => return None,
        })
    }

    /// Replace the output with a complete partition of this listing.
    /// Keep a vector between calls to reuse its allocation.
    pub fn scan(self, code: &str, out: &mut Vec<Token>) {
        out.clear();
        let mut runs = Runs { at: 0, out };
        match self {
            Self::Console | Self::Markdown => markup::lines(code, self, &mut runs),
            Self::Html => markup::html(code, &mut runs),
            _ => words::scan(code, self, &mut runs),
        }
        debug_assert_eq!(runs.at, code.len());
    }
}

struct Runs<'a> {
    at: usize,
    out: &'a mut Vec<Token>,
}
impl Runs<'_> {
    fn push(&mut self, n: usize, kind: Kind) {
        if n != 0 {
            self.at += n;
            self.out.push(Token { end: self.at, kind });
        }
    }
    fn merge(&mut self, n: usize, kind: Kind) {
        if let Some(last) = self.out.last_mut()
            && last.kind == kind
        {
            self.at += n;
            last.end = self.at;
        } else {
            self.push(n, kind);
        }
    }
}

fn first(s: &str) -> usize {
    s.chars().next().map_or(0, char::len_utf8)
}
fn take(s: &str, p: impl Fn(u8) -> bool) -> usize {
    s.bytes().take_while(|&b| p(b)).count()
}
fn word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}
fn starts(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_'
}
fn space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}
fn spaces(s: &str) -> usize {
    s.len() - s.trim_start_matches(space).len()
}
fn through(s: &str, delim: &str) -> usize {
    s.find(delim).map_or(s.len(), |i| i + delim.len())
}
