//! What waits on the stack: open groups, scripts without their argument
//! and commands that act on the atom after them.
use super::{
    classes::only,
    data,
    parser::{Env, P, bad},
    tables::Array,
    tree::{BIN, CLOSE, INNER, Id, NONE, OPEN, ORD, REL, Tree, Val},
};
use crate::Result;

type Attrs = Vec<(&'static str, Val)>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mode {
    Plain,
    Empheq,
    Cases,
}
#[derive(Clone, Debug)]
pub(super) struct Opening {
    pub name: String,
    /// The end of the environment has work of its own.
    pub end: bool,
    pub mode: Mode,
    pub left: Option<String>,
    pub right: Option<String>,
    pub spread: String,
}
#[derive(Clone, Debug, Default)]
pub(super) struct Over {
    pub numerator: Option<Id>,
    pub thickness: Option<Val>,
    pub open: Option<String>,
    pub close: Option<String>,
}
#[derive(Clone, Debug)]
pub(super) struct Bars {
    pub most: usize,
    pub count: usize,
    pub open: &'static str,
    pub close: &'static str,
    pub stretchy: bool,
    pub single: bool,
}
#[derive(Debug)]
pub(super) enum Kind {
    Start,
    Stop,
    Open,
    Close,
    Prime,
    Script { at: usize, primes: Option<Id>, moves: Option<bool> },
    Over(Box<Over>),
    Left(String),
    Middle(String, Option<String>),
    Right(String, Option<String>),
    Begin(Box<Opening>),
    BeginUser(String),
    End(String),
    Style(Attrs),
    Raise(String, String),
    Shift(Id, Id),
    Entry,
    Row(bool),
    Mml,
    Function,
    Not,
    Nonscript,
    Dots(Id, Id),
    Array(Box<Array>),
    Equation,
    Braket(Bars),
    Proof(Box<super::proofs::Proof>),
}
impl Kind {
    pub fn open(&self) -> bool {
        matches!(
            self,
            Self::Start
                | Self::Open
                | Self::Left(_)
                | Self::Begin(_)
                | Self::BeginUser(_)
                | Self::Array(_)
                | Self::Equation
                | Self::Braket(_)
        )
    }
    fn close(&self) -> bool {
        matches!(
            self,
            Self::Stop
                | Self::Close
                | Self::Over(_)
                | Self::Middle(..)
                | Self::Right(..)
                | Self::End(_)
                | Self::Entry
                | Self::Row(_)
        )
    }
}
#[derive(Debug)]
pub(super) struct Elem {
    pub kind: Kind,
    pub nodes: Vec<Id>,
    pub env: Env,
}
impl Elem {
    pub fn new(kind: Kind) -> Self {
        Self { kind, nodes: vec![], env: Env::default() }
    }
    pub fn node(id: Id) -> Self {
        Self { nodes: vec![id], ..Self::new(Kind::Mml) }
    }
    pub fn end(name: &str) -> Self {
        Self::new(Kind::End(name.to_owned()))
    }
    pub fn row(&self, tree: &mut Tree, inferred: bool) -> Id {
        match self.nodes.as_slice() {
            [one] => *one,
            many => tree.node(if inferred { "inferredMrow" } else { "mrow" }, many),
        }
    }
}
/// What to do with an item that reaches the top of the stack.
#[allow(clippy::large_enum_variant)]
pub(super) enum Check {
    /// It goes on top.
    Keep(Elem),
    /// The top took it.
    Stop,
    /// The top goes back with a fresh environment.
    Again,
    /// These take the place of the top.
    Replace(Vec<Elem>),
}
use Check::{Keep, Replace, Stop};

fn delim(text: &str, class: i8) -> (String, [(&'static str, Val); 4]) {
    let class = f64::from(class).into();
    let on = || Val::Flag(true);
    (text.into(), [("fence", on()), ("stretchy", on()), ("symmetric", on()), ("texClass", class)])
}

impl P<'_> {
    /// A group between two delimiters that grow with it.
    pub fn fenced(&mut self, open: &str, body: Id, close: &str, color: Option<&str>) -> Id {
        let row = self.make("mrow", &[], &[("texClass", f64::from(INNER).into())]);
        let t = &mut self.st.tree;
        t.nodes[row].mark.fenced = true;
        for (text, class) in [(open, OPEN), (close, CLOSE)] {
            let (text, attrs) = delim(text, class);
            let mo = t.token("mo", text);
            for (k, v) in attrs {
                t.assign(mo, k, v)
            }
            if class == CLOSE
                && let Some(c) = color
            {
                t.attr(mo, "mathcolor", c.to_owned())
            }
            t.append(row, mo);
            if class == OPEN {
                t.append(row, body)
            }
        }
        row
    }
    /// A group between delimiters with one size for display and another
    /// for text.
    pub fn fixed_fence(&mut self, open: Option<&str>, body: Id, close: Option<&str>) -> Result<Id> {
        let row = self.make("mrow", &[], &[("texClass", f64::from(ORD).into())]);
        self.st.tree.nodes[row].mark.fenced = true;
        if let Some(s) = open.filter(|s| !s.is_empty()) {
            let d = self.palette(s, 'l')?;
            self.st.tree.append(row, d)
        }
        if self.st.tree.is(body, "mrow") {
            for k in self.st.tree.kids(body) {
                self.st.tree.append(row, k)
            }
        } else {
            self.st.tree.append(row, body)
        }
        if let Some(s) = close.filter(|s| !s.is_empty()) {
            let d = self.palette(s, 'r')?;
            self.st.tree.append(row, d)
        }
        Ok(row)
    }
    fn palette(&mut self, fence: &str, side: char) -> Result<Id> {
        let slash = if matches!(fence, "{" | "}") { "\\" } else { "" };
        let large = format!("{{\\bigg{side} {slash}{fence}}}");
        let small = format!("{{\\big{side} {slash}{fence}}}");
        self.with(format!("\\mathchoice{large}{small}{small}{small}"), Env::default())
    }

    fn plain(&mut self, top: &mut Elem, mut item: Elem) -> Result<Check> {
        let open = top.kind.open();
        match &mut item.kind {
            Kind::Over(over) if open => {
                over.numerator = Some(top.row(&mut self.st.tree, false));
                top.nodes.clear();
            }
            Kind::Row(true) if open => return Ok(Stop),
            Kind::Entry | Kind::Row(_) if open => return Err(bad("alignment outside a table")),
            Kind::End(_) => return Err(bad("extra end of an environment")),
            Kind::Close => return Err(bad("extra closing brace")),
            Kind::Right(..) => return Err(bad("right delimiter without a left one")),
            Kind::Middle(..) => return Err(bad("middle delimiter outside a group")),
            Kind::Stop if !matches!(top.kind, Kind::Start | Kind::Braket(_)) && open => {
                return Err(bad("group without an end"));
            }
            Kind::Mml => {
                top.nodes.extend(item.nodes.last());
                return Ok(Stop);
            }
            _ => {}
        }
        Ok(Keep(item))
    }
    pub fn check(&mut self, top: &mut Elem, mut item: Elem) -> Result<Check> {
        let bold = top.kind.open() && top.env.bold || !top.kind.open() && self.env().bold;
        let waits = matches!(item.kind, Kind::Open | Kind::Left(_));
        let node = matches!(item.kind, Kind::Mml).then(|| item.nodes.last().copied()).flatten();
        let mml = |id: Id| Elem::node(id);
        match &mut top.kind {
            Kind::Start if matches!(item.kind, Kind::Stop) => {
                let mut id = top.row(&mut self.st.tree, true);
                if !self.global.inner && top.env.display {
                    id = self.final_tag(id)?
                }
                Ok(Replace(vec![mml(id)]))
            }
            Kind::Open if matches!(item.kind, Kind::Close) => {
                let row = top.row(&mut self.st.tree, true);
                Ok(Replace(vec![mml(self.st.tree.node("TeXAtom", &[row]))]))
            }
            Kind::Prime => {
                let t = &mut self.st.tree;
                let (base, mark) = (top.nodes[0], top.nodes[1]);
                if !t.is(base, "msubsup") || t.kind(base) == "msup" {
                    let n = t.node("msup", &[base, mark]);
                    return Ok(Replace(vec![mml(n), item]));
                }
                t.set_kid(base, 2, Some(mark));
                Ok(Replace(vec![mml(base), item]))
            }
            Kind::Script { at, primes, moves } => {
                if waits {
                    return Ok(Keep(item));
                }
                let Some(mut script) = node else { return Err(bad("missing script")) };
                let base = top.nodes[0];
                let t = &mut self.st.tree;
                if let Some(p) = *primes {
                    if *at == 1 { t.set_kid(base, 2, Some(p)) } else { script = t.node("mrow", &[p, script]) }
                }
                t.set_kid(base, *at, Some(script));
                if moves.is_some() {
                    t.nodes[base].mark.moves = *moves
                }
                Ok(Replace(vec![mml(base)]))
            }
            Kind::Over(over) => {
                if matches!(item.kind, Kind::Over(_)) {
                    return Err(bad("two fractions in one group"));
                }
                if !item.kind.close() {
                    return self.plain(top, item);
                }
                let over = std::mem::take(&mut **over);
                let below = top.row(&mut self.st.tree, false);
                let mut n = self.st.tree.node("mfrac", &[over.numerator.unwrap_or(below), below]);
                if let Some(v) = over.thickness {
                    self.st.tree.attr(n, "linethickness", v)
                }
                if over.open.is_some() || over.close.is_some() {
                    self.st.tree.nodes[n].mark.delimited = true;
                    n = self.fixed_fence(over.open.as_deref(), n, over.close.as_deref())?
                }
                Ok(Replace(vec![mml(n), item]))
            }
            Kind::Left(open) => match &item.kind {
                Kind::Right(close, color) => {
                    let open = std::mem::take(open);
                    let body = top.row(&mut self.st.tree, true);
                    Ok(Replace(vec![mml(self.fenced(&open, body, close, color.as_deref()))]))
                }
                Kind::Middle(mark, color) => {
                    let edge =
                        |p: &mut Self, class: i8| p.make("TeXAtom", &[], &[("texClass", f64::from(class).into())]);
                    let before = edge(self, CLOSE);
                    let bar = self.st.tree.token("mo", mark.as_str());
                    self.st.tree.attr(bar, "stretchy", true);
                    self.st.tree.nodes[bar].mark.bold = bold;
                    if let Some(c) = color {
                        self.st.tree.attr(bar, "mathcolor", c.clone())
                    }
                    let after = edge(self, OPEN);
                    top.nodes.extend([before, bar, after]);
                    Ok(Check::Again)
                }
                _ => self.plain(top, item),
            },
            Kind::Begin(b) => {
                if let Kind::End(name) = &item.kind {
                    if *name != b.name {
                        return Err(bad("environment with another end"));
                    }
                    match b.mode {
                        Mode::Empheq => b.end = false,
                        Mode::Cases if b.end => {
                            b.end = false;
                            return Ok(Stop);
                        }
                        _ => {}
                    }
                    if b.end {
                        return Ok(Stop);
                    }
                    return Ok(Replace(vec![mml(top.row(&mut self.st.tree, true))]));
                }
                self.plain(top, item)
            }
            Kind::BeginUser(name) => match &item.kind {
                Kind::End(end) if end == name => Ok(Replace(vec![mml(top.row(&mut self.st.tree, true))])),
                Kind::End(_) => Err(bad("environment with another end")),
                _ => self.plain(top, item),
            },
            Kind::Equation if matches!(item.kind, Kind::End(_)) => {
                let mut id = top.row(&mut self.st.tree, true);
                let tag = self.tag()?;
                self.st.tags.end();
                if let Some(tag) = tag {
                    id = self.tagged(id, tag)
                }
                Ok(Replace(vec![mml(id), item]))
            }
            Kind::Style(styles) if item.kind.close() => {
                let styles = std::mem::take(styles);
                Ok(Replace(vec![mml(self.make("mstyle", &top.nodes, &styles)), item]))
            }
            Kind::Raise(up, down) => {
                if item.kind.close() {
                    return Err(bad("missing box"));
                }
                let Some(n) = node else { return self.plain(top, item) };
                let (up, down) = (Val::from(up.clone()), Val::from(down.clone()));
                let attrs = [("height", up.clone()), ("depth", down), ("voffset", up)];
                Ok(Replace(vec![mml(self.make("mpadded", &[n], &attrs))]))
            }
            Kind::Shift(left, right) => {
                if item.kind.close() {
                    return Err(bad("missing box"));
                }
                if node.is_none() {
                    return self.plain(top, item);
                }
                Ok(Replace(vec![mml(*left), item, mml(*right)]))
            }
            Kind::Function => {
                if item.kind.open() {
                    return Ok(Keep(item));
                }
                let Some(&name) = top.nodes.first() else { return self.plain(top, item) };
                if !matches!(item.kind, Kind::Function) && node.is_none_or(|n| self.no_operand(n)) {
                    return Ok(Replace(vec![mml(name), item]));
                }
                let apply = self.make("mo", &[], &[("texClass", f64::from(NONE).into())]);
                self.st.tree.nodes[apply].text = "\u{2061}".into();
                self.st.tree.nodes[apply].mark.bold = bold;
                Ok(Replace(vec![mml(name), mml(apply), item]))
            }
            Kind::Not => {
                if waits {
                    return Ok(Keep(item));
                }
                let t = &mut self.st.tree;
                if let Some(n) = node.filter(|n| matches!(t.kind(*n), "mo" | "mi" | "mtext"))
                    && only(&t.nodes[n].text).is_some()
                    && t.nodes[n].mark.moves != Some(true)
                {
                    match data::negated(&t.nodes[n].text) {
                        Some(s) => t.nodes[n].text = s.into(),
                        None => t.nodes[n].text.push('\u{338}'),
                    }
                    return Ok(Replace(vec![item]));
                }
                let slash = t.token("mtext", "⧸");
                let pad = self.make("mpadded", &[slash], &[("width", 0_f64.into())]);
                let atom = self.make("TeXAtom", &[pad], &[("texClass", f64::from(REL).into())]);
                Ok(Replace(vec![mml(atom), item]))
            }
            Kind::Nonscript => {
                if let Some(n) = node {
                    let t = &mut self.st.tree;
                    let inner = (t.kind(n) == "mstyle" && t.transparent(n))
                        .then(|| t.kid(n, 0).and_then(|r| t.kid(r, 0)))
                        .flatten();
                    if t.kind(inner.unwrap_or(n)) == "mspace" {
                        let n = if inner.is_some() { t.node("mrow", &[n]) } else { n };
                        t.nodes[n].mark.nonscript = true;
                        item.nodes = vec![n];
                    }
                }
                Ok(Replace(vec![item]))
            }
            Kind::Dots(low, mid) => {
                if waits {
                    return Ok(Keep(item));
                }
                let t = &self.st.tree;
                let joins = node.and_then(|n| t.core(n)).and_then(|c| t.class_of(c));
                let dots = if matches!(joins, Some(BIN | REL)) { *mid } else { *low };
                Ok(Replace(vec![mml(dots), item]))
            }
            Kind::Array(_) if item.kind.close() && !matches!(item.kind, Kind::Over(_)) => self.close_table(top, item),
            Kind::Proof(p) => self.check_proof(p, &top.nodes, item),
            Kind::Braket(bars) => {
                if matches!(item.kind, Kind::Close) {
                    return Ok(Replace(vec![mml(self.braket(top)?)]));
                }
                let single = bars.single;
                let Some(n) = node else { return self.plain(top, item) };
                top.nodes.push(n);
                if single { Ok(Replace(vec![mml(self.braket(top)?)])) } else { Ok(Stop) }
            }
            _ => self.plain(top, item),
        }
    }
    // Spaces, operators and closing delimiters are not an operand.
    fn no_operand(&self, n: Id) -> bool {
        let t = &self.st.tree;
        let space = |id: Id| t.kind(id) == "mspace";
        if space(n) || t.kind(n) == "mstyle" && t.kid(n, 0).and_then(|r| t.kid(r, 0)).is_some_and(space) {
            return true;
        }
        let class = t.core(n).and_then(|c| t.operator(c)).map(|o| o.0);
        matches!(class, Some(BIN | REL | CLOSE | super::tree::PUNCT))
    }
    fn braket(&mut self, top: &Elem) -> Result<Id> {
        let Kind::Braket(b) = &top.kind else { return Err(bad("bracket")) };
        let inner = top.row(&mut self.st.tree, true);
        if b.stretchy {
            return Ok(self.fenced(b.open, inner, b.close, None));
        }
        let mut side = |text: &str, class: i8| {
            let (text, mut attrs) = delim(text, class);
            attrs[1].1 = false.into();
            self.token("mo", text, &attrs)
        };
        let (open, close) = (side(b.open, OPEN), side(b.close, CLOSE));
        let row = self.make("mrow", &[open, inner, close], &[("texClass", f64::from(INNER).into())]);
        self.st.tree.nodes[row].mark.fenced = true;
        Ok(row)
    }
}
