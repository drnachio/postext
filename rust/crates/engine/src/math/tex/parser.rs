//! Reads TeX from left to right. Commands expand in the text that is
//! left, atoms go to a stack of open groups.
use super::{
    data::{self, Entry},
    items::{Elem, Kind},
    tables::{Array, Settings},
    tree::{Id, OP, Tree, Val},
};
use crate::{Error, Result};
use std::collections::HashMap;

/// Arguments nested in arguments. Each level is a parser of its own.
pub(super) const NESTED: usize = 48;
/// Groups open at the same time.
const OPEN: usize = 160;
const EXPANSIONS: usize = 1000;
const LENGTH: usize = 65_536;

pub(super) fn bad(reason: &str) -> Error {
    Error::Unsupported(format!("TeX {reason}"))
}

/// Letters that join into one identifier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Join {
    Letters,
    Operator,
}
#[derive(Clone, Debug, Default)]
pub(super) struct Env {
    pub font: Option<&'static str>,
    pub join: Option<Join>,
    pub no_auto: bool,
    pub letters: bool,
    pub color: Option<String>,
    pub bold: bool,
    pub root: bool,
    pub arrow_width: Option<String>,
    pub arrow_height: Option<String>,
    pub display: bool,
    // Inside a text box.
    pub variant: Option<&'static str>,
    pub size: Option<f64>,
    pub ink: Option<String>,
}
#[derive(Default)]
pub(super) struct Global {
    pub inner: bool,
    pub equation: bool,
    pub left_root: Option<String>,
    pub up_root: Option<String>,
    pub empheq: String,
}
/// A command defined in the formula itself.
#[derive(Clone)]
pub(super) enum User {
    Alias(Entry, String),
    Macro(String, usize, Option<String>),
    Template(String, usize, Vec<Option<String>>),
    Arrow(u32, f64, f64),
    Paired(super::mathtools::Paired),
}
#[derive(Clone)]
pub(super) struct UserEnv {
    pub begin: String,
    pub end: String,
    pub count: usize,
    pub default: Option<String>,
}
/// Everything the parsers of one formula share.
#[derive(Default)]
pub(super) struct State {
    pub tree: Tree,
    pub commands: HashMap<String, User>,
    pub delimiters: HashMap<String, String>,
    pub environments: HashMap<String, UserEnv>,
    pub colors: HashMap<String, String>,
    pub unknown: Vec<String>,
    pub tags: super::tags::Tags,
    pub settings: Settings,
    pub centers: Vec<Id>,
    pub nested: usize,
}
#[derive(Default)]
pub(super) struct TextBox {
    pub buffer: String,
    pub nodes: Vec<Id>,
    pub envs: Vec<Env>,
}
pub(super) struct P<'s> {
    pub s: String,
    pub i: usize,
    pub stack: Vec<Elem>,
    pub global: Global,
    pub st: &'s mut State,
    pub text: Option<Box<TextBox>>,
    expansions: usize,
    // A digit after ^ or _ stands alone.
    single: bool,
}

/// What an operand of a command starts with.
pub(super) fn word(s: &str) -> usize {
    s.bytes().take_while(u8::is_ascii_alphabetic).count()
}
pub(super) fn trim(s: &str) -> &str {
    let t = s.trim();
    // Keep the space of a control space at the end.
    if t.ends_with('\\') && s.ends_with(' ') { &s[s.len() - s.trim_start().len()..][..t.len() + 1] } else { t }
}

impl<'s> P<'s> {
    fn open(s: String, env: Env, st: &'s mut State) -> Result<Self> {
        st.nested += 1;
        if st.nested > NESTED {
            return Err(Error::Limit("formula nesting"));
        }
        let start = Elem { kind: Kind::Start, nodes: vec![], env };
        let global = Global { inner: true, ..Global::default() };
        Ok(P { s, i: 0, stack: vec![start], global, st, text: None, expansions: 0, single: false })
    }
    fn finish(&mut self) -> Result<Id> {
        self.read()?;
        self.push(Elem::new(Kind::Stop))?;
        self.st.nested -= 1;
        match self.stack.last() {
            Some(e) if matches!(e.kind, Kind::Mml) => Ok(e.nodes[0]),
            _ => Err(bad("incomplete expression")),
        }
    }
    pub fn whole(s: &str, display: bool, st: &'s mut State) -> Result<Id> {
        let mut p = Self::open(s.to_owned(), Env { display, ..Env::default() }, st)?;
        p.global.inner = false;
        p.finish()
    }
    /// Read a piece of TeX with an environment of its own.
    pub fn with(&mut self, s: impl Into<String>, env: Env) -> Result<Id> {
        P::open(s.into(), env, self.st)?.finish()
    }
    /// Read the index of a root, with the shifts it asks for.
    pub fn index(&mut self, s: String) -> Result<(Id, Global)> {
        let env = Env { root: true, ..self.env().clone() };
        let mut p = P::open(s, env, self.st)?;
        let id = p.finish()?;
        Ok((id, p.global))
    }
    pub fn sub(&mut self, s: impl Into<String>) -> Result<Id> {
        let env = self.env().clone();
        self.with(s, env)
    }
    /// Read text with the commands allowed in a text box.
    pub fn text_box(&mut self, s: &str, env: Env, level: Option<f64>) -> Result<Id> {
        let mut p = P::open(s.to_owned(), env, self.st)?;
        p.text = Some(Box::default());
        p.finish_text()?;
        let nodes = p.text.take().map(|t| t.nodes).unwrap_or_default();
        p.st.nested -= 1;
        Ok(match (level, nodes.as_slice()) {
            (Some(n), _) => self.make("mstyle", &nodes, &[("displaystyle", false.into()), ("scriptlevel", n.into())]),
            (None, [one]) => *one,
            _ => self.make("mrow", &nodes, &[]),
        })
    }
    fn finish_text(&mut self) -> Result<()> {
        self.read()?;
        self.save_text();
        Ok(())
    }
    pub fn read(&mut self) -> Result<()> {
        while let Some(c) = self.peek() {
            self.i += c.len_utf8();
            if self.text.is_some() {
                self.text_character(c)?
            } else {
                self.character(c)?
            }
            self.st.tree.check()?;
        }
        Ok(())
    }

    pub fn env(&self) -> &Env {
        static NONE: std::sync::OnceLock<Env> = std::sync::OnceLock::new();
        let open = self.stack.iter().rev().find(|e| e.kind.open());
        open.map_or_else(|| NONE.get_or_init(Env::default), |e| &e.env)
    }
    pub fn env_mut(&mut self) -> &mut Env {
        let at = self.stack.iter().rposition(|e| e.kind.open()).unwrap_or(0);
        &mut self.stack[at].env
    }
    pub fn top(&mut self) -> &mut Elem {
        let at = self.stack.len() - 1;
        &mut self.stack[at]
    }
    pub fn table(&mut self) -> Option<&mut Array> {
        match &mut self.top().kind {
            Kind::Array(a) => Some(a),
            _ => None,
        }
    }
    pub fn make(&mut self, kind: &'static str, children: &[Id], attrs: &[(&'static str, Val)]) -> Id {
        let id = self.st.tree.node(kind, children);
        for (k, v) in attrs {
            self.st.tree.assign(id, k, v.clone())
        }
        id
    }
    pub fn token(&mut self, kind: &'static str, text: impl Into<String>, attrs: &[(&'static str, Val)]) -> Id {
        let bold = kind != "mtext" && self.text.is_none() && self.env().bold;
        let id = self.st.tree.token(kind, text);
        for (k, v) in attrs {
            self.st.tree.assign(id, k, v.clone())
        }
        self.st.tree.nodes[id].mark.bold = bold;
        id
    }
    pub fn font(&self) -> Option<Val> {
        self.env().font.filter(|f| !f.is_empty()).map(Val::from)
    }
    fn faced(&mut self, id: Id) {
        if let Some(f) = self.font() {
            self.st.tree.attr(id, "mathvariant", f)
        }
    }

    pub fn push_node(&mut self, id: Id) -> Result<()> {
        if self.st.tree.inferred(id) {
            for k in self.st.tree.kids(id) {
                self.push(Elem::node(k))?
            }
            return Ok(());
        }
        self.push(Elem::node(id))
    }
    pub fn push(&mut self, mut item: Elem) -> Result<()> {
        if self.text.is_some() {
            return self.push_text(item);
        }
        if let Some(mut top) = self.stack.pop() {
            use super::items::Check;
            let checked = self.check(&mut top, item)?;
            match checked {
                Check::Keep(back) => {
                    self.stack.push(top);
                    item = back;
                }
                Check::Stop => {
                    self.stack.push(top);
                    return Ok(());
                }
                Check::Again => item = top,
                Check::Replace(list) => {
                    for e in list {
                        self.push(e)?
                    }
                    return Ok(());
                }
            }
        }
        if item.kind.open() && !matches!(item.kind, Kind::Array(_)) {
            item.env = self.env().clone()
        }
        if self.stack.len() >= OPEN {
            return Err(Error::Limit("formula nesting"));
        }
        self.stack.push(item);
        Ok(())
    }
    /// Take the last atom, for a script or a prime.
    pub fn previous(&mut self) -> Option<Id> {
        self.top().nodes.pop()
    }

    pub fn parse_argument(&mut self) -> Result<Id> {
        let arg = self.argument()?;
        let env = self.env().clone();
        if self.text.is_some() { self.text_box(&arg, env, None) } else { self.with(arg, env) }
    }
    pub fn star(&mut self) -> bool {
        self.eat('*')
    }
    /// Put text in place of what was read so far.
    pub fn expand(&mut self, text: &str) -> Result<()> {
        let next = join(text, self.rest())?;
        self.s = next;
        self.i = 0;
        self.expansions += 1;
        if self.expansions > EXPANSIONS { Err(Error::Limit("formula expansion")) } else { Ok(()) }
    }

    fn character(&mut self, c: char) -> Result<()> {
        match c {
            '\\' => {
                let name = self.cs();
                self.command(&name)
            }
            '{' => self.push(Elem::new(Kind::Open)),
            '}' => self.push(Elem::new(Kind::Close)),
            '~' => {
                let n = self.token("mtext", "\u{a0}", &[]);
                self.push_node(n)
            }
            '^' | '_' => self.script(c == '^'),
            ' ' | '\t' | '\r' | '\n' | '\u{a0}' => Ok(()),
            '\'' | '’' => self.prime(),
            '%' => {
                self.i += self.rest().find('\n').unwrap_or(self.rest().len());
                Ok(())
            }
            '&' => self.entry(),
            '#' => Err(bad("parameter outside a definition")),
            '|' => self.bar(true),
            ':' => self.colon(true, false, false),
            '@' => self.arrow_cell(),
            '-' | '*' if self.env().letters => self.variable(c),
            'a'..='z' | 'A'..='Z' => self.variable(c),
            '0'..='9' | '.' | ',' => self.digit(c),
            _ => self.other(c),
        }
    }
    pub fn command(&mut self, name: &str) -> Result<()> {
        if let Some(c) = self.st.delimiters.get(&format!("\\{name}")).cloned() {
            let n = self.token("mo", c, &[("fence", false.into()), ("stretchy", false.into())]);
            return self.push_node(n);
        }
        if let Some(user) = self.st.commands.get(name).cloned() {
            return self.user(user);
        }
        match data::command(name) {
            Some(e) => self.call(e, name),
            None => self.undefined(name),
        }
    }
    pub fn undefined(&mut self, name: &str) -> Result<()> {
        let source = format!("\\{name}");
        let n = self.token("mtext", source.as_str(), &[("mathcolor", "red".into())]);
        if !self.st.unknown.contains(&source) {
            self.st.unknown.push(source)
        }
        self.push_node(n)
    }
    fn variable(&mut self, c: char) -> Result<()> {
        let env = self.env();
        let font = env.font;
        let mut text = String::from(c);
        let mut plain = false;
        if let Some(join) = env.join.filter(|_| font != Some("")) {
            let more = |c: &char| c.is_ascii_alphabetic() || join == Join::Operator && matches!(c, '-' | '*');
            text.extend(self.rest().chars().take_while(more));
            plain = font == Some("normal") && env.no_auto && text.len() > 1;
        }
        self.i += text.len() - 1;
        let n = self.token("mi", text, &[]);
        self.faced(n);
        if plain {
            self.st.tree.nodes[n].mark.auto = Some(false)
        }
        self.push_node(n)
    }
    fn digit(&mut self, c: char) -> Result<()> {
        let single = std::mem::take(&mut self.single);
        self.i -= 1;
        let n = if single { 1 } else { number(self.rest()) };
        let id = if n == 0 {
            self.i += 1;
            self.token("mo", c, &[])
        } else {
            let text = self.rest()[..n].replace(['{', '}'], "");
            self.i += n;
            self.token("mn", text, &[])
        };
        self.faced(id);
        self.push_node(id)
    }
    /// A character with no command of its own.
    pub fn other(&mut self, c: char) -> Result<()> {
        let (kind, _, normal) = data::range(c).unwrap_or(("mo", 0, false));
        let c = match c {
            '-' => '−',
            '*' => '∗',
            '`' => '‘',
            c => c,
        };
        let id = self.token(kind, c, &[]);
        self.faced(id);
        if normal {
            self.st.tree.attr(id, "mathvariant", "normal")
        }
        self.st.tree.nodes[id].mark.stretch = kind == "mo";
        self.push_node(id)
    }
    fn script(&mut self, up: bool) -> Result<()> {
        self.single = self.next().is_some_and(|c| c.is_ascii_digit());
        let mut primes = None;
        let base = if let Kind::Prime = self.top().kind {
            let e = self.stack.pop().map(|e| e.nodes).unwrap_or_default();
            primes = e.get(1).copied();
            e.first().copied()
        } else {
            self.previous()
        };
        let mut base = match base {
            Some(b) => b,
            None => self.token("mi", "", &[]),
        };
        let t = &mut self.st.tree;
        let moves = t.nodes[base].mark.moves;
        let at = if up { 2 } else { 1 };
        let kind = t.kind(base);
        let (sub, under) = (t.is(base, "msubsup"), t.is(base, "munderover"));
        let full = t.kid(base, at).is_some();
        if sub && kind != "msup" && full || under && kind != "mover" && full && !t.nodes[base].mark.scripts_ok {
            return Err(bad(if up { "double superscript" } else { "double subscript" }));
        }
        if !sub || kind == "msup" {
            if moves == Some(true) {
                if !under || kind == "mover" || full {
                    base = t.node("munderover", &[base]);
                    t.nodes[base].mark.moves = Some(true);
                }
            } else {
                base = t.node("msubsup", &[base]);
            }
        }
        self.push(Elem { nodes: vec![base], ..Elem::new(Kind::Script { at, primes, moves }) })
    }
    fn prime(&mut self) -> Result<()> {
        let base = match self.previous() {
            Some(b) => b,
            None => self.make("mi", &[], &[]),
        };
        let t = &self.st.tree;
        if t.is(base, "msubsup") && t.kind(base) != "msup" && t.kid(base, 2).is_some() {
            return Err(bad("double superscript"));
        }
        let mut n = 1;
        while matches!(self.next(), Some('\'' | '’')) {
            self.eat('\'');
            self.eat('’');
            n += 1;
        }
        let text = match n {
            1..=3 => ["′", "″", "‴"][n - 1].to_owned(),
            4 => "⁗".into(),
            _ => "′".repeat(n),
        };
        let mark = self.token("mo", text, &[("variantForm", true.into())]);
        self.push(Elem { nodes: vec![base, mark], ..Elem::new(Kind::Prime) })
    }
    /// A named function or an operator name, waiting for its operand.
    pub fn function(&mut self, id: Id) -> Result<()> {
        self.push(Elem { nodes: vec![id], ..Elem::new(Kind::Function) })
    }
    pub fn named(&mut self, name: &str) -> Result<()> {
        let id = self.token("mi", name, &[("texClass", f64::from(OP).into())]);
        self.function(id)
    }
}

/// Length of the number at the start, with braces around commas.
fn number(s: &str) -> usize {
    let b = s.as_bytes();
    let digits = |at: usize| b[at..].iter().take_while(|c| c.is_ascii_digit()).count();
    if b.first() == Some(&b'.') {
        let n = digits(1);
        return if n > 0 { n + 1 } else { 0 };
    }
    let mut n = digits(0);
    while n > 0 && s[n..].starts_with("{,}") && digits(n + 3) >= 3 {
        n += 6;
    }
    if n > 0 && b.get(n) == Some(&b'.') {
        n += 1;
        n += digits(n);
    }
    n
}
/// Put two pieces together. A command name never grows into the letters
/// that follow it.
pub(super) fn join(a: &str, b: &str) -> Result<String> {
    let letters = a.len() - a.bytes().rev().take_while(u8::is_ascii_alphabetic).count();
    let slashes = a[..letters].bytes().rev().take_while(|b| *b == b'\\').count();
    let gap = b.starts_with(|c: char| c.is_ascii_alphabetic()) && letters < a.len() && slashes % 2 == 1;
    if a.len() + b.len() >= LENGTH {
        return Err(Error::Limit("formula expansion"));
    }
    Ok(format!("{a}{}{b}", if gap { " " } else { "" }))
}
/// Fill the parameters of a definition.
pub(super) fn substitute(args: &[String], body: &str) -> Result<String> {
    let mut out = String::new();
    let mut text = String::new();
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                text.push(c);
                text.extend(chars.next())
            }
            '#' => match chars.next() {
                Some('#') => text.push('#'),
                Some(n @ '1'..='9') if (n as usize - 48) <= args.len() => {
                    out = join(&join(&out, &text)?, &args[n as usize - 49])?;
                    text.clear();
                }
                _ => return Err(bad("macro parameter")),
            },
            _ => text.push(c),
        }
    }
    join(&out, &text)
}
pub(super) fn owned(v: Option<&'static str>) -> Option<String> {
    v.map(str::to_owned)
}
