//! Scripts, limits and accents.
use super::{Id, Tree};

/// How a node takes its scripts: its kind, how many and whether as accents.
type Bounds = (&'static str, usize, bool);

impl<'a> Tree<'a> {
    pub fn limits(&mut self, tag: &str, mut kids: Vec<Id>) -> Id {
        let Some(center) = kids.first().copied() else { return self.empty() };
        if kids.len() == 1 {
            return center;
        }
        // An operator over a condition is a sum.
        if self.is(center, "operator")
            && kids[1..].iter().any(|k| {
                matches!(
                    (self.nodes[*k].kind, self.nodes[*k].role),
                    ("relseq" | "multirel", _) | ("infixop", "element") | ("punctuated", "sequence")
                )
            })
        {
            self.nodes[center].kind = "largeop";
            self.role(center, "sum")
        }
        let both = matches!(tag, "msubsup" | "munderover");
        let bounds: Bounds = match tag {
            "msub" => ("subscript", 1, false),
            "msup" => ("superscript", 1, false),
            "msubsup" => ("subscript", 2, false),
            "munder" => ("underscore", 1, true),
            "mover" => ("overscore", 1, true),
            _ => ("underscore", 2, true),
        };
        if !self.takes_limits(center) {
            return self.accented(center, kids, bounds);
        }
        kids.truncate(bounds.1 + 1);
        let accent = |at: usize| kids.get(at).is_some_and(|k| self.accent(*k));
        if !both {
            if accent(1) {
                return self.accented(center, kids, bounds);
            }
            let kind = if matches!(tag, "msub" | "munder") { "limlower" } else { "limupper" };
            return self.limit(center, kids, None, kind);
        }
        let under = tag == "munderover";
        match (accent(1), accent(2)) {
            (true, true) => self.accented(center, kids, bounds),
            (true, false) => {
                let kind = if under { "underscore" } else { "subscript" };
                let center = self.accented(center, vec![center, kids[1]], (kind, 1, true));
                match kids.get(2) {
                    Some(upper) => self.limit(center, vec![center, *upper], None, "limupper"),
                    None => center,
                }
            }
            (false, true) => {
                let kind = if under { "overscore" } else { "superscript" };
                let center = self.accented(center, vec![center, kids[2]], (kind, 1, true));
                self.limit(center, vec![center, kids[1]], None, "limlower")
            }
            _ => {
                let kind = if kids.len() > 2 { "limboth" } else { "limlower" };
                self.limit(center, kids, None, kind)
            }
        }
    }
    /// A sign over or under a letter is an accent of it.
    fn accent_role(&mut self, id: Id, under: bool) -> bool {
        if !self.accent(id) {
            return false;
        }
        let n = &self.nodes[id];
        let second = |kind| self.words.second(kind, &n.text);
        let role = second("bar").or_else(|| second("tilde")).unwrap_or(n.role);
        self.role(id, if under { "underaccent" } else { "overaccent" });
        self.note(id, "accent", role);
        true
    }
    fn accented(&mut self, center: Id, mut kids: Vec<Id>, (mut kind, count, accent): Bounds) -> Id {
        kids.truncate(count + 1);
        let first = kids[1];
        let second = kids.get(2).copied();
        let mut inner = None;
        if accent {
            let under = self.accent_role(first, kind == "underscore");
            if let Some(second) = second {
                let over = self.accent_role(second, false);
                let (near, far, inside, outside) = if over && !under {
                    (second, first, "overscore", "underscore")
                } else {
                    (first, second, "underscore", "overscore")
                };
                let id = self.branch(inside, vec![center, near], vec![]);
                self.role(id, "underover");
                (kids, kind, inner) = (vec![id, far], outside, Some(id))
            }
        } else if let Some(second) = second {
            let id = self.branch("subscript", vec![center, first], vec![]);
            self.role(id, "subsup");
            (kids, kind, inner) = (vec![id, second], "superscript", Some(id))
        }
        self.limit(center, kids, inner, kind)
    }
    fn limit(&mut self, center: Id, kids: Vec<Id>, inner: Option<Id>, kind: &'static str) -> Id {
        match (kind, self.nodes[center].kind) {
            ("limupper", "limlower") => {
                self.nodes[center].children.push(kids[1]);
                self.nodes[center].kind = "limboth";
                return center;
            }
            ("limlower", "limupper") => {
                self.nodes[center].children.insert(1, kids[1]);
                self.nodes[center].kind = "limboth";
                return center;
            }
            _ => {}
        }
        let held = self.holds(center);
        if let Some(inner) = inner {
            self.nodes[inner].embellished = held
        }
        let id = self.branch(kind, kids, vec![]);
        self.nodes[id].embellished = held;
        self.role(id, self.nodes[center].role);
        id
    }
    pub fn tensor(&mut self, base: Id, scripts: [Vec<Id>; 4]) -> Id {
        let mut kids = vec![base];
        for (list, role) in scripts.into_iter().zip(["leftsub", "leftsuper", "rightsub", "rightsuper"]) {
            let id = self.script(list);
            self.role(id, role);
            kids.push(id)
        }
        let id = self.branch("tensor", kids, vec![]);
        self.role(id, self.nodes[base].role);
        self.nodes[id].embellished = self.holds(base);
        id
    }
    fn script(&mut self, list: Vec<Id>) -> Id {
        match list[..] {
            [] => self.empty(),
            [one] => one,
            _ => self.in_line(list),
        }
    }
    pub fn scripts_after(&mut self, base: Id, lower: Vec<Id>, upper: Vec<Id>) -> Id {
        let full = |list: &[Id]| list.iter().any(|id| !self.is(*id, "empty"));
        let tag = match (full(&lower), full(&upper)) {
            (false, false) => return base,
            (true, true) => "msubsup",
            (true, false) => "msub",
            (false, true) => "msup",
        };
        let mut kids = vec![base];
        for (list, role) in [(lower, "rightsub"), (upper, "rightsuper")] {
            if !list.iter().any(|id| !self.is(*id, "empty")) {
                continue;
            }
            let many = list.len() > 1;
            let id = self.script(list);
            if many {
                self.role(id, role)
            }
            kids.push(id)
        }
        self.limits(tag, kids)
    }
}
