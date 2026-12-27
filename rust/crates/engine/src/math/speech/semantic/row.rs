//! Rows: fences first, then tables, punctuation, text, functions, relations
//! and at last operations.
use super::{COMMA, Id, Tree, UNKNOWN, part};
use std::collections::VecDeque;

impl<'a> Tree<'a> {
    pub fn row(&mut self, mut nodes: Vec<Id>) -> Id {
        nodes.retain(|n| !self.is(*n, "empty"));
        if nodes.is_empty() || self.fault {
            return self.empty();
        }
        let nodes = self.fences_in_row(nodes);
        let nodes = self.grids_in_row(nodes);
        let nodes = self.punctuation_in_row(nodes);
        let nodes = self.text_in_row(nodes);
        let nodes = self.functions_in_row(nodes);
        self.relations_in_row(nodes)
    }
    fn punctuation_in_row(&mut self, nodes: Vec<Id>) -> Vec<Id> {
        if nodes.len() <= 1 {
            return nodes;
        }
        let beside = |id: Id| matches!(self.nodes[id].kind, "punctuation" | "text" | "operator" | "relation");
        // Dots between signs are one more sign and part nothing.
        let parts = part(&nodes, |id| {
            if !self.punctuation(id) {
                return false;
            }
            if !self.has_role(id, "ellipsis") {
                return true;
            }
            let at = nodes.iter().position(|n| *n == id).unwrap_or(0);
            let before = at.checked_sub(1).map(|at| beside(nodes[at]));
            let after = nodes.get(at + 1).map(|n| beside(*n));
            !match (before, after) {
                (None, after) => after == Some(true),
                (Some(before), after) => before && after.unwrap_or(true),
            }
        });
        if parts.cuts.is_empty() {
            return nodes;
        }
        let mut signs = vec![];
        let mut list = vec![];
        let mut cuts = VecDeque::from(parts.cuts);
        let mut runs = parts.runs;
        let first = runs.pop_front().unwrap_or_default();
        if !first.is_empty() {
            list.push(self.row(first))
        }
        while !runs.is_empty() {
            let mut group = vec![];
            let run = loop {
                group.extend(cuts.pop_front());
                let run = runs.pop_front().unwrap_or_default();
                if cuts.is_empty() || !run.is_empty() {
                    break run;
                }
            };
            let group = self.ellipses(group);
            signs.extend(&group);
            list.extend(group);
            if !run.is_empty() {
                list.push(self.row(run))
            }
        }
        if list.len() == 1 && signs.len() == 1 { list } else { vec![self.punctuated(list, signs)] }
    }
    pub fn punctuated(&mut self, nodes: Vec<Id>, signs: Vec<Id>) -> Id {
        let all = |role: &str| signs.iter().all(|s| self.has_role(*s, role));
        let first = signs[0];
        let role = self.nodes[first].role;
        let own = |usual: &'a str| {
            let n = &self.nodes[first];
            if !n.children.is_empty() && n.embellished.is_none() { role } else { usual }
        };
        let role = if signs.len() == nodes.len() && role != UNKNOWN && all(role) {
            role
        } else if self.only_mark(&nodes, &signs, 0) {
            own("startpunct")
        } else if self.only_mark(&nodes, &signs, nodes.len() - 1) {
            own("endpunct")
        } else if all("dummy") {
            "text"
        } else if all("space") {
            "space"
        } else {
            "sequence"
        };
        let id = self.branch("punctuated", nodes, signs);
        self.role(id, role);
        id
    }
    /// Nodes that follow each other with nothing between them.
    pub fn in_line(&mut self, nodes: Vec<Id>) -> Id {
        let commas = (1..nodes.len()).map(|_| self.sign(COMMA)).collect::<Vec<_>>();
        for comma in &commas {
            self.role(*comma, "dummy")
        }
        self.punctuated(nodes, commas)
    }
    fn text_in_row(&mut self, nodes: Vec<Id>) -> Vec<Id> {
        if let [one] = nodes[..] {
            if self.is(one, "text") && self.has_role(one, UNKNOWN) {
                self.role(one, "annotation")
            }
            return nodes;
        }
        let parts = part(&nodes, |id| self.is(id, "text"));
        if parts.cuts.is_empty() {
            return nodes;
        }
        let (mut texts, mut runs) = (VecDeque::from(parts.cuts), parts.runs);
        let mut list = vec![];
        let mut before = runs.pop_front().unwrap_or_default();
        while let Some(mut now) = texts.pop_front() {
            let mut after = runs.pop_front().unwrap_or_default();
            let mut joined = vec![];
            while after.is_empty()
                && let Some(next) = texts.front().copied()
                && !self.has_role(now, "space")
                && !self.has_role(next, "space")
            {
                texts.pop_front();
                joined.push(now);
                now = next;
                after = runs.pop_front().unwrap_or_default()
            }
            let apart = if !joined.is_empty() {
                joined.push(now);
                now = self.in_line(joined);
                Some(true)
            } else {
                self.reads_apart(now)
            };
            if apart == Some(true) {
                if !before.is_empty() {
                    list.push(self.row(before))
                }
                list.push(now);
                before = after;
                continue;
            }
            if apart.is_none() {
                let (kind, role) = if texts.is_empty() && after.is_empty() {
                    ("identifier", "unit")
                } else if after.first().is_some_and(|n| self.is(*n, "fenced")) {
                    ("function", "prefix function")
                } else {
                    (self.nodes[now].kind, "text")
                };
                self.nodes[now].kind = kind;
                self.role(now, role)
            }
            before.push(now);
            before.extend(after)
        }
        if !before.is_empty() {
            list.push(self.row(before))
        }
        if list.len() > 1 { vec![self.in_line(list)] } else { list }
    }
    /// Whether a text stands apart from the formula, or nothing for words that
    /// mean nothing. One that is part of it takes the meaning of its letters.
    fn reads_apart(&mut self, id: Id) -> Option<bool> {
        if !self.has_role(id, UNKNOWN) {
            return Some(true);
        }
        let m = self.words.of(&self.nodes[id].text);
        if m.kind == "punctuation" {
            let n = &mut self.nodes[id];
            (n.role, n.font) = (m.role, m.font);
            return Some(true);
        }
        if m.kind != UNKNOWN {
            self.mean(id, m);
            self.note(id, "general", "text");
            return Some(false);
        }
        self.number_role(id);
        if !self.has_role(id, "othernumber") {
            self.nodes[id].kind = "number";
            return Some(false);
        }
        let said = self.nodes[id].text.clone();
        let letters = said
            .chars()
            .filter(|c| !super::text::space(*c))
            .all(|c| matches!(self.words.of(c.encode_utf8(&mut [0; 4])).kind, "number" | "identifier"));
        self.role(id, if letters { UNKNOWN } else { "annotation" });
        (!letters).then_some(true)
    }
    fn relations_in_row(&mut self, nodes: Vec<Id>) -> Id {
        let parts = part(&nodes, |id| self.relation(id));
        let Some(first) = parts.cuts.first().copied() else { return self.operations_in_row(nodes) };
        if let [one] = nodes[..] {
            return one;
        }
        let kids = parts.runs.into_iter().map(|run| self.operations_in_row(run)).collect();
        let role = self.nodes[first].role;
        if parts.cuts.iter().any(|c| !self.same(*c, first)) {
            let one = parts.cuts.iter().all(|c| self.has_role(*c, role));
            let id = self.branch("multirel", kids, parts.cuts);
            if one {
                self.role(id, role)
            }
            return id;
        }
        let said = self.nodes[self.inner(first)].text.clone();
        let id = self.branch_of("relseq", kids, parts.cuts, said);
        self.role(id, role);
        id
    }
}
