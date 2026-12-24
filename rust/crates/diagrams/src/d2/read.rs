//! The statements of a D2 source: key paths, chains of connections, values
//! and blocks, each with its line. What is not read, such as globs, imports
//! and edge indexes, is reported by line.
use crate::{
    model::Skipped,
    pattern::re,
    text::{is_space, trim},
};

/// Blocks nested deeper than this are passed over, and longer paths too.
pub(super) const DEEPEST: usize = 200;

pub(super) type Path = Vec<String>;

#[derive(Clone, Debug)]
pub(super) struct Statement {
    /// The ends of a connection, a single one for a key.
    pub chain: Vec<Path>,
    /// The operators between them.
    pub ops: Vec<&'static str>,
    pub value: Option<String>,
    pub block: Option<Vec<Statement>>,
    pub line: usize,
}

impl Statement {
    /// The path of a key, `None` for a connection.
    pub fn key(&self) -> Option<&[String]> {
        self.ops.is_empty().then(|| self.chain[0].as_slice())
    }
    /// The keys of its block.
    pub fn keys(&self) -> impl Iterator<Item = (&[String], &Self)> {
        self.block.iter().flatten().filter_map(|b| Some((b.key()?, b)))
    }
    /// The value of the first key of its block that begins with `name`.
    pub fn setting(&self, name: &str) -> Option<&str> {
        self.keys().find(|(key, _)| key[0] == name)?.1.value.as_deref()
    }
}

pub(super) fn read(source: &str) -> (Vec<Statement>, Vec<Skipped>) {
    let source = source.replace("\r\n", "\n").replace('\r', "\n");
    let breaks = source.match_indices('\n').map(|(i, _)| i).collect();
    let mut reader = Reader { text: &source, at: 0, breaks, skipped: vec![] };
    let statements = reader.block(0);
    (statements, reader.skipped)
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    breaks: Vec<usize>,
    skipped: Vec<Skipped>,
}

/// The operator that begins `s`. A longer run of dashes is none.
fn operator(s: &str) -> Option<&'static str> {
    let op = ["<->", "->", "<-", "--"].into_iter().find(|op| s.starts_with(op))?;
    let run = op == "--" && s[2..].starts_with('-') && !s[3..].starts_with('>');
    (!run).then_some(op)
}

impl<'a> Reader<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }
    fn next(&self) -> Option<char> {
        self.rest().chars().next()
    }
    /// Go to the first sign that `stops`, or to the end, and give the words
    /// up to there.
    fn until(&mut self, stops: impl Fn(usize, char) -> bool) -> &'a str {
        let rest = self.rest();
        let end = rest.char_indices().find(|&(i, c)| stops(i, c)).map_or(rest.len(), |(i, _)| i);
        self.at += end;
        &rest[..end]
    }
    fn rest_of_line(&mut self) -> &'a str {
        trim(self.until(|_, c| c == '\n'))
    }
    fn pass_spaces(&mut self) {
        self.until(|_, c| c != ' ' && c != '\t');
    }
    fn skip(&mut self, line: usize, text: impl Into<String>) {
        self.skipped.push(Skipped { line, text: text.into() });
    }

    fn quoted(&mut self) -> Option<String> {
        let rest = self.rest();
        let mut signs = rest.char_indices();
        let quote = signs.next().map(|(_, c)| c).filter(|c| matches!(c, '"' | '\''))?;
        let mut out = String::new();
        while let Some((i, c)) = signs.next() {
            if c == quote {
                self.at += i + 1;
                return Some(out);
            }
            out.push(match c {
                '\\' => match signs.next() {
                    Some((_, 'n')) => '\n',
                    Some((_, c)) => c,
                    None => c,
                },
                c => c,
            });
        }
        self.at = self.text.len();
        Some(out)
    }

    fn path(&mut self) -> Option<Path> {
        let mut out = Path::new();
        loop {
            self.pass_spaces();
            let segment = self.quoted().or_else(|| {
                let rest = self.rest();
                let words = trim(self.until(|i, c| ".:;{}\n#".contains(c) || operator(&rest[i..]).is_some()));
                (!words.is_empty()).then(|| words.into())
            });
            let Some(segment) = segment else { break };
            out.push(segment);
            self.pass_spaces();
            if self.next() != Some('.') {
                break;
            }
            self.at += 1;
        }
        (!out.is_empty()).then_some(out)
    }

    /// The words of `|md … |` without the marks of their headings, their
    /// bold and their code.
    fn block_string(&mut self) -> String {
        let pipes = self.until(|_, c| c != '|');
        self.until(|_, c| !(c.is_ascii_alphanumeric() || c == '_' || c == '`'));
        let rest = self.rest();
        let end = rest.find(pipes).unwrap_or(rest.len());
        self.at = (self.at + end + pipes.len()).min(self.text.len());
        let s = re!(r"^\s*#+\s*", "m").replace(&rest[..end], |_| String::new());
        let s = re!(r"\*\*(.+?)\*\*").replace(&s, |m| m.at(1).into());
        let s = re!(r"`([^`]*)`").replace(&s, |m| m.at(1).into());
        s.split('\n').map(trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
    }

    fn value(&mut self, inside: bool) -> String {
        self.pass_spaces();
        if self.next() == Some('|') {
            return self.block_string();
        }
        if let Some(words) = self.quoted() {
            return words;
        }
        let (text, start) = (self.text, self.at);
        let comment = |i: usize| text[..start + i].chars().next_back().is_none_or(is_space);
        trim(self.until(|i, c| matches!(c, '\n' | ';' | '{') || inside && c == '}' || c == '#' && comment(i))).into()
    }

    /// The statements up to the end, or up to the `}` of a block.
    fn block(&mut self, depth: usize) -> Vec<Statement> {
        let mut out = Vec::new();
        while let Some(c) = self.next() {
            let line = self.breaks.partition_point(|b| *b < self.at) + 1;
            match c {
                ' ' | '\t' | '\n' | ';' => self.at += 1,
                '#' => {
                    self.rest_of_line();
                }
                '}' => {
                    self.at += 1;
                    if depth > 0 {
                        return out;
                    }
                    self.skip(line, "}");
                }
                _ => out.extend(self.statement(c, line, depth)),
            }
        }
        out
    }

    fn statement(&mut self, first: char, line: usize, depth: usize) -> Option<Statement> {
        let unread = matches!(first, '(' | '*' | '&' | '!') || self.rest().starts_with("...@");
        let path = if unread { None } else { self.path() };
        let Some(path) = path else {
            let text = self.rest_of_line();
            self.skip(line, text);
            return None;
        };
        if path.len() > DEEPEST || path.iter().any(|k| k.contains('*')) {
            self.skip(line, path.join("."));
            self.rest_of_line();
            return None;
        }
        let mut chain = vec![path];
        let mut ops = Vec::new();
        loop {
            self.pass_spaces();
            let Some(op) = operator(self.rest()) else { break };
            self.at += op.len();
            let Some(mut next) = self.path() else { break };
            next.truncate(DEEPEST);
            ops.push(op);
            chain.push(next);
        }
        let mut value = None;
        if self.next() == Some(':') {
            self.at += 1;
            value = Some(self.value(depth > 0)).filter(|v| ops.is_empty() || !v.is_empty());
        }
        self.pass_spaces();
        let mut block = None;
        if self.next() == Some('{') {
            self.at += 1;
            if depth < DEEPEST {
                block = Some(self.block(depth + 1));
            } else {
                self.skip(line, "{");
                self.pass_block();
            }
        }
        Some(Statement { chain, ops, value, block, line })
    }

    /// Go past the `}` of an open block.
    fn pass_block(&mut self) {
        let mut open = 1;
        while let Some(c) = self.next().filter(|_| open > 0) {
            match c {
                '{' => open += 1,
                '}' => open -= 1,
                _ => {}
            }
            self.at += c.len_utf8();
        }
    }
}
