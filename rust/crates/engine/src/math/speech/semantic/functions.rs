//! Functions, sums and integrals with what they apply to.
use super::{APPLICATION, Cut, Id, Tree, cut};
use std::collections::VecDeque;

#[derive(Clone, Copy)]
enum Head {
    Integral,
    Sum,
    Prefix,
    Simple,
}
struct Integral {
    inside: Vec<Id>,
    variable: Option<Id>,
    rest: Vec<Id>,
}

impl<'a> Tree<'a> {
    pub fn functions_in_row(&mut self, nodes: Vec<Id>) -> Vec<Id> {
        let mut rest = VecDeque::from(nodes);
        let mut heads = vec![];
        while let Some(first) = rest.pop_front() {
            let head = self.head(first, &mut rest);
            heads.push((first, head))
        }
        let mut list = vec![];
        for (id, head) in heads.into_iter().rev() {
            match head {
                None => list.insert(0, id),
                Some(head) => list = self.applied(id, list, head),
            }
        }
        list
    }
    fn head(&mut self, id: Id, rest: &mut VecDeque<Id>) -> Option<Head> {
        if matches!(self.nodes[id].kind, "appl" | "bigop" | "integral") {
            return None;
        }
        if rest.front().is_some_and(|n| self.nodes[*n].text == APPLICATION) {
            rest.pop_front();
            let role = match self.nodes[id].role {
                role @ ("prefix function" | "limit function") => role,
                _ => "simple function",
            };
            self.function_role(id, role);
            return Some(Head::Prefix);
        }
        match self.nodes[id].role {
            "integral" => Some(Head::Integral),
            "sum" => Some(Head::Sum),
            "prefix function" | "limit function" | "simple function" | "composed function" => Some(Head::Prefix),
            _ => self.function_head(id).then_some(Head::Simple),
        }
    }
    fn function_role(&mut self, id: Id, role: &'a str) {
        let mut next = Some(id);
        while let Some(id) = next.filter(|id| !self.is(*id, "infixop")) {
            if !matches!(self.nodes[id].role, "subsup" | "underover") {
                self.role(id, role)
            }
            next = self.kids(id).first().copied()
        }
    }
    fn applied(&mut self, head: Id, mut rest: Vec<Id>, kind: Head) -> Vec<Id> {
        let with = |first: Id, mut rest: Vec<Id>| {
            rest.insert(0, first);
            rest
        };
        match kind {
            Head::Integral => {
                let found = self.integral(rest);
                if found.variable.is_none() && found.inside.is_empty() {
                    return with(head, found.rest);
                }
                let inside = self.row(found.inside);
                let variable = match found.variable {
                    Some(variable) => variable,
                    None => self.empty(),
                };
                let id = self.functional("integral", vec![head, inside, variable], vec![], "largeop");
                self.variable_in_fraction(id);
                with(id, found.rest)
            }
            Head::Prefix => {
                if let Some(first) = rest.first().copied().filter(|n| self.is(*n, "fenced")) {
                    if !self.neutral(first) {
                        self.role(first, "leftright")
                    }
                    rest[0] = self.function(head, first);
                    return rest;
                }
                let Cut { head: inside, at, tail } = cut(&rest, |n| self.ends_function(n));
                if inside.is_empty() {
                    let Some(at) = at.filter(|n| self.is(*n, "appl")) else { return with(head, rest) };
                    let id = self.function(head, at);
                    return with(id, tail);
                }
                let argument = self.row(inside);
                let id = self.function(head, argument);
                [vec![id], at.into_iter().collect(), tail].concat()
            }
            Head::Sum => {
                let Cut { head: inside, at, tail } = cut(&rest, |n| self.ends_sum(n));
                if inside.is_empty() {
                    return with(head, rest);
                }
                let argument = self.row(inside);
                let id = self.functional("bigop", vec![head, argument], vec![], "largeop");
                [vec![id], at.into_iter().collect(), tail].concat()
            }
            Head::Simple => {
                let first = rest.first().copied();
                if let Some(first) =
                    first.filter(|n| self.is(*n, "fenced") && !self.neutral(*n) && self.function_scope(*n))
                {
                    self.role(first, "leftright");
                    self.function_role(head, "simple function");
                    rest[0] = self.function(head, first);
                    return rest;
                }
                with(head, rest)
            }
        }
    }
    fn integral(&mut self, mut nodes: Vec<Id>) -> Integral {
        let mut inside = vec![];
        while !nodes.is_empty() {
            if self.implicit(nodes[0]) {
                let kids = self.kids(nodes[0]).to_vec();
                nodes.splice(..1, kids);
            }
            let Some(first) = nodes.first().copied() else { break };
            if self.ends_all(first) {
                let mut again = self.integral(inside);
                again.rest.extend(nodes);
                return Integral { variable: None, ..again };
            }
            if self.one_differential(first) {
                self.role(first, "integral");
                return Integral { inside, variable: Some(first), rest: nodes.split_off(1) };
            }
            if let Some(second) = nodes.get(1).copied().filter(|n| self.differential(first, *n)) {
                let id = self.prefixed(second, vec![first]);
                self.role(id, "integral");
                return Integral { inside, variable: Some(id), rest: nodes.split_off(2) };
            }
            inside.push(nodes.remove(0))
        }
        let Cut { head, at, tail } = cut(&inside, |n| self.ends_sum(n));
        Integral { inside: head, variable: None, rest: [at.into_iter().collect(), tail].concat() }
    }
    fn function(&mut self, head: Id, argument: Id) -> Id {
        let sign = self.sign(APPLICATION);
        self.nodes[sign].kind = "punctuation";
        self.role(sign, "application");
        self.functional("appl", vec![head, argument], vec![sign], "function")
    }
    fn functional(&mut self, kind: &'static str, kids: Vec<Id>, mut content: Vec<Id>, center: &str) -> Id {
        content.extend(self.center(kids[0], center));
        let role = self.nodes[kids[0]].role;
        let id = self.branch(kind, kids, content);
        self.role(id, role);
        id
    }
    /// The sign that names the function, under its scripts.
    fn center(&self, id: Id, kind: &str) -> Option<Id> {
        if self.is(id, kind) || kind == "function" && self.simple_function(id) {
            return Some(id);
        }
        self.kids(id).iter().find_map(|c| self.center(*c, kind))
    }
    /// A differential above the rule of a fraction.
    fn variable_in_fraction(&mut self, id: Id) {
        let [_, inside, variable] = self.kids(id)[..] else { return };
        if !self.is(variable, "empty") || !self.is(inside, "fraction") {
            return;
        }
        let above = self.kids(inside)[0];
        if self.one_differential(above) {
            return self.role(above, "integral");
        }
        if !self.implicit(above) {
            return;
        }
        let count = self.kids(above).len();
        if count < 2 {
            return;
        }
        let (first, second) = (self.kids(above)[count - 2], self.kids(above)[count - 1]);
        if self.one_differential(second) {
            return self.role(second, "integral");
        }
        if self.differential(first, second) {
            let id = self.prefixed(second, vec![first]);
            self.role(id, "integral");
            if count == 2 {
                self.nodes[inside].children[0] = id
            } else {
                let n = &mut self.nodes[above];
                n.children.pop();
                n.content.pop();
                n.children[count - 2] = id
            }
        }
    }
}
