//! A vertical bar, which opens, closes or divides.
use super::{commands::number, items::Kind, parser::P};
use crate::Result;

impl P<'_> {
    pub fn bar(&mut self, single: bool) -> Result<()> {
        let mut c = if single { "|" } else { "∥" };
        let Kind::Braket(b) = &self.top().kind else { return self.plain_bar(c) };
        if b.count >= b.most {
            return self.plain_bar(c);
        }
        let stretchy = b.stretchy;
        if single && self.eat('|') {
            c = "∥"
        }
        if !stretchy {
            let n = self.token("mo", c, &[("stretchy", false.into())]);
            self.st.tree.nodes[n].mark.stretch = false;
            return self.push_node(n);
        }
        let edge = |p: &mut Self, class: i8| p.make("TeXAtom", &[], &[("texClass", number(class))]);
        let before = edge(self, super::tree::CLOSE);
        self.push_node(before)?;
        if let Kind::Braket(b) = &mut self.top().kind {
            b.count += 1
        }
        let n = self.token("mo", c, &[("stretchy", true.into())]);
        self.push_node(n)?;
        let after = edge(self, super::tree::OPEN);
        self.push_node(after)
    }
    fn plain_bar(&mut self, c: &str) -> Result<()> {
        let n = self.token("mo", c, &[("texClass", number(super::tree::ORD)), ("stretchy", false.into())]);
        self.push_node(n)
    }
}
