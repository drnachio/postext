//! Single-pass, iterative BibTeX reader. Even malformed entries are
//! recoverable. Meter expansion across fields to bound repeated strings.
use crate::utf16::Utf16 as _;
use crate::{Error, Result};
use serde_json::Value;
use std::collections::BTreeMap;

/// Location of a recovered input error.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BibtexIssue {
    /// UTF-16 position in the original BibTeX text.
    pub at: usize,
    /// Description of the discarded or incomplete input.
    pub message: String,
}
/// Normalised items and diagnostics in input order.
#[derive(Debug, Default)]
pub struct Bibliography {
    /// CSL-JSON records. Duplicate keys are preserved at this level.
    pub items: Vec<Value>,
    /// Diagnostics on readable but incomplete items.
    pub issues: Vec<BibtexIssue>,
}

/// Parse a BibTeX or BibLaTeX source into CSL-JSON records. The reader
/// accepts nested values, quoted strings, percent comments, macros and
/// concatenation. Expansion and diagnostic budgets fail with a limit error.
pub fn parse_bibtex(source: &str) -> Result<Bibliography> {
    let mut r = Reader {
        s: source,
        pos: 0,
        remaining: 16 * 1024 * 1024,
        macros: BTreeMap::new(),
        records: Bibliography::default(),
    };
    while let Some(at) = r.s.find('@') {
        r.read(at)?;
    }
    Ok(r.records)
}
struct Reader<'a> {
    s: &'a str,
    pos: usize,
    remaining: usize,
    macros: BTreeMap<String, String>,
    records: Bibliography,
}
impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> &'a str {
        let (token, tail) = self.s.split_at(len);
        self.s = tail;
        self.pos += token.utf16_len();
        token
    }
    fn word(&mut self, accept: impl Fn(char) -> bool) -> &'a str {
        let len = self.s.find(|c| !accept(c)).unwrap_or(self.s.len());
        self.take(len)
    }
    fn bump(&mut self) -> Option<char> {
        let c = self.s.chars().next()?;
        self.take(c.len_utf8());
        Some(c)
    }
    fn eat(&mut self, c: char) -> bool {
        if self.s.starts_with(c) {
            self.bump();
            true
        } else {
            false
        }
    }
    fn space(&mut self) {
        loop {
            self.word(char::is_whitespace);
            if !self.eat('%') {
                break;
            }
            self.word(|c| c != '\n');
        }
    }
    fn delim(&mut self, end: char) -> &'a str {
        let start = self.s;
        let mut depth = 0i32;
        while let Some(c) = self.bump() {
            if c == '\\' {
                self.bump();
            } else if c == end && depth == 0 {
                return &start[..start.len() - self.s.len() - 1];
            } else if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
            }
        }
        start
    }
    fn value(&mut self) -> Result<String> {
        let mut v = String::new();
        loop {
            self.space();
            let part = if self.eat('{') {
                self.delim('}')
            } else if self.eat('"') {
                self.delim('"')
            } else {
                let raw = self.word(|c| !c.is_whitespace() && !",#}=)".contains(c));
                if raw.bytes().all(|c| c.is_ascii_digit()) {
                    raw
                } else {
                    self.macros.get(&raw.to_lowercase()).map_or(raw, String::as_str)
                }
            };
            self.remaining = self.remaining.checked_sub(part.len()).ok_or(Error::Limit("BibTeX field expansion"))?;
            v.push_str(part);
            self.space();
            if !self.eat('#') {
                break;
            }
        }
        Ok(v)
    }
    fn issue(&mut self, message: String, at: usize) -> Result<()> {
        if self.records.issues.len() >= 4096 {
            return Err(Error::Limit("BibTeX diagnostics"));
        }
        self.remaining = self.remaining.checked_sub(message.len()).ok_or(Error::Limit("BibTeX diagnostic bytes"))?;
        self.records.issues.push(BibtexIssue { message, at });
        Ok(())
    }
    fn read(&mut self, offset: usize) -> Result<()> {
        self.take(offset);
        let at = self.pos;
        self.bump();
        let kind = self.word(|c| c.is_ascii_alphabetic()).to_ascii_lowercase();
        if kind.is_empty() {
            return Ok(());
        }
        self.space();
        let (open, close) = if self.eat('{') {
            ('{', '}')
        } else if self.eat('(') {
            ('(', ')')
        } else {
            return Ok(());
        };
        if matches!(kind.as_str(), "comment" | "preamble") {
            let mut depth = 1usize;
            while let Some(c) = self.bump() {
                if c == open {
                    depth += 1;
                }
                if c == close {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
            return Ok(());
        }
        self.space();
        if kind == "string" {
            let name = self.word(|c| !c.is_whitespace() && c != '=').to_lowercase();
            if name.is_empty() {
                return Ok(());
            }
            self.space();
            self.eat('=');
            let value = self.value()?;
            self.macros.insert(name, value);
            self.eat(close);
            return Ok(());
        }
        let key = self.word(|c| !c.is_whitespace() && c != ',');
        if key.is_empty() {
            return self.issue(format!("@{kind} without a key"), at);
        }
        let mut fields = BTreeMap::new();
        loop {
            self.space();
            if self.eat(',') {
                self.space();
            }
            if self.s.is_empty() {
                self.issue(format!("@{kind}{{{key}: unclosed entry"), at)?;
                break;
            }
            if self.eat(close) {
                break;
            }
            if !self.s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
                self.issue(format!("@{kind}{{{key}: unreadable field"), self.pos)?;
                self.bump();
                continue;
            }
            let name = self.word(|c| c.is_ascii_alphanumeric() || "_:.-".contains(c));
            self.space();
            if !self.eat('=') {
                self.issue(format!("@{kind}{{{key}: field {name} without ="), self.pos)?;
                continue;
            }
            fields.insert(name.to_ascii_lowercase(), self.value()?);
        }
        if self.records.items.len() >= 100_000 {
            return Err(Error::Limit("BibTeX entries"));
        }
        self.records.items.push(super::item::make(&kind, key, fields));
        Ok(())
    }
}
