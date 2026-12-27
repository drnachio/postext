//! The tree while a formula is read. Nodes refer to each other by index,
//! because later passes look at parents and at the previous atom.
use crate::{Error, Result};
use std::borrow::Cow;

pub(super) type Id = usize;
/// More nodes than any page of mathematics. Guards expansion and copies.
const NODES: usize = 16_384;
/// Levels a consumer may walk recursively.
const DEPTH: u16 = 180;

pub(super) const ORD: i8 = 0;
pub(super) const OP: i8 = 1;
pub(super) const BIN: i8 = 2;
pub(super) const REL: i8 = 3;
pub(super) const OPEN: i8 = 4;
pub(super) const CLOSE: i8 = 5;
pub(super) const PUNCT: i8 = 6;
pub(super) const INNER: i8 = 7;
pub(super) const NONE: i8 = -1;

/// An attribute keeps its type. A number never equals the same text when
/// inherited values are removed.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Val {
    Text(Cow<'static, str>),
    Number(f64),
    Flag(bool),
}
impl Val {
    pub fn on(&self) -> bool {
        match self {
            Self::Text(s) => !s.is_empty(),
            Self::Number(n) => *n != 0.,
            Self::Flag(b) => *b,
        }
    }
}
impl std::fmt::Display for Val {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(s) => f.write_str(s),
            Self::Number(n) => write!(f, "{n}"),
            Self::Flag(b) => write!(f, "{b}"),
        }
    }
}
impl From<&'static str> for Val {
    fn from(s: &'static str) -> Self {
        Self::Text(Cow::Borrowed(s))
    }
}
impl From<String> for Val {
    fn from(s: String) -> Self {
        Self::Text(Cow::Owned(s))
    }
}
impl From<f64> for Val {
    fn from(n: f64) -> Self {
        Self::Number(n)
    }
}
impl From<bool> for Val {
    fn from(b: bool) -> Self {
        Self::Flag(b)
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Mark {
    /// The class was given by a command and not by the operator table.
    pub class: bool,
    pub moves: Option<bool>,
    pub movable: Option<bool>,
    pub scripts_ok: bool,
    pub variant: bool,
    pub auto: Option<bool>,
    pub fenced: bool,
    pub stretch: bool,
    pub bold: bool,
    pub joined: bool,
    pub nonscript: bool,
    pub level: Option<f64>,
    pub prescript: bool,
    pub cramped: bool,
    pub ragged: bool,
    /// A sign set by an accent command, or one that acts as one.
    pub accent: bool,
    /// A raised sign in the place of a superscript.
    pub raised: bool,
    pub delimited: bool,
    pub left: bool,
    /// Attributes given one by one stay, also when they change nothing.
    pub keep: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Item {
    pub kind: &'static str,
    pub text: String,
    pub attrs: Vec<(&'static str, Val)>,
    pub inherited: Vec<(&'static str, Val)>,
    pub kids: Vec<Option<Id>>,
    pub parent: Option<Id>,
    pub class: Option<i8>,
    pub prev: Option<i8>,
    pub prev_level: f64,
    pub mark: Mark,
    /// The class before the neighbours change it.
    pub own: i8,
    depth: u16,
}

#[derive(Debug, Default)]
pub(super) struct Tree {
    pub nodes: Vec<Item>,
    pub proofs: super::proofs::Proofs,
    spent: usize,
    deep: bool,
}

/// Kinds with any number of children in one inferred row.
fn wraps(kind: &str) -> bool {
    matches!(kind, "TeXAtom" | "mstyle" | "mpadded" | "mphantom" | "mtd" | "menclose" | "msqrt" | "merror" | "math")
}
fn layout(kind: &str) -> bool {
    matches!(kind, "mstyle" | "mpadded" | "mphantom" | "math")
}
/// How many children an element takes. None for any number.
pub(super) fn arity(kind: &str) -> Option<usize> {
    match kind {
        "mfrac" | "mroot" | "msub" | "msup" | "munder" | "mover" => Some(2),
        "msubsup" | "munderover" => Some(3),
        "MathChoice" => Some(4),
        "mspace" | "none" | "mprescripts" => Some(0),
        "mmultiscripts" | "maction" | "mlabeledtr" => Some(1),
        _ => None,
    }
}
pub(super) fn is(kind: &str, class: &str) -> bool {
    kind == class
        || match class {
            "msubsup" => matches!(kind, "msub" | "msup" | "mmultiscripts"),
            "munderover" => matches!(kind, "munder" | "mover"),
            "mrow" => kind == "inferredMrow",
            "mtr" => kind == "mlabeledtr",
            _ => false,
        }
}
pub(super) fn token(kind: &str) -> bool {
    matches!(kind, "mi" | "mo" | "mn" | "mtext" | "ms" | "mspace")
}

impl Tree {
    pub fn check(&self) -> Result<()> {
        if self.deep || self.spent > NODES { Err(Error::Limit("formula complexity")) } else { Ok(()) }
    }
    fn blank(&mut self, kind: &'static str) -> Id {
        let class = match kind {
            "TeXAtom" | "mi" | "mn" | "mtext" | "ms" | "mphantom" | "msqrt" | "mroot" | "mtable" | "menclose"
            | "merror" => Some(ORD),
            "mspace" => Some(NONE),
            _ => None,
        };
        let mark = Mark { class: kind == "TeXAtom", ..Mark::default() };
        self.nodes.push(Item {
            kind,
            text: String::new(),
            attrs: vec![],
            inherited: vec![],
            kids: vec![],
            parent: None,
            class,
            prev: None,
            prev_level: 0.,
            mark,
            own: NONE,
            depth: 0,
        });
        self.nodes.len() - 1
    }
    pub fn node(&mut self, kind: &'static str, children: &[Id]) -> Id {
        self.spent += 1;
        let id = self.blank(kind);
        // Nothing reads the tree once a limit is passed. Stop growing it.
        if self.spent > NODES {
            return id;
        }
        if wraps(kind) {
            let row = self.blank("inferredMrow");
            self.nodes[row].parent = Some(id);
            self.nodes[id].kids.push(Some(row));
        }
        for c in children {
            self.append(id, *c)
        }
        id
    }
    pub fn token(&mut self, kind: &'static str, text: impl Into<String>) -> Id {
        let id = self.node(kind, &[]);
        self.nodes[id].text = text.into();
        id
    }
    pub fn kind(&self, id: Id) -> &'static str {
        self.nodes[id].kind
    }
    pub fn is(&self, id: Id, class: &str) -> bool {
        is(self.nodes[id].kind, class)
    }
    pub fn inferred(&self, id: Id) -> bool {
        self.nodes[id].kind == "inferredMrow"
    }
    pub fn kid(&self, id: Id, i: usize) -> Option<Id> {
        self.nodes[id].kids.get(i).copied().flatten()
    }
    pub fn kids(&self, id: Id) -> Vec<Id> {
        self.nodes[id].kids.iter().copied().flatten().collect()
    }
    fn deepen(&mut self, parent: Id, child: Id) {
        self.nodes[child].parent = Some(parent);
        let depth = self.nodes[child].depth + 1;
        if depth > self.nodes[parent].depth {
            self.nodes[parent].depth = depth;
            if let Some(up) = self.nodes[parent].parent
                && self.nodes[parent].kind == "inferredMrow"
            {
                self.nodes[up].depth = self.nodes[up].depth.max(depth + 1)
            }
            self.deep |= depth > DEPTH;
        }
    }
    pub fn append(&mut self, id: Id, child: Id) {
        if wraps(self.nodes[id].kind) {
            let row = self.nodes[id].kids[0].unwrap();
            return self.append(row, child);
        }
        if self.inferred(child) {
            let children = std::mem::take(&mut self.nodes[child].kids);
            if arity(self.nodes[id].kind).is_none() {
                for c in children.into_iter().flatten() {
                    self.append(id, c)
                }
                return;
            }
            let row = self.node("mrow", &[]);
            for c in children.into_iter().flatten() {
                self.append(row, c)
            }
            return self.append(id, row);
        }
        self.nodes[id].kids.push(Some(child));
        self.deepen(id, child);
    }
    pub fn set_kid(&mut self, id: Id, at: usize, child: Option<Id>) {
        let kids = &mut self.nodes[id].kids;
        if kids.len() <= at {
            kids.resize(at + 1, None)
        }
        kids[at] = child;
        if let Some(c) = child {
            self.deepen(id, c)
        }
    }
    pub fn replace(&mut self, new: Id, old: Id) {
        let Some(parent) = self.nodes[old].parent else { return };
        if let Some(slot) = self.nodes[parent].kids.iter_mut().find(|k| **k == Some(old)) {
            *slot = Some(new);
            self.nodes[old].parent = None;
            self.deepen(parent, new);
        }
    }
    pub fn copy(&mut self, id: Id) -> Id {
        self.spent += 1;
        let mut item = self.nodes[id].clone();
        let kids = std::mem::take(&mut item.kids);
        item.parent = None;
        let new = self.nodes.len();
        self.nodes.push(item);
        if self.spent > NODES {
            return new;
        }
        if !self.proofs.props.is_empty() {
            self.copy_proof(id, new)
        }
        for k in kids {
            let k = k.map(|k| {
                let c = self.copy(k);
                self.nodes[c].parent = Some(new);
                c
            });
            self.nodes[new].kids.push(k);
        }
        new
    }

    pub fn explicit(&self, id: Id, key: &str) -> Option<&Val> {
        self.nodes[id].attrs.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }
    pub fn inherited(&self, id: Id, key: &str) -> Option<&Val> {
        self.nodes[id].inherited.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }
    pub fn set(&self, id: Id, key: &str) -> bool {
        self.explicit(id, key).or_else(|| self.inherited(id, key)).is_some()
    }
    pub fn attr(&mut self, id: Id, key: &'static str, value: impl Into<Val>) {
        put(&mut self.nodes[id].attrs, key, value.into())
    }
    pub fn inherit(&mut self, id: Id, key: &'static str, value: Val) {
        put(&mut self.nodes[id].inherited, key, value)
    }
    /// A limit marker also reaches the attributes of the elements that
    /// have one.
    pub fn movable(&mut self, id: Id, on: bool) {
        self.nodes[id].mark.movable = Some(on);
        if matches!(self.kind(id), "mo" | "mstyle") {
            self.attr(id, "movablelimits", on)
        }
    }
    /// Assign an attribute or one of the settings only the reader knows.
    pub fn assign(&mut self, id: Id, key: &'static str, value: impl Into<Val>) {
        let value = value.into();
        let on = value.on();
        let mark = &mut self.nodes[id].mark;
        match key {
            "texClass" => {
                if let Val::Number(n) = value {
                    self.class(id, n as i8)
                }
            }
            "movablelimits" => self.movable(id, on),
            "movesupsub" => mark.moves = Some(on),
            "subsupOK" => mark.scripts_ok = on,
            "variantForm" => mark.variant = on,
            "autoOP" => mark.auto = Some(on),
            "useHeight" => mark.ragged = !on,
            _ => self.attr(id, key, value),
        }
    }
    pub fn class(&mut self, id: Id, class: i8) {
        self.nodes[id].class = Some(class);
        self.nodes[id].mark.class = true;
    }

    pub fn embellished(&self, id: Id) -> bool {
        self.core(id).is_some()
    }
    /// The operator an embellished element is built on.
    pub fn core(&self, id: Id) -> Option<Id> {
        match self.kind(id) {
            "mo" => Some(id),
            "mrow" | "inferredMrow" => self.core_index(id).and_then(|i| self.core(self.kid(id, i)?)),
            "mi" | "mn" | "mtext" | "ms" | "mspace" | "msqrt" | "mroot" | "menclose" | "mtable" | "mtr"
            | "mlabeledtr" | "merror" | "none" | "mprescripts" => None,
            _ => self.kid(id, 0).and_then(|k| self.core(k)),
        }
    }
    /// Place of the core among the children a reader sees, plus one. Zero
    /// for an element not built on an operator.
    pub fn core_at(&self, id: Id) -> u16 {
        if !self.embellished(id) {
            return 0;
        }
        let row = self.kid(id, 0).filter(|k| wraps(self.kind(id)) && self.inferred(*k));
        let at = match row {
            Some(row) => self.core_index(row),
            None if self.is(id, "mrow") => self.core_index(id),
            None => None,
        };
        at.unwrap_or(0) as u16 + 1
    }
    fn core_index(&self, id: Id) -> Option<usize> {
        let mut found = None;
        for (i, k) in self.nodes[id].kids.iter().enumerate() {
            let Some(k) = *k else { continue };
            if self.embellished(k) {
                if found.replace(i).is_some() {
                    return None;
                }
            } else if !self.spacelike(k) {
                return None;
            }
        }
        found
    }
    /// The core operator, or the element where the search ends.
    pub fn core_or_self(&self, id: Id) -> Id {
        match self.kind(id) {
            "mrow" | "inferredMrow" => match self.core_index(id).and_then(|i| self.kid(id, i)) {
                Some(k) => self.core_or_self(k),
                None => id,
            },
            k if layout(k)
                || matches!(k, "TeXAtom" | "mfrac" | "mtd" | "maction" | "MathChoice")
                || is(k, "msubsup")
                || is(k, "munderover") =>
            {
                self.kid(id, 0).map_or(id, |k| self.core_or_self(k))
            }
            _ => id,
        }
    }
    /// The direct child on the way to the core.
    pub fn core_child(&self, id: Id) -> Id {
        match self.kind(id) {
            "mrow" | "inferredMrow" => self.core_index(id).and_then(|i| self.kid(id, i)).unwrap_or(id),
            _ => self.kid(id, 0).unwrap_or(id),
        }
    }
    pub fn spacelike(&self, id: Id) -> bool {
        match self.kind(id) {
            "mspace" | "mtext" => true,
            "mrow" | "inferredMrow" => self.nodes[id].kids.iter().flatten().all(|k| self.spacelike(*k)),
            "maction" => self.kid(id, 0).is_none_or(|k| self.spacelike(k)),
            k if layout(k) => self.kid(id, 0).is_none_or(|k| self.spacelike(k)),
            _ => false,
        }
    }
    /// Elements that stand for their only child when neighbours look for
    /// a parent.
    pub fn transparent(&self, id: Id) -> bool {
        match self.kind(id) {
            "inferredMrow" | "MathChoice" => true,
            "TeXAtom" | "mstyle" => self.kid(id, 0).is_some_and(|r| self.nodes[r].kids.len() == 1),
            _ => false,
        }
    }
    pub fn parent(&self, id: Id) -> Option<Id> {
        let mut up = self.nodes[id].parent;
        while let Some(p) = up {
            if !self.transparent(p) {
                break;
            }
            up = self.nodes[p].parent;
        }
        up
    }
    /// The text of a leaf and of everything below.
    pub fn text(&self, id: Id) -> String {
        let mut out = self.nodes[id].text.clone();
        for k in self.nodes[id].kids.iter().flatten() {
            out.push_str(&self.text(*k))
        }
        out
    }
}
pub(super) fn put(list: &mut Vec<(&'static str, Val)>, key: &'static str, value: Val) {
    match list.iter_mut().find(|(k, _)| *k == key) {
        Some(slot) => slot.1 = value,
        None => list.push((key, value)),
    }
}
