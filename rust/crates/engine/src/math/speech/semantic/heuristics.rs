//! Guesses about signs that authors write in several ways.
use super::{Id, TIMES, Tree, part};
use std::collections::VecDeque;

impl<'a> Tree<'a> {
    /// Several dots or dashes are one sign.
    pub fn ellipses(&mut self, nodes: Vec<Id>) -> Vec<Id> {
        if nodes.len() < 2 {
            return nodes;
        }
        let nodes = self.combined(nodes, "fullstop", "ellipsis");
        self.combined(nodes, "dash", "dash")
    }
    fn combined(&mut self, nodes: Vec<Id>, role: &str, to: &'a str) -> Vec<Id> {
        let mut list = vec![];
        for run in nodes
            .chunk_by(|a, b| self.has_role(*a, role) && self.has_role(*b, role))
            .map(<[Id]>::to_vec)
            .collect::<Vec<_>>()
        {
            if run.len() == 1 {
                list.extend(run)
            } else {
                let id = self.branch("punctuation", run, vec![]);
                self.role(id, to);
                list.push(id)
            }
        }
        list
    }
    /// Products written with invisible signs between some of the factors.
    pub fn juxtaposed(&mut self, nodes: Vec<Id>) -> Vec<Id> {
        let times = |t: &Self, id: Id| t.nodes[id].text == TIMES && t.is(id, "operator");
        let parts = part(&nodes, |id| times(self, id));
        let nodes = if parts.cuts.is_empty() {
            nodes
        } else {
            let (signs, runs) = self.around_signs(parts.cuts.into(), parts.runs);
            let mut runs = runs.into_iter();
            let mut list = runs.next().unwrap_or_default();
            for (run, sign) in runs.zip(signs) {
                let Some(sign) = sign else { break };
                list.push(sign);
                list.extend(run)
            }
            list
        };
        let parts = part(&nodes, |id| times(self, id) || self.nodes[id].text == TIMES && self.is(id, "infixop"));
        if parts.cuts.is_empty() {
            return nodes;
        }
        self.joined(parts.cuts.into(), parts.runs)
    }
    /// Signs with nothing on one side belong to the factor on the other.
    fn around_signs(
        &mut self,
        mut signs: VecDeque<Id>,
        mut runs: VecDeque<Vec<Id>>,
    ) -> (Vec<Option<Id>>, Vec<Vec<Id>>) {
        let (mut kept, mut list) = (vec![], vec![]);
        let mut next = runs.pop_front().unwrap_or_default();
        let mut sign: Option<Id> = None;
        let mut group = vec![];
        while !runs.is_empty() {
            group = vec![];
            if !next.is_empty() {
                kept.extend(sign.map(Some));
                list.push(std::mem::replace(&mut next, runs.pop_front().unwrap_or_default()));
                sign = signs.pop_front();
                continue;
            }
            group.extend(sign);
            while next.is_empty() && !runs.is_empty() {
                next = runs.pop_front().unwrap_or_default();
                group.extend(signs.pop_front())
            }
            sign = self.divided(&group, &mut next, &mut list)
        }
        if group.is_empty() && next.is_empty() {
            match sign {
                Some(sign) => group.push(sign),
                None => _ = self.missing(),
            }
            self.divided(&group, &mut next, &mut list);
        } else {
            kept.push(sign);
            list.push(next)
        }
        (kept, list)
    }
    /// Give the signs to a factor and keep one between two of them.
    fn divided(&mut self, group: &[Id], next: &mut [Id], runs: &mut [Vec<Id>]) -> Option<Id> {
        if group.is_empty() {
            return None;
        }
        let before = runs.last_mut().filter(|r| !r.is_empty());
        let mut group = group.to_vec();
        match (before, next.first().copied()) {
            (Some(before), Some(first)) => {
                if self.product(first) {
                    let sign = group.pop();
                    if let Some(last) = before.pop() {
                        before.push(self.postfixed(last, group))
                    }
                    return sign;
                }
                let sign = group.remove(0);
                next[0] = self.prefixed(first, group);
                Some(sign)
            }
            (Some(before), None) => {
                if let Some(last) = before.pop() {
                    before.push(self.postfixed(last, group))
                }
                None
            }
            (None, Some(first)) => {
                next[0] = self.prefixed(first, group);
                None
            }
            (None, None) => None,
        }
    }
    fn joined(&mut self, mut signs: VecDeque<Id>, mut runs: VecDeque<Vec<Id>>) -> Vec<Id> {
        let mut list = runs.pop_front().unwrap_or_default();
        while let Some(sign) = signs.pop_front() {
            let left = list.pop();
            let mut first = VecDeque::from(runs.pop_front().unwrap_or_default());
            if self.is(sign, "infixop") && matches!(self.nodes[sign].role, "implicit" | "unit") || left.is_none() {
                list.extend(left);
                list.push(sign);
                list.extend(first);
                continue;
            }
            let Some(left) = left else { continue };
            let Some(right) = first.pop_front() else {
                let Some(next) = signs.pop_front() else {
                    self.missing();
                    break;
                };
                let id = self.times_with(vec![left, next], sign);
                self.flat(id);
                signs.push_front(id);
                continue;
            };
            if self.operator(left) || self.operator(right) {
                list.extend([left, sign, right]);
                list.extend(first);
                continue;
            }
            let id = match (self.product(left), self.product(right)) {
                (true, both) => {
                    self.nodes[left].content.push(sign);
                    self.nodes[left].children.push(right);
                    if both {
                        let (kids, signs) = (self.kids(right).to_vec(), self.nodes[right].content.clone());
                        self.nodes[left].children.extend(kids);
                        self.nodes[left].content.extend(signs)
                    }
                    left
                }
                (false, true) => {
                    self.nodes[right].content.insert(0, sign);
                    self.nodes[right].children.insert(0, left);
                    right
                }
                _ => self.times_with(vec![left, right], sign),
            };
            list.push(id);
            list.extend(first)
        }
        list
    }
    fn times_with(&mut self, kids: Vec<Id>, sign: Id) -> Id {
        let said = self.nodes[sign].text.clone();
        let id = self.branch_of("infixop", kids, vec![sign], said);
        self.role(id, "implicit");
        id
    }
}
