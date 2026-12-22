//! Single pass over the original UTF-8, keeping both source offsets.
use super::split::{Axis, Size, Split, SplitIssue, SplitItem, SplitList, tenth};
use crate::{Error, Offset, Result};
use std::ops::Range;

pub(super) const MAX_NESTING: usize = 64;

impl Split {
    /// Read a split such as `30 [20 | *] / 70`. Missing and invalid
    /// entries remain selectable. More than 64 bracket levels or an
    /// unrepresentable numeric literal returns a limit error.
    pub fn parse(source: &str) -> Result<Self> {
        let mut cursor = Input { source, at: Offset::ZERO, issues: vec![] };
        let tree = cursor.list(0)?;
        axes(&tree, None, &mut cursor.issues);
        totals(&tree, &mut cursor.issues)?;
        Ok(Self { tree, issues: cursor.issues })
    }
}

struct Input<'a> {
    source: &'a str,
    at: Offset,
    issues: Vec<SplitIssue>,
}

pub(super) fn space(c: char) -> bool {
    c == '\u{feff}' || c.is_whitespace() && c != '\u{85}'
}

impl Input<'_> {
    fn peek(&self) -> Option<u8> {
        self.source.as_bytes().get(self.at.utf8).copied()
    }
    fn skip(&mut self, len: usize) {
        self.at = self.at + Offset::len_of(&self.source[self.at.utf8..self.at.utf8 + len]);
    }
    fn eat(&mut self, c: u8) -> bool {
        if self.peek() != Some(c) {
            return false;
        }
        self.skip(1);
        true
    }
    fn gap(&mut self) {
        let rest = &self.source[self.at.utf8..];
        self.skip(rest.len() - rest.trim_start_matches(space).len());
    }
    fn issue(&mut self, source: Range<Offset>, message: impl Into<String>) {
        self.issues.push(SplitIssue { source, message: message.into(), total: None });
    }
    fn number(&mut self) -> Result<Option<f64>> {
        let raw = &self.source[self.at.utf8..];
        let count = |s: &str| s.as_bytes().iter().take_while(|c| c.is_ascii_digit()).count();
        let mut n = count(raw);
        if raw.as_bytes().get(n) == Some(&b'.') {
            n += 1 + count(&raw[n + 1..]);
            if n == 1 {
                return Ok(None);
            }
        }
        if n == 0 {
            return Ok(None);
        }
        let value = raw[..n].parse::<f64>().map_err(|_| Error::Limit("comic split number"))?;
        if !value.is_finite() || !(10. * value).is_finite() {
            return Err(Error::Limit("comic split number"));
        }
        self.skip(n);
        Ok(Some(value))
    }
    fn size(&mut self) -> Result<Size> {
        if self.eat(b'*') {
            return Ok(Size::Auto { implicit: false });
        }
        let Some(start) = self.number()? else { return Ok(Size::Auto { implicit: true }) };
        let mut percent = self.eat(b'%');
        let mut end = None;
        let tilt = self.at;
        if self.eat(b'~') {
            end = self.number()?;
            if end.is_some() {
                percent |= self.eat(b'%');
            } else {
                self.issue(tilt..self.at, "a slant needs a number after \"~\"");
            }
        }
        Ok(Size::Fixed { start, end, percent })
    }
    fn list(&mut self, depth: usize) -> Result<SplitList> {
        if depth > MAX_NESTING {
            return Err(Error::Limit("comic split nesting"));
        }
        self.gap();
        let start = self.at;
        let mut items = vec![];
        let mut axis = None;
        loop {
            self.gap();
            let at = self.at;
            let size = self.size()?;
            let token = at..self.at;
            self.gap();
            let open = self.at;
            let children = if self.eat(b'[') {
                let list = self.list(depth + 1)?;
                self.gap();
                if !self.eat(b']') {
                    self.issue(open..self.at, "\"[\" is never closed");
                }
                Some(Box::new(list))
            } else {
                None
            };
            items.push(SplitItem { size, token, source: at..self.at, children });
            self.gap();
            let rest = &self.source[self.at.utf8..];
            let skip = rest.find(|c| c == '/' || c == '|' || (depth > 0 && c == ']')).unwrap_or(rest.len());
            if skip > 0 {
                let bad = self.at;
                self.skip(skip);
                self.issue(bad..self.at, format!("\"{}\" is not a size", rest[..skip].trim_matches(space)));
            }
            let at = self.at;
            let current = match self.peek() {
                Some(b'/') => Axis::Rows,
                Some(b'|') => Axis::Columns,
                _ => break,
            };
            self.skip(1);
            if *axis.get_or_insert(current) != current {
                self.issue(at..self.at, "a list mixes \"/\" and \"|\": put one of them inside brackets");
            }
        }
        Ok(SplitList { axis, items, source: start..self.at })
    }
}

fn axes(list: &SplitList, parent: Option<Axis>, issues: &mut Vec<SplitIssue>) {
    if let Some(axis) = parent
        && list.axis == parent
    {
        let sep = if axis == Axis::Rows { '|' } else { '/' };
        issues.push(SplitIssue {
            source: list.source.clone(),
            message: format!("a bracketed list splits its cell on the other axis: use \"{sep}\" inside it"),
            total: None,
        });
    }
    for child in list.items.iter().filter_map(|s| s.children.as_deref()) {
        axes(child, list.axis.or(parent), issues);
    }
}

fn totals(list: &SplitList, issues: &mut Vec<SplitIssue>) -> Result<()> {
    if list.items.len() > 1 {
        let mut sums = [0.; 2];
        for v in list.items.iter().filter_map(|s| s.size.values()) {
            sums[0] += v[0];
            sums[1] += v[1];
        }
        if sums.iter().any(|v| !(10. * v).is_finite()) {
            return Err(Error::Limit("comic split total"));
        }
        if let Some(total) = sums.into_iter().find(|&n| n > 100. + 1e-6) {
            let total = tenth(total);
            issues.push(SplitIssue {
                source: list.source.clone(),
                message: format!("the sizes add up to {total} %"),
                total: Some(total),
            });
        }
    }
    for child in list.items.iter().filter_map(|s| s.children.as_deref()) {
        totals(child, issues)?;
    }
    Ok(())
}
