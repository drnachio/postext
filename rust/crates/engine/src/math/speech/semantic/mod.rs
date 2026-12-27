//! Semantic tree of a formula: which signs are operators, fences, functions
//! or units, and how they nest. The rules of each language read this tree and
//! not the MathML. The steps and their order are those of Speech Rule Engine.
mod fences;
mod functions;
mod heuristics;
mod operations;
mod pred;
mod proof;
mod read;
mod row;
mod scripts;
mod tables;

use super::meaning::{Meaning, Meanings, UNKNOWN};
use super::text;
use roxmltree::Node as Mml;
use std::borrow::Cow;
use std::collections::HashMap;

pub(super) const APPLICATION: &str = "\u{2061}";
pub(super) const TIMES: &str = "\u{2062}";
pub(super) const COMMA: &str = "\u{2063}";
pub(super) const PLUS: &str = "\u{2064}";

/// Taller trees are named by their TeX.
const TALLEST: usize = 700;

pub(super) type Id = usize;

/// What says of a node its rule or its place in the formula.
pub(super) type Notes<'a> = Vec<(&'static str, Vec<&'a str>)>;

#[derive(Clone, Debug)]
pub(super) struct Node<'a> {
    pub kind: &'static str,
    pub role: &'a str,
    pub font: &'a str,
    /// Kind of the sign at the centre of a sign with scripts.
    pub embellished: Option<&'static str>,
    pub children: Vec<Id>,
    pub content: Vec<Id>,
    pub text: Cow<'a, str>,
    pub source: Option<Mml<'a, 'a>>,
    pub notes: Notes<'a>,
    pub outer: Vec<(&'a str, &'a str)>,
    /// Links and labels keep a product apart from the one around it.
    pub whole: bool,
}

pub(super) struct Tree<'a> {
    pub nodes: Vec<Node<'a>>,
    pub words: &'a Meanings,
    /// ClearSpeak looks for functions where MathSpeak reads letters.
    pub clear: bool,
    /// The letters and signs of the formula, in the order they are read.
    leaves: Vec<(String, Id)>,
    depth: usize,
    defaults: HashMap<String, Meaning<'a>>,
    /// The original gives up on this formula.
    pub fault: bool,
}

impl<'a> Tree<'a> {
    /// The tree of a formula and its root.
    pub fn read(math: Mml<'a, 'a>, words: &'a Meanings, clear: bool) -> (Self, Id) {
        let mut tree =
            Self { nodes: vec![], words, clear, leaves: vec![], depth: 0, defaults: read::number_sets(), fault: false };
        let mut root = tree.parse(math);
        // A letter that is a function once is that function in the whole formula.
        if let Some(defaults) = tree.settled() {
            tree = Self { nodes: vec![], words, clear, leaves: vec![], depth: 0, defaults, fault: false };
            root = tree.parse(math);
        }
        tree.fault |= tree.deep(root);
        if tree.fault {
            return (tree, root);
        }
        tree.units(root);
        if clear {
            tree.annotate(root, "clearspeak", |t, n| if t.simple_expression(n) { "simple" } else { "" });
            tree.annotate(root, "clearspeak", |t, n| if t.unit_expression(n) { "unit" } else { "" });
        }
        (tree, root)
    }
    /// Functions one inside another nest without a limit in the source.
    fn deep(&self, root: Id) -> bool {
        let mut open = vec![(root, 0)];
        while let Some((id, depth)) = open.pop() {
            if depth > TALLEST {
                return true;
            }
            let n = &self.nodes[id];
            open.extend(n.children.iter().chain(&n.content).map(|c| (*c, depth + 1)))
        }
        false
    }
    fn units(&mut self, id: Id) {
        if self.unit_product(id) {
            self.nodes[id].role = "unit"
        }
        for at in 0..self.nodes[id].children.len() {
            self.units(self.nodes[id].children[at])
        }
        for at in 0..self.nodes[id].content.len() {
            self.units(self.nodes[id].content[at])
        }
    }
    fn annotate(&mut self, id: Id, domain: &'static str, says: fn(&Self, Id) -> &'static str) {
        for at in 0..self.nodes[id].children.len() {
            self.annotate(self.nodes[id].children[at], domain, says)
        }
        for at in 0..self.nodes[id].content.len() {
            self.annotate(self.nodes[id].content[at], domain, says)
        }
        let note = says(self, id);
        self.note(id, domain, note)
    }
    /// Meanings of the letters that had several, when that settles any.
    fn settled(&self) -> Option<HashMap<String, Meaning<'a>>> {
        let mut order: Vec<String> = vec![];
        let mut met: HashMap<String, Vec<Meaning<'a>>> = HashMap::new();
        for (key, id) in &self.leaves {
            let n = &self.nodes[*id];
            let list = met.entry(key.clone()).or_default();
            if list.is_empty() {
                order.push(key.clone())
            }
            list.push(Meaning { kind: n.kind, role: n.role, font: n.font })
        }
        let single = |met: &HashMap<String, Vec<Meaning<'a>>>| {
            let mut out = HashMap::new();
            for key in &order {
                if let [one] = met[key][..] {
                    out.insert(read::key(key, one.font), one);
                }
            }
            out
        };
        let before = single(&met).len();
        for list in met.values_mut().filter(|l| l.len() > 1) {
            let rank = |a: &Meaning, b: &Meaning| {
                if a.kind != "identifier" || b.kind != "identifier" {
                    0
                } else if a.role == "simple function" {
                    1
                } else if b.role == "simple function" {
                    -1
                } else {
                    0
                }
            };
            super::order::sort(list, |a, b| f64::from(rank(a, b)));
            let mut kept = vec![];
            while let Some(last) = list.pop() {
                kept.push(last);
                if list.last().is_none_or(|next| rank(next, &last) != 0) {
                    break;
                }
            }
            *list = kept
        }
        let after = single(&met);
        (after.len() != before).then_some(after)
    }
    pub fn note(&mut self, id: Id, domain: &'static str, note: &'a str) {
        if note.is_empty() {
            return;
        }
        let notes = &mut self.nodes[id].notes;
        match notes.iter_mut().find(|n| n.0 == domain) {
            Some((_, list)) if !list.contains(&note) => list.push(note),
            Some((_, list)) => *list = vec![note],
            None => notes.push((domain, vec![note])),
        }
    }
    pub fn noted(&self, id: Id, domain: &str, note: &str) -> bool {
        self.nodes[id].notes.iter().any(|(d, list)| *d == domain && list.contains(&note))
    }
    /// A node that should be there and is not, which ends the reading.
    pub fn missing(&mut self) -> Id {
        self.fault = true;
        self.empty()
    }
    pub fn kids(&self, id: Id) -> &[Id] {
        &self.nodes[id].children
    }
    pub fn role(&mut self, id: Id, role: &'a str) {
        self.nodes[id].role = role
    }
    pub fn new_node(&mut self) -> Id {
        self.nodes.push(Node {
            kind: UNKNOWN,
            role: UNKNOWN,
            font: UNKNOWN,
            embellished: None,
            children: vec![],
            content: vec![],
            text: Cow::Borrowed(""),
            source: None,
            notes: vec![],
            outer: vec![],
            whole: false,
        });
        self.nodes.len() - 1
    }
    pub fn empty(&mut self) -> Id {
        let id = self.new_node();
        self.nodes[id].kind = "empty";
        id
    }
    pub fn of_source(&mut self, source: Mml<'a, 'a>) -> Id {
        let id = self.new_node();
        self.nodes[id].source = Some(source);
        id
    }
    pub fn sign(&mut self, text: impl Into<Cow<'a, str>>) -> Id {
        let id = self.new_node();
        self.fill(id, text.into(), false);
        id
    }
    pub fn leaf(&mut self, text: Cow<'a, str>, font: Option<&'a str>) -> Id {
        if text.is_empty() {
            return self.empty();
        }
        let id = self.sign(text);
        if let Some(font) = font {
            self.nodes[id].font = font
        }
        let key = |n: &Node| read::key(&n.text, n.font);
        if let Some(m) = self.defaults.get(&key(&self.nodes[id])).copied() {
            self.mean(id, m)
        }
        self.leaves.push((key(&self.nodes[id]), id));
        id
    }
    pub fn mean(&mut self, id: Id, m: Meaning<'a>) {
        let n = &mut self.nodes[id];
        (n.kind, n.role, n.font) = (m.kind, m.role, m.font)
    }
    /// Give a node its text and what that text usually is.
    pub fn fill(&mut self, id: Id, content: Cow<'a, str>, words: bool) {
        let cut = if words { text::trim_ascii(&content) } else { text::trim(&content) };
        let content = if cut.is_empty() || cut.len() == content.len() { content } else { Cow::Owned(cut.to_owned()) };
        if self.nodes[id].text == content {
            return;
        }
        let m = self.words.of(&text::plain_spaces(&content));
        self.nodes[id].text = content;
        self.mean(id, m)
    }
    pub fn branch(&mut self, kind: &'static str, children: Vec<Id>, content: Vec<Id>) -> Id {
        let id = self.new_node();
        let n = &mut self.nodes[id];
        (n.kind, n.children, n.content) = (kind, children, content);
        id
    }
    pub fn branch_of(&mut self, kind: &'static str, children: Vec<Id>, content: Vec<Id>, text: Cow<'a, str>) -> Id {
        let id = self.branch(kind, children, content);
        if !text.is_empty() {
            self.fill(id, text, false);
            self.nodes[id].kind = kind
        }
        id
    }
    /// The sign that carries scripts.
    pub fn inner(&self, mut id: Id) -> Id {
        while self.nodes[id].embellished.is_some() {
            let Some(first) = self.nodes[id].children.first() else { break };
            id = *first
        }
        id
    }
    /// Same signs in the same places.
    pub fn same(&self, a: Id, b: Id) -> bool {
        let (x, y) = (&self.nodes[a], &self.nodes[b]);
        let all = |p: &[Id], q: &[Id]| p.len() == q.len() && p.iter().zip(q).all(|(p, q)| self.same(*p, *q));
        x.kind == y.kind
            && x.role == y.role
            && x.text == y.text
            && all(&x.children, &y.children)
            && all(&x.content, &y.content)
    }
}

/// A list cut where a test says so.
pub(super) struct Parts {
    pub cuts: Vec<Id>,
    pub runs: std::collections::VecDeque<Vec<Id>>,
}
pub(super) fn part(nodes: &[Id], mut test: impl FnMut(Id) -> bool) -> Parts {
    let mut parts = Parts { cuts: vec![], runs: [vec![]].into() };
    for &id in nodes {
        if test(id) {
            parts.cuts.push(id);
            parts.runs.push_back(vec![])
        } else if let Some(run) = parts.runs.back_mut() {
            run.push(id)
        }
    }
    parts
}
/// The part before the first node of a kind, that node and the rest.
pub(super) struct Cut {
    pub head: Vec<Id>,
    pub at: Option<Id>,
    pub tail: Vec<Id>,
}
pub(super) fn cut(nodes: &[Id], test: impl Fn(Id) -> bool) -> Cut {
    match nodes.iter().position(|n| test(*n)) {
        Some(at) => Cut { head: nodes[..at].to_vec(), at: Some(nodes[at]), tail: nodes[at + 1..].to_vec() },
        None => Cut { head: nodes.to_vec(), at: None, tail: vec![] },
    }
}
/// The same from the end: the last node of a kind.
pub(super) fn cut_last(nodes: &[Id], test: impl Fn(Id) -> bool) -> Cut {
    match nodes.iter().rposition(|n| test(*n)) {
        Some(at) => Cut { head: nodes[..at].to_vec(), at: Some(nodes[at]), tail: nodes[at + 1..].to_vec() },
        None => Cut { head: vec![], at: None, tail: nodes.to_vec() },
    }
}
