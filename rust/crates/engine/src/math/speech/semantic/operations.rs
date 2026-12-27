//! Operations between relations: signs before and after, products, sums and
//! divisions, each with the reach it has.
use super::{Cut, Id, PLUS, TIMES, Tree, cut, part};
use std::collections::VecDeque;

impl<'a> Tree<'a> {
    pub fn operations_in_row(&mut self, nodes: Vec<Id>) -> Id {
        if nodes.is_empty() {
            return self.empty();
        }
        let mut nodes = self.explicit_mixed(nodes);
        if let [one] = nodes[..] {
            return one;
        }
        let count = nodes.iter().take_while(|n| self.operator(**n)).count();
        let mut before: Vec<Id> = nodes.drain(..count).collect();
        if nodes.is_empty() {
            let Some(last) = before.pop() else { return self.missing() };
            return self.prefixed(last, before);
        }
        if let [one] = nodes[..] {
            return self.prefixed(one, before);
        }
        let nodes = self.juxtaposed(nodes);
        let mut parts = cut(&nodes, |n| self.operator(n));
        let mut root = self.factor(before, &mut parts);
        // One operator after another, with the signs before each operand.
        loop {
            let Some(operator) = parts.at else {
                if self.unit_product(root) {
                    self.role(root, "unit")
                }
                return root;
            };
            let mut signs = vec![];
            let mut rest = parts.tail;
            loop {
                if rest.is_empty() {
                    signs.insert(0, operator);
                    if self.is(root, "infixop") {
                        let Some(last) = self.nodes[root].children.pop() else { return self.missing() };
                        let last = self.postfixed(last, signs);
                        self.nodes[root].children.push(last);
                        return root;
                    }
                    return self.postfixed(root, signs);
                }
                parts = cut(&rest, |n| self.operator(n));
                if !parts.head.is_empty() {
                    break;
                }
                signs.extend(parts.at);
                rest = std::mem::take(&mut parts.tail)
            }
            let operand = self.factor(signs, &mut parts);
            root = self.operand(root, operator, operand);
            if self.fault {
                return root;
            }
        }
    }
    fn factor(&mut self, before: Vec<Id>, parts: &mut Cut) -> Id {
        while let Some(at) = parts.at.filter(|at| self.has_role(*at, "postfix operator")) {
            if parts.tail.first().is_some_and(|next| !self.is(*next, "operator")) {
                self.role(at, "division");
                break;
            }
            let product = self.product_of(std::mem::take(&mut parts.head));
            parts.head = vec![self.postfixed(product, vec![at])];
            parts.at = if parts.tail.is_empty() { None } else { Some(parts.tail.remove(0)) }
        }
        let product = self.product_of(std::mem::take(&mut parts.head));
        self.prefixed(product, before)
    }
    fn operand(&mut self, root: Id, operator: Id, node: Id) -> Id {
        let role = self.nodes[operator].role;
        if !self.is(root, "infixop") {
            return self.infix(vec![root, node], operator);
        }
        if role == "division" {
            return if self.implicit(root) {
                self.infix(vec![root, node], operator)
            } else {
                self.last_operand(root, operator, node)
            };
        }
        if self.has_role(root, "division") {
            return self.infix(vec![root, node], operator);
        }
        // The same operator goes on.
        let mut around = Some(root);
        while let Some(id) = around.filter(|id| self.is(*id, "infixop") && !self.implicit(*id)) {
            if self.nodes[id].content.first().is_some_and(|c| self.same(*c, operator)) {
                self.nodes[id].content.push(operator);
                self.nodes[id].children.push(node);
                return root;
            }
            around = self.kids(id).last().copied()
        }
        if role == "multiplication" && !self.implicit(root) {
            self.last_operand(root, operator, node)
        } else {
            self.infix(vec![root, node], operator)
        }
    }
    fn last_operand(&mut self, root: Id, operator: Id, node: Id) -> Id {
        let at = self.kids(root).len().wrapping_sub(1);
        let mut around = root;
        while let Some(last) = self.kids(around).get(at).copied() {
            if !self.is(last, "infixop") || self.implicit(last) {
                break;
            }
            around = last
        }
        let Some(last) = self.nodes[around].children.pop() else { return self.missing() };
        let id = self.infix(vec![last, node], operator);
        self.nodes[around].children.push(id);
        root
    }
    fn infix(&mut self, kids: Vec<Id>, operator: Id) -> Id {
        let said = self.nodes[self.inner(operator)].text.clone();
        let id = self.branch_of("infixop", kids, vec![operator], said);
        self.role(id, self.nodes[operator].role);
        self.composed(id);
        id
    }
    fn composed(&mut self, id: Id) {
        if self.clear && self.kids(id).iter().all(|c| self.simple_function(*c)) {
            self.role(id, "composed function")
        }
    }
    pub fn prefixed(&mut self, node: Id, signs: Vec<Id>) -> Id {
        let lone = |t: &Self, id: Id| {
            let n = &t.nodes[id];
            matches!(n.role, "subtraction" | "addition") && matches!(&*n.text, "−" | "-" | "‐" | "‑" | "+")
        };
        let mut groups: Vec<Vec<Id>> = vec![];
        let mut from = 0;
        for (at, sign) in signs.iter().enumerate() {
            let role = self.nodes[*sign].role;
            let other = |id: Option<&Id>| id.is_none_or(|id| !self.has_role(*id, role));
            if lone(self, *sign) && other(at.checked_sub(1).map(|at| &signs[at])) && other(signs.get(at + 1)) {
                groups.push(signs[from..at].to_vec());
                groups.push(vec![*sign]);
                from = at + 1
            }
        }
        if from < signs.len() {
            groups.push(signs[from..].to_vec())
        }
        let mut node = node;
        for group in groups.into_iter().rev() {
            let one = match group[..] {
                [one] => Some(one),
                _ => None,
            };
            node = self.with_signs(node, group, "prefixop");
            if let Some(one) = one
                && matches!(&*self.nodes[one].text, "−" | "-" | "‐" | "‑" | "+")
            {
                let role = match self.nodes[one].role {
                    "subtraction" => "negative",
                    "addition" => "positive",
                    // The original writes the word for nothing here.
                    _ => "undefined",
                };
                self.role(node, role)
            }
        }
        node
    }
    pub fn postfixed(&mut self, node: Id, signs: Vec<Id>) -> Id {
        self.with_signs(node, signs, "postfixop")
    }
    fn with_signs(&mut self, node: Id, signs: Vec<Id>, kind: &'static str) -> Id {
        if signs.is_empty() {
            return node;
        }
        let said: Vec<_> = signs.iter().map(|s| &*self.nodes[self.inner(*s)].text).collect();
        let (said, many) = (said.join(" "), signs.len() > 1);
        let id = self.branch_of(kind, vec![node], signs, said.into());
        if many {
            self.role(id, "multiop")
        }
        id
    }
    /// Factors with no sign between them.
    fn product_of(&mut self, nodes: Vec<Id>) -> Id {
        let nodes = self.mixed(nodes);
        let nodes = self.units_together(nodes);
        if let [one] = nodes[..] {
            return one;
        }
        let id = self.times(nodes);
        self.flat(id);
        id
    }
    fn times(&mut self, nodes: Vec<Id>) -> Id {
        if nodes.len() < 2 {
            return self.missing();
        }
        let signs: Vec<_> = (1..nodes.len()).map(|_| self.sign(TIMES)).collect();
        for (at, sign) in signs.iter().enumerate() {
            let (Some(a), Some(b)) = (self.nodes[nodes[at]].source, self.nodes[nodes[at + 1]].source) else {
                continue;
            };
            // A space between two factors is read as one.
            let mut next = a.next_sibling().filter(|n| *n != b);
            while let Some(n) = next {
                if n.has_tag_name("mspace") {
                    self.nodes[*sign].source = Some(n);
                    self.role(*sign, "space");
                    break;
                }
                let inside = super::read::bare(super::read::tag(n)) && n.children().count() == 1;
                next = n.first_child().filter(|_| inside)
            }
        }
        let id = self.infix(nodes, signs[0]);
        self.role(id, "implicit");
        self.nodes[id].content = signs;
        id
    }
    /// Take the products inside a product out of it.
    pub fn flat(&mut self, id: Id) {
        for at in (0..self.kids(id).len()).rev() {
            let child = self.kids(id)[at];
            if self.product(child) && !self.nodes[child].whole {
                let (kids, signs) = (self.kids(child).to_vec(), self.nodes[child].content.clone());
                let n = &mut self.nodes[id];
                n.children.splice(at..=at, kids);
                let at = at.min(n.content.len());
                n.content.splice(at..at, signs);
            }
        }
    }
    fn units_together(&mut self, nodes: Vec<Id>) -> Vec<Id> {
        let parts = part(&nodes, |id| !self.has_role(id, "unit"));
        if nodes.len() == parts.cuts.len() {
            return nodes;
        }
        let mut cuts = parts.cuts.into_iter();
        let mut list: Vec<Id> = vec![];
        for mut run in parts.runs {
            if let Some(last) = list.last().copied()
                && !run.is_empty()
                && self.counts_units(last)
            {
                list.pop();
                run.insert(0, last)
            }
            match run[..] {
                [] => {}
                [one] => list.push(one),
                _ => {
                    let id = self.times(run);
                    self.role(id, "unit");
                    list.push(id)
                }
            }
            list.extend(cuts.next())
        }
        list
    }
    fn mixed(&mut self, nodes: Vec<Id>) -> Vec<Id> {
        let mut list: Vec<Id> = vec![];
        for id in nodes {
            // A fraction before this one is not a number to be mixed with.
            let whole = list.last().copied().filter(|last| self.number(*last));
            match whole {
                Some(whole) if self.is(id, "fraction") && self.has_role(id, "vulgar") => {
                    list.pop();
                    list.push(self.mix(whole, id))
                }
                _ => list.push(id),
            }
        }
        list
    }
    fn mix(&mut self, whole: Id, fraction: Id) -> Id {
        let id = self.branch("number", vec![whole, fraction], vec![]);
        self.role(id, "mixed");
        id
    }
    /// Numbers and fractions with an invisible plus between them.
    fn explicit_mixed(&mut self, nodes: Vec<Id>) -> Vec<Id> {
        let parts = part(&nodes, |id| self.nodes[id].text == PLUS);
        if parts.cuts.is_empty() {
            return nodes;
        }
        let mut runs: VecDeque<_> = parts.runs;
        let mut list = vec![];
        for sign in parts.cuts {
            let mut run = runs.pop_front().unwrap_or_default();
            let next = runs.front().and_then(|r| r.first()).copied().filter(|n| self.is(*n, "fraction"));
            let whole = run.last().copied().filter(|n| self.is(*n, "number") && !self.has_role(*n, "mixed"));
            if let (Some(whole), Some(fraction)) = (whole, next) {
                run.pop();
                list.extend(run);
                list.push(self.mix(whole, fraction));
                runs[0].remove(0);
            } else {
                list.extend(run);
                list.push(sign)
            }
        }
        list.extend(runs.pop_front().unwrap_or_default());
        list
    }
    pub fn fraction_like(&mut self, above: Id, below: Id, no_rule: bool, bevelled: bool) -> Id {
        if no_rule && !bevelled {
            let lines = [above, below].map(|id| self.branch("line", vec![id], vec![])).to_vec();
            let id = self.branch("multiline", lines, vec![]);
            self.binomial(id);
            self.line_role(id);
            return id;
        }
        let role = if [above, below].iter().all(|c| self.is(*c, "number") && self.has_role(*c, "integer")) {
            "vulgar"
        } else if [above, below].iter().all(|c| self.pure_unit(*c)) {
            "unit"
        } else {
            "division"
        };
        let id = self.branch("fraction", vec![above, below], vec![]);
        self.role(id, role);
        self.composed(id);
        if bevelled {
            self.note(id, "general", "bevelled")
        }
        id
    }
}
