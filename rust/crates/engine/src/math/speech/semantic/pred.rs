//! Questions about the nodes of the tree.
use super::{Id, TIMES, Tree};

impl Tree<'_> {
    pub fn is(&self, id: Id, kind: &str) -> bool {
        self.nodes[id].kind == kind
    }
    pub fn has_role(&self, id: Id, role: &str) -> bool {
        self.nodes[id].role == role
    }
    fn is_or_holds(&self, id: Id, kind: &str) -> bool {
        self.is(id, kind) || self.nodes[id].embellished == Some(kind)
    }
    pub fn accent(&self, id: Id) -> bool {
        matches!(self.nodes[id].kind, "fence" | "punctuation" | "operator" | "relation")
    }
    pub fn operator(&self, id: Id) -> bool {
        self.is_or_holds(id, "operator")
    }
    pub fn relation(&self, id: Id) -> bool {
        self.is_or_holds(id, "relation")
    }
    pub fn punctuation(&self, id: Id) -> bool {
        self.is_or_holds(id, "punctuation")
    }
    pub fn fence(&self, id: Id) -> bool {
        self.is_or_holds(id, "fence")
    }
    pub fn holds(&self, id: Id) -> Option<&'static str> {
        let n = &self.nodes[id];
        n.embellished.or(self.accent(id).then_some(n.kind))
    }
    pub fn function_scope(&self, id: Id) -> bool {
        match self.nodes[id].children[..] {
            [] => true,
            [one] => {
                !self.is(one, "infixop")
                    || self.has_role(one, "implicit")
                        && !self.nodes[one].children.iter().any(|c| self.is(*c, "infixop"))
            }
            _ => false,
        }
    }
    pub fn ends_function(&self, id: Id) -> bool {
        self.operator(id) && !self.has_role(id, "division") || self.is(id, "appl") || self.ends_all(id)
    }
    pub fn ends_sum(&self, id: Id) -> bool {
        self.operator(id) || self.ends_all(id)
    }
    pub fn ends_all(&self, id: Id) -> bool {
        self.relation(id) || self.punctuation(id)
    }
    /// A d and the letter after it.
    pub fn differential(&self, first: Id, second: Id) -> bool {
        self.is(second, "identifier") && self.words.second("d", &self.nodes[first].text).is_some()
    }
    /// A d and a letter in one name.
    pub fn one_differential(&self, id: Id) -> bool {
        let n = &self.nodes[id];
        let mut chars = n.text.chars();
        n.kind == "identifier"
            && chars.next().is_some_and(|c| {
                (c as u32) < 0x10000
                    && chars.next().is_some()
                    && self.words.second("d", c.encode_utf8(&mut [0; 4])).is_some()
            })
    }
    /// A fence that still is one with its scripts.
    pub fn sound_fence(&self, mut id: Id) -> bool {
        if !self.fence(id) {
            return false;
        }
        while self.nodes[id].embellished.is_some() {
            let n = &self.nodes[id];
            let set = |at: usize| n.children.get(at).is_some_and(|c| !self.is(*c, "empty"));
            let tensor = n.kind == "tensor";
            if tensor && (set(1) || set(2)) && (set(3) || set(4))
                || n.role == "close" && tensor
                || n.role == "open" && matches!(n.kind, "subscript" | "superscript")
            {
                return false;
            }
            let Some(first) = n.children.first() else { break };
            id = *first
        }
        true
    }
    pub fn grid(&self, id: Id) -> bool {
        matches!(self.nodes[id].kind, "table" | "multiline")
    }
    pub fn fenced_grid(&self, id: Id) -> bool {
        self.fenced_one(Some(id)) && self.grid(self.nodes[id].children[0])
    }
    pub fn fenced_one(&self, id: Option<Id>) -> bool {
        id.is_some_and(|id| {
            self.is(id, "fenced")
                && (self.has_role(id, "leftright") || self.neutral(id))
                && self.nodes[id].children.len() == 1
        })
    }
    pub fn one_column(&self, id: Id) -> bool {
        self.nodes[id].children.iter().all(|row| self.nodes[*row].children.len() <= 1)
    }
    pub fn labelled(&self, id: Id) -> bool {
        self.is(id, "line") && self.nodes[id].content.first().is_some_and(|c| self.has_role(*c, "label"))
    }
    pub fn takes_limits(&self, id: Id) -> bool {
        match self.nodes[id].kind {
            "largeop" | "limboth" | "limlower" | "limupper" => true,
            "function" => self.has_role(id, "limit function"),
            "overscore" | "underscore" => self.nodes[id].children.first().is_some_and(|c| self.takes_limits(*c)),
            _ => false,
        }
    }
    pub fn function_head(&self, id: Id) -> bool {
        let n = &self.nodes[id];
        n.kind == "identifier" || matches!(n.role, "latinletter" | "greekletter" | "otherletter")
    }
    pub fn only_mark(&self, nodes: &[Id], marks: &[Id], at: usize) -> bool {
        marks.len() == 1 && self.punctuation(nodes[at]) && nodes[at] == marks[0]
    }
    pub fn simple_function(&self, id: Id) -> bool {
        self.is(id, "identifier") && self.has_role(id, "simple function")
    }
    pub fn braces(&self, id: Id) -> bool {
        let text = |at: usize| self.nodes[id].content.get(at).map(|c| &*self.nodes[*c].text);
        matches!(text(0), Some("{" | "﹛" | "｛")) && matches!(text(1), Some("}" | "﹜" | "｝"))
    }
    pub fn one_member(&self, id: Id) -> bool {
        let n = &self.nodes[id];
        let first = || n.children.first().is_none_or(|c| self.one_member(*c));
        match n.kind {
            "punctuation" | "punctuated" | "relseq" | "multirel" | "table" | "multiline" | "cases" | "inference" => {
                false
            }
            "infixop" => n.role == "implicit",
            "fenced" => n.role != "leftright" || first(),
            "limupper" | "limlower" | "limboth" | "subscript" | "superscript" | "underscore" | "overscore"
            | "tensor" => first(),
            _ => true,
        }
    }
    pub fn number(&self, id: Id) -> bool {
        self.is(id, "number") && matches!(self.nodes[id].role, "integer" | "float")
    }
    pub fn counts_units(&self, id: Id) -> bool {
        self.number(id) || matches!(self.nodes[id].role, "vulgar" | "mixed")
    }
    pub fn pure_unit(&self, id: Id) -> bool {
        self.has_role(id, "unit") && self.nodes[id].children.first().is_none_or(|c| self.has_role(*c, "unit"))
    }
    pub fn unit_product(&self, id: Id) -> bool {
        let n = &self.nodes[id];
        n.kind == "infixop"
            && matches!(n.role, "multiplication" | "implicit")
            && n.children.split_first().is_some_and(|(first, rest)| {
                (self.pure_unit(*first) || self.counts_units(*first)) && rest.iter().all(|c| self.pure_unit(*c))
            })
    }
    pub fn implicit(&self, id: Id) -> bool {
        let n = &self.nodes[id];
        n.kind == "infixop"
            && (n.role == "implicit"
                || n.role == "unit" && n.content.first().is_some_and(|c| self.nodes[*c].text == TIMES))
    }
    pub fn product(&self, id: Id) -> bool {
        self.is(id, "infixop") && self.has_role(id, "implicit")
    }
    pub fn neutral(&self, id: Id) -> bool {
        matches!(self.nodes[id].role, "neutral" | "metric")
    }
    pub fn same_neutral(&self, a: Id, b: Id) -> bool {
        self.neutral(a) && self.neutral(b) && self.nodes[self.inner(a)].text == self.nodes[self.inner(b)].text
    }
    pub fn opens(&self, id: Id) -> bool {
        self.neutral(id)
            && (self.nodes[id].embellished.is_none()
                || !matches!(self.nodes[id].kind, "superscript" | "subscript") && !self.scripted(id, 3))
    }
    pub fn closes(&self, id: Id) -> bool {
        self.neutral(id) && (self.nodes[id].embellished.is_none() || !self.scripted(id, 1))
    }
    fn scripted(&self, id: Id, from: usize) -> bool {
        self.is(id, "tensor") && self.nodes[id].children.iter().skip(from).take(2).any(|c| !self.is(*c, "empty"))
    }
    pub fn membership(&self, id: Id) -> bool {
        matches!(self.nodes[id].role, "element" | "nonelement" | "reelement" | "renonelement")
    }
    // What ClearSpeak reads without marks around it.
    pub fn simple_expression(&self, id: Id) -> bool {
        let n = &self.nodes[id];
        let c = |at: usize| n.children.get(at).copied();
        let simple = |id: Option<Id>| id.is_some_and(|id| self.noted(id, "clearspeak", "simple"));
        let letter = |id: Option<Id>| id.is_some_and(|id| self.letter(id));
        let plain = |id: Option<Id>| id.is_some_and(|id| self.plain_number(id));
        if self.plain_number(id) || self.letter(id) {
            return true;
        }
        match n.kind {
            "infixop" if n.role == "implicit" => match n.children.len() {
                2 => (letter(c(0)) || plain(c(0))) && letter(c(1)),
                3 => plain(c(0)) && letter(c(1)) && letter(c(2)),
                _ => false,
            },
            "punctuated" if n.role == "endpunct" && n.children.len() == 2 => {
                let bare = |id: Id| self.letter(id) || self.number(id);
                self.has_role(n.children[1], "degree")
                    && (bare(n.children[0])
                        || self.is(n.children[0], "prefixop")
                            && self.has_role(n.children[0], "negative")
                            && self.nodes[n.children[0]].children.first().is_some_and(|c| bare(*c)))
            }
            "prefixop" if n.role == "negative" => {
                simple(c(0)) && c(0).is_some_and(|c| !matches!(self.nodes[c].kind, "prefixop" | "appl" | "punctuated"))
            }
            "appl" => {
                c(0).is_some_and(|c| matches!(self.nodes[c].role, "prefix function" | "simple function"))
                    && (simple(c(1))
                        || c(1)
                            .is_some_and(|c| self.is(c, "fenced") && simple(self.nodes[c].children.first().copied())))
            }
            _ => false,
        }
    }
    fn letter(&self, id: Id) -> bool {
        self.is(id, "identifier")
            && matches!(self.nodes[id].role, "latinletter" | "greekletter" | "otherletter" | "simple function")
    }
    fn plain_number(&self, id: Id) -> bool {
        let n = &self.nodes[id];
        let small = |at: usize, top: f64| {
            let value = super::text::parse_int(&self.nodes[n.children[at]].text);
            value > 0. && value < top
        };
        self.number(id)
            || n.kind == "fraction" && n.role == "vulgar" && n.children.len() == 2 && small(0, 20.) && small(1, 11.)
    }
    pub fn unit_expression(&self, id: Id) -> bool {
        let n = &self.nodes[id];
        match n.kind {
            "text" => n.role != "label",
            "punctuated" if n.role == "text" => match &n.children[..] {
                [first, middle @ .., last] => {
                    self.number(*first)
                        && middle.iter().all(|c| self.is(*c, "text") && self.nodes[*c].text.is_empty())
                        && self.is(*last, "text")
                }
                _ => false,
            },
            "identifier" => n.role == "unit",
            "infixop" => matches!(n.role, "implicit" | "unit"),
            _ => false,
        }
    }
}
