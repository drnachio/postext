//! Fences that belong together, and those that stay alone.
use super::{Cut, Id, Tree, cut, cut_last, part};
use std::collections::VecDeque;

type Runs = VecDeque<Vec<Id>>;

impl<'a> Tree<'a> {
    pub fn fences_in_row(&mut self, nodes: Vec<Id>) -> Vec<Id> {
        let parts = part(&nodes, |id| self.fence(id));
        // Fences whose scripts make them something else are signs.
        let (mut fences, mut runs) = (VecDeque::new(), Runs::new());
        let mut all = parts.runs.into_iter();
        let mut run = all.next().unwrap_or_default();
        for fence in parts.cuts {
            let next = all.next().unwrap_or_default();
            if self.sound_fence(fence) {
                fences.push_back(fence);
                runs.push_back(std::mem::replace(&mut run, next))
            } else {
                self.fence_to_punct(fence);
                run.push(fence);
                run.extend(next)
            }
        }
        runs.push_back(run);
        let first = runs.pop_front().unwrap_or_default();
        self.pair(fences, runs, first)
    }
    /// Read the fences from the left, with the open ones on a pile and the
    /// nodes after each of them on another.
    fn pair(&mut self, mut fences: VecDeque<Id>, mut runs: Runs, first: Vec<Id>) -> Vec<Id> {
        let mut open: Vec<Id> = vec![];
        let mut held: Runs = [first].into();
        while !self.fault {
            let Some(fence) = fences.front().copied() else { return self.leave(open, held) };
            if let Some(interval) = self.interval(&fences, &runs) {
                fences.drain(..2);
                runs.pop_front();
                let after = runs.pop_front().unwrap_or_default();
                let mut last = held.pop_back().unwrap_or_default();
                last.push(interval);
                last.extend(after);
                held.push_back(last);
                continue;
            }
            let last = open.last().copied();
            let role = self.nodes[fence].role;
            let same = last.is_some_and(|last| self.same_neutral(fence, last));
            if role == "open"
                || self.neutral(fence) && !same
                || same && !(last.is_some_and(|last| self.opens(last)) && self.closes(fence))
            {
                open.push(fence);
                fences.pop_front();
                held.extend(runs.pop_front());
                continue;
            }
            let after = runs.pop_front().unwrap_or_default();
            fences.pop_front();
            let is_open = |t: &Self, id: Id| t.has_role(id, "open");
            let mut inside = held.pop_back().unwrap_or_default();
            let done = if let Some(last) = last
                && (role == "close" && is_open(self, last) || same)
            {
                open.pop();
                self.fence_off(last, fence, inside)
            } else if let Some(last) = last
                && role == "close"
                && self.neutral(last)
                && open.iter().any(|id| is_open(self, *id))
            {
                let Cut { head, at, tail } = cut_last(&open, |id| is_open(self, id));
                let from = (held.len() + 1).saturating_sub(tail.len());
                let runs = held.split_off(from.min(held.len()));
                let within = self.neutrals(tail.into(), runs);
                let mut all = held.pop_back().unwrap_or_default();
                all.extend(within);
                all.append(&mut inside);
                open = head;
                match at {
                    Some(at) => self.fence_off(at, fence, all),
                    None => self.missing(),
                }
            } else {
                self.fence_to_punct(fence);
                inside.push(fence);
                inside.extend(after);
                held.push_back(inside);
                continue;
            };
            let Some(before) = held.back_mut() else {
                self.missing();
                break;
            };
            before.push(done);
            before.extend(after)
        }
        vec![]
    }
    /// The fences that nothing closed.
    fn leave(&mut self, open: Vec<Id>, mut held: Runs) -> Vec<Id> {
        let mut list = held.pop_front().unwrap_or_default();
        let mut open = VecDeque::from(open);
        while let Some(first) = open.front().copied() {
            if self.has_role(first, "open") {
                open.pop_front();
                self.fence_to_punct(first);
                list.push(first)
            } else {
                let Cut { head, at, tail } = cut(open.make_contiguous(), |id| self.has_role(id, "open"));
                let rest = held.split_off((head.len() - 1).min(held.len()));
                let inside = self.neutrals(head.into(), std::mem::replace(&mut held, rest));
                list.extend(inside);
                open = at.into_iter().chain(tail).collect()
            }
            match held.pop_front() {
                Some(run) => list.extend(run),
                None => {
                    self.missing();
                    break;
                }
            }
        }
        list
    }
    /// Bars, which open and close with the same sign.
    fn neutrals(&mut self, mut fences: VecDeque<Id>, mut runs: Runs) -> Vec<Id> {
        let mut list = vec![];
        loop {
            let Some(first) = fences.pop_front() else { return list };
            if fences.is_empty() {
                self.fence_to_punct(first);
                list.push(first);
                return list;
            }
            let parts = cut(fences.make_contiguous(), |id| self.same_neutral(id, first));
            let Some(second) = parts.at.filter(|_| self.opens(first)) else {
                self.fence_to_punct(first);
                list.push(first);
                list.extend(runs.pop_front().unwrap_or_default());
                continue;
            };
            if !self.closes(second) {
                self.fence_to_punct(second);
                fences.push_front(first);
                continue;
            }
            let mut inside = runs.pop_front().unwrap_or_default();
            if !parts.head.is_empty() {
                let rest = runs.split_off((parts.head.len() - 1).min(runs.len()));
                let middle = std::mem::replace(&mut runs, rest);
                let last = runs.pop_front().unwrap_or_default();
                let within = self.neutrals(parts.head.into(), middle);
                inside.extend(within);
                inside.extend(last)
            }
            let done = self.fence_off(first, second, inside);
            list.push(done);
            list.extend(runs.pop_front().unwrap_or_default());
            fences = parts.tail.into()
        }
    }
    /// `]a, b[` and the like.
    fn interval(&mut self, fences: &VecDeque<Id>, runs: &Runs) -> Option<Id> {
        let (&left, &right) = (fences.front()?, fences.get(1)?);
        let square = |id: Id| matches!(&*self.nodes[id].text, "[" | "]");
        let inside = runs.front()?;
        if !square(left) || !square(right) {
            return None;
        }
        let parts = part(inside, |id| self.punctuation(id));
        if parts.cuts.len() != 1 || parts.runs.iter().any(Vec::is_empty) {
            return None;
        }
        let row = self.row(inside.clone());
        let id = self.branch("fenced", vec![row], vec![left, right]);
        self.role(id, "leftright");
        Some(id)
    }
    pub fn fence_off(&mut self, open: Id, close: Id, inside: Vec<Id>) -> Id {
        let row = self.row(inside);
        let id = self.branch("fenced", vec![row], vec![open, close]);
        if self.has_role(open, "open") {
            self.set_role(id, row);
            if self.clear && self.has_role(row, "composed function") {
                self.role(id, "composed function")
            }
        } else {
            self.role(id, self.nodes[open].role)
        }
        // Numbers apart in brackets are a cycle.
        if self.is(row, "infixop")
            && self.has_role(row, "implicit")
            && self.kids(row).iter().all(|c| self.is(*c, "number"))
            && self.nodes[row].content.iter().all(|c| self.has_role(*c, "space"))
        {
            let n = &mut self.nodes[id];
            (n.kind, n.role) = ("matrix", "cycle");
            let n = &mut self.nodes[row];
            (n.kind, n.role, n.text) = ("row", "cycle", "".into());
            n.content.clear()
        }
        let (node, open) = self.free_fence(id, open);
        self.nodes[id].content[0] = open;
        let (node, close) = self.free_fence(node, close);
        self.nodes[id].content[1] = close;
        node
    }
    /// Scripts of a fence belong to all that it encloses.
    fn free_fence(&mut self, node: Id, fence: Id) -> (Id, Id) {
        if self.nodes[fence].embellished.is_none() {
            return (node, fence);
        }
        let Some(inner) = self.kids(fence).first().copied() else { return (node, self.missing()) };
        let role = self.nodes[node].role;
        let (node, freed) = self.free_fence(node, inner);
        if matches!(self.nodes[fence].kind, "superscript" | "subscript" | "tensor") {
            self.put(fence, inner, node);
            if !self.has_role(fence, "subsup") {
                self.role(fence, role)
            }
            self.nodes[fence].embellished = None;
            return (fence, freed);
        }
        self.put(fence, inner, freed);
        (node, fence)
    }
    fn put(&mut self, id: Id, old: Id, new: Id) {
        if let Some(child) = self.nodes[id].children.iter_mut().find(|c| **c == old) {
            *child = new
        }
    }
    fn set_role(&mut self, id: Id, inside: Id) {
        self.role(id, "leftright");
        if !self.braces(id) {
            return;
        }
        let role = if self.is(inside, "empty") {
            "set empty"
        } else if self.one_member(inside) {
            "set singleton"
        } else if self.is(inside, "punctuated") && self.has_role(inside, "sequence") {
            let marks = &self.nodes[inside].content;
            match (self.nodes[marks[0]].role, marks.len()) {
                ("comma", _) => "set collection",
                ("vbar" | "colon", 1) => {
                    self.members_of(inside);
                    "set extended"
                }
                _ => return,
            }
        } else {
            return;
        };
        self.role(id, role)
    }
    fn members_of(&mut self, inside: Id) {
        let first = self.kids(inside)[0];
        if self.is(first, "infixop")
            && let [sign] = self.nodes[first].content[..]
            && self.membership(sign)
        {
            self.note(first, "set", "intensional");
            self.note(sign, "set", "intensional")
        }
    }
    fn fence_to_punct(&mut self, mut id: Id) {
        let role = match self.nodes[id].role {
            "metric" => "metric",
            "neutral" => "vbar",
            "open" => "openfence",
            "close" => "closefence",
            _ => return,
        };
        while self.nodes[id].embellished.is_some() {
            self.nodes[id].embellished = Some("punctuation");
            if !matches!(self.nodes[id].role, "subsup" | "underover") {
                self.role(id, role)
            }
            let Some(first) = self.kids(id).first().copied() else { break };
            id = first
        }
        self.nodes[id].kind = "punctuation";
        self.role(id, role)
    }
}
