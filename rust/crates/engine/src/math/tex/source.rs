//! Arguments, lengths and delimiters read from the text that is left.
use super::{
    data,
    parser::{P, bad, trim, word},
};
use crate::Result;

impl P<'_> {
    pub fn rest(&self) -> &str {
        self.s.get(self.i..).unwrap_or("")
    }
    pub fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }
    /// The next character that is not a space, without reading it.
    pub fn next(&mut self) -> Option<char> {
        let rest = self.rest();
        self.i += rest.len() - rest.trim_start().len();
        self.peek()
    }
    pub fn eat(&mut self, c: char) -> bool {
        let found = self.next() == Some(c);
        if found {
            self.i += c.len_utf8()
        }
        found
    }
    pub fn cs(&mut self) -> String {
        let rest = self.rest();
        let n = word(rest);
        let name = if n > 0 { rest[..n].to_owned() } else { rest.chars().next().unwrap_or(' ').to_string() };
        self.i += name.len();
        if n > 0 && self.rest().starts_with(' ') {
            self.i += 1
        }
        if name == "\n" { " ".into() } else { name }
    }
    pub fn argument(&mut self) -> Result<String> {
        match self.next() {
            None => Err(bad("missing argument")),
            Some('}') => Err(bad("extra closing brace")),
            Some('\\') => {
                self.i += 1;
                Ok(format!("\\{}", self.cs()))
            }
            Some('{') => {
                self.i += 1;
                let end = closing(self.rest(), '}').ok_or_else(|| bad("missing closing brace"))?;
                let arg = self.rest()[..end].to_owned();
                self.i += end + 1;
                Ok(arg)
            }
            Some(c) => {
                self.i += c.len_utf8();
                Ok(c.into())
            }
        }
    }
    pub fn brackets(&mut self) -> Result<Option<String>> {
        if self.next() != Some('[') {
            return Ok(None);
        }
        self.i += 1;
        let end = closing(self.rest(), ']').ok_or_else(|| bad("missing closing bracket"))?;
        let arg = self.rest()[..end].to_owned();
        self.i += end + 1;
        Ok(Some(arg))
    }
    pub fn delimiter_char(&self, name: &str) -> Option<String> {
        self.st.delimiters.get(name).cloned().or_else(|| data::delimiter(name).map(str::to_owned))
    }
    pub fn delimiter(&mut self, braces: bool) -> Result<String> {
        let none = || bad("missing or unknown delimiter");
        let c = self.next().ok_or_else(none)?;
        let name = if c == '{' && braces {
            self.argument()?.trim().to_owned()
        } else {
            self.i += c.len_utf8();
            if c == '\\' { format!("\\{}", self.cs()) } else { c.into() }
        };
        self.delimiter_char(&name).ok_or_else(none)
    }
    pub fn delimiter_argument(&mut self) -> Result<Option<String>> {
        let name = trim(&self.argument()?).to_owned();
        if name.is_empty() {
            return Ok(None);
        }
        self.delimiter_char(&name).ok_or_else(|| bad("missing or unknown delimiter"))?;
        Ok(Some(name))
    }
    pub fn dimension(&mut self) -> Result<String> {
        let none = || bad("missing dimension or unit");
        if self.next() == Some('{') {
            let arg = self.argument()?;
            let (v, n) = super::units::dimension(&arg).ok_or_else(none)?;
            return if arg[n..].trim().is_empty() { Ok(v) } else { Err(none()) };
        }
        let (v, n) = super::units::dimension(self.rest()).ok_or_else(none)?;
        self.i += n;
        if self.rest().starts_with(' ') {
            self.i += 1
        }
        Ok(v)
    }
    pub fn up_to(&mut self, end: &str) -> Result<String> {
        self.next();
        let start = self.i;
        let mut depth = 0;
        loop {
            let at = self.i;
            let Some(c) = self.next() else { return Err(bad("missing end of an argument")) };
            self.i += c.len_utf8();
            let mut token = String::from(c);
            match c {
                '\\' => token.push_str(&self.cs()),
                '{' => depth += 1,
                '}' if depth == 0 => return Err(bad("extra closing brace")),
                '}' => depth -= 1,
                _ => {}
            }
            if depth == 0 && token == end {
                return Ok(self.s[start..at].to_owned());
            }
        }
    }
}
/// Where the group ends. Braces inside stay balanced.
pub(super) fn closing(s: &str, end: char) -> Option<usize> {
    let mut depth = 0;
    let mut chars = s.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            c if c == end && depth == 0 => return Some(i),
            '{' => depth += 1,
            '}' if depth == 0 => return None,
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}
