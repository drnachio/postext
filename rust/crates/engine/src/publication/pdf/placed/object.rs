//! The values of a PDF file and their tokens. The input is not trusted:
//! what cannot be read is `None`, and values nest to a fixed depth.
use indexmap::IndexMap;
use std::{ops::Range, sync::Arc};

/// Arrays and dictionaries inside one another.
const DEPTH: usize = 64;
/// Values in one object, or before one operator.
pub(super) const ROOM: usize = 2 << 20;

pub(super) type Dict = IndexMap<Vec<u8>, Object>;

/// A value. A clone shares its content, so the address of a dictionary says
/// whether two values are the same one.
#[derive(Clone, Debug)]
pub(super) enum Object {
    Null,
    Bool(bool),
    Int(i64),
    Real(f64),
    Name(Arc<[u8]>),
    String(Arc<[u8]>),
    Array(Arc<Vec<Object>>),
    Dict(Arc<Dict>),
    Stream(Arc<Stream>),
    /// An object by its number. Generations are of no use to a reader.
    Ref(u32),
}
#[derive(Debug)]
pub(super) struct Stream {
    pub dict: Arc<Dict>,
    /// The encoded bytes, by their place in the file.
    pub at: Range<usize>,
}

impl Object {
    pub fn name(&self) -> Option<&[u8]> {
        if let Self::Name(n) = self { Some(n) } else { None }
    }
    pub fn int(&self) -> Option<i64> {
        match self {
            Self::Int(n) => Some(*n),
            Self::Real(n) if n.fract() == 0. && n.abs() < 1e15 => Some(*n as i64),
            _ => None,
        }
    }
    pub fn number(&self) -> Option<f64> {
        match self {
            Self::Int(n) => Some(*n as f64),
            Self::Real(n) => Some(*n),
            _ => None,
        }
    }
    pub fn array(&self) -> Option<&[Object]> {
        if let Self::Array(a) = self { Some(a) } else { None }
    }
    /// The entries of a dictionary, or those of a stream.
    pub fn dict(&self) -> Option<&Arc<Dict>> {
        match self {
            Self::Dict(d) => Some(d),
            Self::Stream(s) => Some(&s.dict),
            _ => None,
        }
    }
    pub fn is(&self, name: &str) -> bool {
        self.name() == Some(name.as_bytes())
    }
}

pub(super) enum Token<'a> {
    Value(Object),
    ArrayStart,
    ArrayEnd,
    DictStart,
    DictEnd,
    /// A keyword or an operator.
    Word(&'a [u8]),
}

pub(super) fn space(b: u8) -> bool {
    matches!(b, 0 | 9 | 10 | 12 | 13 | 32)
}
fn regular(b: u8) -> bool {
    !space(b) && !b"()<>[]{}/%".contains(&b)
}

pub(super) struct Lexer<'a> {
    pub data: &'a [u8],
    pub at: usize,
    /// Values that may still be read.
    pub room: usize,
}
impl<'a> Lexer<'a> {
    pub fn new(data: &'a [u8], at: usize) -> Self {
        Self { data, at, room: ROOM }
    }
    fn peek(&self) -> Option<u8> {
        self.data.get(self.at).copied()
    }
    /// Pass over white space and comments.
    pub fn blanks(&mut self) {
        while let Some(b) = self.peek() {
            if b == b'%' {
                while self.peek().is_some_and(|b| b != b'\n' && b != b'\r') {
                    self.at += 1;
                }
            } else if space(b) {
                self.at += 1;
            } else {
                break;
            }
        }
    }
    fn run(&mut self) -> &'a [u8] {
        let start = self.at;
        while self.peek().is_some_and(regular) {
            self.at += 1;
        }
        &self.data[start..self.at]
    }
    pub fn token(&mut self) -> Option<Token<'a>> {
        self.blanks();
        let first = self.peek()?;
        let here = self.at;
        let pair = self.data.get(self.at + 1) == Some(&first);
        let mut take = |n: usize, token| {
            self.at += n;
            Some(token)
        };
        match first {
            b'[' => take(1, Token::ArrayStart),
            b']' => take(1, Token::ArrayEnd),
            b'<' if pair => take(2, Token::DictStart),
            b'>' if pair => take(2, Token::DictEnd),
            b'<' => Some(Token::Value(Object::String(self.hex().into()))),
            b'(' => Some(Token::Value(Object::String(self.literal().into()))),
            b'/' => {
                self.at += 1;
                Some(Token::Value(Object::Name(unescape(self.run()).into())))
            }
            b'{' | b'}' | b')' | b'>' => {
                self.at += 1;
                Some(Token::Word(&self.data[here..=here]))
            }
            _ => {
                let word = self.run();
                Some(match (word, number(word)) {
                    (_, Some(n)) => Token::Value(n),
                    (b"true", _) => Token::Value(Object::Bool(true)),
                    (b"false", _) => Token::Value(Object::Bool(false)),
                    (b"null", _) => Token::Value(Object::Null),
                    _ => Token::Word(word),
                })
            }
        }
    }
    fn hex(&mut self) -> Vec<u8> {
        self.at += 1;
        let mut out = vec![];
        let mut high = None;
        while let Some(b) = self.peek() {
            self.at += 1;
            if b == b'>' {
                break;
            }
            let Some(digit) = (b as char).to_digit(16).map(|d| d as u8) else { continue };
            match high.take() {
                Some(h) => out.push(h << 4 | digit),
                None => high = Some(digit),
            }
        }
        out.extend(high.map(|h| h << 4));
        out
    }
    fn literal(&mut self) -> Vec<u8> {
        self.at += 1;
        let mut out = vec![];
        let mut open = 1usize;
        while let Some(b) = self.peek() {
            self.at += 1;
            match b {
                b'(' => open += 1,
                b')' => {
                    open -= 1;
                    if open == 0 {
                        break;
                    }
                }
                b'\\' => {
                    let Some(e) = self.peek() else { break };
                    self.at += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'\r' => self.at += usize::from(self.peek() == Some(b'\n')),
                        b'\n' => (),
                        b'0'..=b'7' => {
                            let mut code = u32::from(e - b'0');
                            for _ in 0..2 {
                                let Some(d @ b'0'..=b'7') = self.peek() else { break };
                                code = code * 8 + u32::from(d - b'0');
                                self.at += 1;
                            }
                            out.push(code as u8);
                        }
                        other => out.push(other),
                    }
                    continue;
                }
                _ => (),
            }
            out.push(b);
        }
        out
    }
    /// A value of a file, where `5 0 R` is one.
    pub fn object(&mut self) -> Option<Object> {
        let token = self.token()?;
        self.value(token, true, DEPTH)
    }
    /// The value that a token starts.
    pub fn value(&mut self, token: Token<'a>, refs: bool, depth: usize) -> Option<Object> {
        let depth = depth.checked_sub(1)?;
        self.room = self.room.checked_sub(1)?;
        match token {
            Token::Value(Object::Int(n)) if refs => Some(self.reference(n).unwrap_or(Object::Int(n))),
            Token::Value(o) => Some(o),
            Token::ArrayStart => {
                let mut items = vec![];
                loop {
                    match self.token()? {
                        Token::ArrayEnd => return Some(Object::Array(Arc::new(items))),
                        Token::Word(_) => items.push(Object::Null),
                        token => items.push(self.value(token, refs, depth)?),
                    }
                }
            }
            Token::DictStart => {
                let mut dict = Dict::new();
                loop {
                    let key = match self.token()? {
                        Token::DictEnd => return Some(Object::Dict(Arc::new(dict))),
                        Token::Value(Object::Name(key)) => key,
                        // Something else where a key goes.
                        _ => continue,
                    };
                    let value = match self.token()? {
                        Token::DictEnd => return Some(Object::Dict(Arc::new(dict))),
                        Token::Word(_) => Object::Null,
                        token => self.value(token, refs, depth)?,
                    };
                    dict.insert(key.to_vec(), value);
                }
            }
            _ => None,
        }
    }
    /// The rest of `5 0 R`.
    fn reference(&mut self, n: i64) -> Option<Object> {
        let id = u32::try_from(n).ok()?;
        let start = self.at;
        if let Some(Token::Value(Object::Int(0..=65535))) = self.token()
            && let Some(Token::Word(b"R")) = self.token()
        {
            return Some(Object::Ref(id));
        }
        self.at = start;
        None
    }
    /// The number of the object that starts here.
    pub fn header(&mut self) -> Option<u32> {
        let Token::Value(Object::Int(n)) = self.token()? else { return None };
        let Token::Value(Object::Int(_)) = self.token()? else { return None };
        let Token::Word(b"obj") = self.token()? else { return None };
        u32::try_from(n).ok()
    }
}

fn number(word: &[u8]) -> Option<Object> {
    if !word.iter().all(|b| matches!(b, b'0'..=b'9' | b'+' | b'-' | b'.')) {
        return None;
    }
    let text = std::str::from_utf8(word).ok()?;
    if let Ok(n) = text.parse::<i64>() {
        return Some(Object::Int(n));
    }
    // `--5` and `1.2.3` are read as other readers do, by what makes sense.
    Some(Object::Real(text.parse::<f64>().ok().filter(|n| n.is_finite()).unwrap_or(0.)))
}
fn unescape(name: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(name.len());
    let mut rest = name;
    while let Some((&b, tail)) = rest.split_first() {
        rest = tail;
        let digit = |i: usize| tail.get(i).and_then(|&b| (b as char).to_digit(16));
        if b == b'#'
            && let (Some(h), Some(l)) = (digit(0), digit(1))
        {
            out.push((h << 4 | l) as u8);
            rest = &tail[2..];
        } else {
            out.push(b);
        }
    }
    out
}
