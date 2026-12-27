//! The tree as the rules see it: the kind of a node, its text, then
//! `content` and `children`. Nodes are numbered in the order of the document.
use super::semantic::{Id, Node, Tree};
use std::borrow::Cow;

pub(super) type At = usize;

pub(super) struct Item {
    /// Name of the element, and nothing for its text.
    pub name: &'static str,
    pub parent: Option<At>,
    pub kids: Vec<At>,
    /// Number of the first node after this one and all inside it.
    pub end: At,
    /// Place among its siblings.
    pub place: usize,
    node: Option<Id>,
    /// What the rules were told when they came to this node.
    pub grammar: String,
}

pub(super) struct Xml<'a> {
    pub items: Vec<Item>,
    tree: Tree<'a>,
}

impl<'a> Xml<'a> {
    pub fn new(tree: Tree<'a>, root: Id) -> Self {
        let mut xml = Self { items: vec![], tree };
        let top = xml.item("stree", None, None);
        xml.write(root, top);
        xml.items[top].end = xml.items.len();
        xml
    }
    fn item(&mut self, name: &'static str, parent: Option<At>, node: Option<Id>) -> At {
        let at = self.items.len();
        let place = parent.map_or(0, |p| {
            self.items[p].kids.push(at);
            self.items[p].kids.len() - 1
        });
        self.items.push(Item { name, parent, kids: vec![], end: at + 1, place, node, grammar: String::new() });
        at
    }
    fn write(&mut self, id: Id, parent: At) {
        let node = &self.tree.nodes[id];
        let at = self.item(node.kind, Some(parent), Some(id));
        if !self.tree.nodes[id].text.is_empty() {
            self.item("", Some(at), Some(id));
        }
        for (name, list) in
            [("content", self.tree.nodes[id].content.clone()), ("children", self.tree.nodes[id].children.clone())]
        {
            if list.is_empty() {
                continue;
            }
            let group = self.item(name, Some(at), None);
            for id in list {
                self.write(id, group)
            }
            self.items[group].end = self.items.len()
        }
        self.items[at].end = self.items.len()
    }
    /// A letter apart from its word, as a node that stands alone.
    pub fn letter(&mut self, letter: char, number: bool) -> At {
        let id = self.tree.leaf(letter.to_string().into(), Some("unknown"));
        self.tree.identifier(id, Some("unknown"), false);
        let node = &mut self.tree.nodes[id];
        if !number {
            (node.kind, node.font) = ("identifier", "unknown")
        } else if letter.is_ascii_alphanumeric() || letter == '_' {
            node.kind = "number"
        }
        let at = self.items.len();
        self.item(self.tree.nodes[id].kind, None, Some(id));
        self.item("", Some(at), Some(id));
        self.items[at].end = at + 2;
        at
    }
    fn node(&self, at: At) -> Option<&Node<'a>> {
        self.items[at].node.map(|id| &self.tree.nodes[id])
    }
    pub fn is_text(&self, at: At) -> bool {
        self.items[at].name.is_empty()
    }
    pub fn attribute(&self, at: At, name: &str) -> Option<Cow<'_, str>> {
        if self.is_text(at) {
            return None;
        }
        if name == "grammar" {
            return Some(&self.items[at].grammar).filter(|g| !g.is_empty()).map(|g| g.as_str().into());
        }
        let node = self.node(at)?;
        match name {
            "role" => Some(node.role.into()),
            "font" => Some(node.font).filter(|f| *f != "unknown").map(Cow::Borrowed),
            "embellished" => node.embellished.map(Cow::Borrowed),
            "id" => self.items[at].node.map(|id| id.to_string().into()),
            "annotation" => {
                // The original also notes the depth of every node.
                let all =
                    node.notes.iter().flat_map(|(domain, list)| list.iter().map(move |n| format!("{domain}:{n};")));
                Some(Cow::Owned(all.collect::<String>() + "depth"))
            }
            _ => node.outer.iter().find(|(n, _)| *n == name).map(|(_, v)| (*v).into()),
        }
    }
    /// All the text inside a node.
    pub fn text(&self, at: At) -> Cow<'_, str> {
        let mut texts = (at..self.items[at].end).filter(|a| self.is_text(*a)).filter_map(|a| self.node(a));
        let first = texts.next().map_or("", |n| &n.text);
        match texts.next() {
            None => first.into(),
            Some(second) => {
                let rest: String = texts.map(|n| &*n.text).collect();
                Cow::Owned(format!("{first}{}{rest}", second.text))
            }
        }
    }
    /// Elements inside `children` of a node, or inside `content`.
    pub fn group(&self, at: At, name: &str) -> &[At] {
        let group = self.items[at].kids.iter().find(|k| self.items[**k].name == name);
        group.map_or(&[], |g| &self.items[*g].kids)
    }
}
