use super::{BLANK, Code, Settings, cells::Table};
use crate::{Error, Result};

fn spaces(n: usize) -> String {
    std::iter::repeat_n(BLANK, n).collect()
}
/// Wrap Unicode cells into embosser rows. Indents are one-based column
/// numbers. Leave room for a cell and its continuation hyphen even when
/// a deeply nested list has a larger indent than the page can accommodate.
pub fn wrap(text: &str, width: usize, first: usize, runover: usize, code: Code) -> Vec<String> {
    let width = width.clamp(2, 100);
    let offset = |n: usize| n.saturating_sub(1).min(width - 2);
    wrap_words(text.split([BLANK, ' ']), width, offset(first), offset(runover), code.table().value("hyphen"))
}

/// Wrap caller-supplied braille cells with a specific continuation sign.
/// The columns are one-based. A blank cell separates words. Unlike page
/// layout, this operation also supports display lines wider than 100 cells.
pub fn wrap_cells(text: &str, width: usize, first: usize, runover: usize, hyphen: &str) -> Vec<String> {
    let width = width.max(1);
    let offset = |n: usize| n.saturating_sub(1).min(width - 1);
    wrap_words(text.split(BLANK), width, offset(first), offset(runover), hyphen)
}

fn wrap_words<'a>(
    words: impl Iterator<Item = &'a str>,
    width: usize,
    mut indent: usize,
    next: usize,
    hyphen: &str,
) -> Vec<String> {
    let mut rows = Vec::new();
    let mut line = String::new();
    let mut used = 0;
    for word in words.filter(|s| !s.is_empty()) {
        let mut word = word;
        let mut len = word.chars().count();
        if used != 0 {
            if used + len < width - indent {
                line.push(BLANK);
                used += 1;
            } else {
                rows.push(std::mem::take(&mut line));
                used = 0;
                indent = next;
            }
        }
        while len > width - indent {
            let count = (width - indent - 1).max(1);
            let at = word.char_indices().nth(count).unwrap().0;
            let mut l = spaces(indent);
            l.push_str(&word[..at]);
            l.push_str(hyphen);
            rows.push(l);
            word = &word[at..];
            len -= count;
            indent = next;
        }
        if used == 0 {
            line = spaces(indent)
        }
        line.push_str(word);
        used += len;
    }
    // Text with no cells leaves its indent, so that it takes a line even at
    // the top of a page.
    if rows.is_empty() && used == 0 {
        line = spaces(indent)
    }
    if used != 0 || rows.is_empty() {
        rows.push(line)
    }
    rows
}

pub(super) struct Pager {
    pub width: usize,
    body: usize,
    table: Table<'static>,
    page: Vec<String>,
    pages: Vec<Vec<String>>,
    limit: usize,
    used: usize,
}
impl Pager {
    pub fn new(s: Settings, limit: usize) -> Self {
        Self {
            width: s.cells_per_line,
            body: s.lines_per_page - 1,
            table: s.code.table(),
            page: Vec::new(),
            pages: Vec::new(),
            limit,
            used: 0,
        }
    }
    pub fn new_page(&mut self) {
        if !self.page.is_empty() {
            let number = self.table.number(self.pages.len() + 1);
            let mut footer = spaces(self.width.saturating_sub(number.chars().count()));
            footer.push_str(&number);
            self.page.resize(self.body, String::new());
            self.page.push(footer);
            self.used = self.used.saturating_add(self.width + 1);
            self.pages.push(std::mem::take(&mut self.page));
        }
    }
    pub fn keep(&mut self, n: usize) {
        if self.body - self.page.len() < n.min(self.body) {
            self.new_page()
        }
    }
    pub fn blank(&mut self) {
        if self.page.last().is_some_and(|s| !s.is_empty()) {
            self.push(String::new())
        }
    }
    pub fn push(&mut self, mut line: String) {
        if self.page.len() >= self.body {
            self.new_page()
        }
        if line.is_empty() && self.page.is_empty() {
            return;
        }
        line.truncate(line.trim_end_matches(BLANK).len());
        self.used = self.used.saturating_add(2 + line.len() / 3);
        if self.used <= self.limit {
            self.page.push(line)
        }
    }
    pub fn rule(&mut self, c: char) {
        self.push(std::iter::repeat_n(c, self.width).collect())
    }
    pub fn lines(&mut self, lines: Vec<String>) {
        for line in lines {
            self.push(line)
        }
    }
    pub fn block(&mut self, text: &str, first: usize, rest: usize) {
        self.lines(wrap(text, self.width, first, rest, self.table.code));
    }
    pub fn centered(&self, text: &str) -> Vec<String> {
        wrap(text, self.width - 6, 1, 1, self.table.code)
            .into_iter()
            .map(|line| {
                let mut out = spaces((self.width - line.chars().count()) / 2);
                out.push_str(&line);
                out
            })
            .collect()
    }
    pub fn check(&self) -> Result<()> {
        if self.used > self.limit { Err(Error::Limit("publication bytes")) } else { Ok(()) }
    }
    pub fn finish(mut self) -> Result<Vec<Vec<String>>> {
        self.new_page();
        self.check()?;
        Ok(self.pages)
    }
}
