//! Operator forms and TeX atom classes, assigned from left to right.
use super::{
    data,
    tree::{BIN, CLOSE, Id, NONE, OP, OPEN, ORD, PUNCT, REL, Tree},
};
use crate::math::font;

pub(super) const LARGE: u8 = 1;
pub(super) const STRETCHY: u8 = 2;
pub(super) const SYMMETRIC: u8 = 4;
pub(super) const MOVABLE: u8 = 8;
pub(super) const ACCENT: u8 = 16;
pub(super) const FENCE: u8 = 32;
const FORMS: [&str; 3] = ["infix", "prefix", "postfix"];

pub(super) fn only(text: &str) -> Option<char> {
    let mut all = text.chars();
    all.next().filter(|_| all.next().is_none())
}

impl Tree {
    /// Forms to look up, best first, from the place in the row.
    pub fn forms(&self, id: Id) -> [u8; 3] {
        let mut core = id;
        let mut parent = self.nodes[id].parent;
        let mut outer = self.parent(id);
        while let Some(p) = outer.filter(|p| self.embellished(*p)) {
            core = parent.unwrap_or(core);
            parent = self.nodes[p].parent;
            outer = self.parent(p);
        }
        let usual = [0, 1, 2];
        let Some(row) = parent.filter(|p| self.is(*p, "mrow")) else { return usual };
        let mut solid = self.nodes[row].kids.iter().flatten().filter(|k| !self.spacelike(**k));
        let first = solid.next();
        let last = solid.next_back();
        if last.is_none() && first.is_some() {
            return usual;
        }
        if first == Some(&core) {
            return [1, 0, 2];
        }
        if last == Some(&core) {
            return [2, 0, 1];
        }
        usual
    }
    /// Class and flags of an operator in the dictionary.
    pub fn operator(&self, id: Id) -> Option<(i8, u8)> {
        if self.kind(id) != "mo" {
            return None;
        }
        let c = only(&self.nodes[id].text)?;
        self.forms(id).into_iter().find_map(|f| font::operator(f, c))
    }
    fn explicit_forms(&self, id: Id) -> [u8; 3] {
        let usual = self.forms(id);
        let named = self.explicit(id, "form").or_else(|| self.inherited(id, "form"));
        let Some(form) = named.and_then(|v| FORMS.iter().position(|f| *f == v.to_string())) else { return usual };
        let mut out = [form as u8; 3];
        for (slot, f) in out[1..].iter_mut().zip(usual.into_iter().filter(|f| *f != form as u8)) {
            *slot = f
        }
        out
    }
    pub fn class_of(&self, id: Id) -> Option<i8> {
        if self.kind(id) != "mo" || self.nodes[id].class.is_some() {
            return self.nodes[id].class;
        }
        let c = only(&self.nodes[id].text);
        let entry = c.and_then(|c| self.explicit_forms(id).into_iter().find_map(|f| font::operator(f, c)));
        Some(entry.map_or(REL, |e| e.0))
    }
    /// Read the dictionary once the operator has its place in the tree.
    pub fn settle(&mut self, id: Id) {
        let forms = self.explicit_forms(id);
        self.inherit(id, "form", FORMS[forms[0] as usize].into());
        let text = std::mem::take(&mut self.nodes[id].text);
        let entry = only(&text).and_then(|c| forms.into_iter().find_map(|f| font::operator(f, c)));
        let fixed = self.nodes[id].mark.class;
        if let Some((class, flags)) = entry {
            if !fixed {
                self.nodes[id].class = Some(class)
            }
            for (bit, name) in [
                (LARGE, "largeop"),
                (STRETCHY, "stretchy"),
                (SYMMETRIC, "symmetric"),
                (MOVABLE, "movablelimits"),
                (ACCENT, "accent"),
                (FENCE, "fence"),
            ] {
                if flags & bit != 0 {
                    self.inherit(id, name, true.into())
                }
            }
        } else if let Some((_, class, _)) = text.chars().next().and_then(data::range)
            && !fixed
        {
            self.nodes[id].class = Some(class)
        }
        self.nodes[id].text = text;
    }
    pub fn flag(&self, id: Id, name: &str) -> bool {
        self.explicit(id, name).or_else(|| self.inherited(id, name)).is_some_and(|v| v.on())
    }

    fn previous(&mut self, id: Id, prev: Option<Id>) {
        if let Some(p) = prev {
            self.nodes[id].prev = self.class_of(p);
            self.nodes[id].prev_level = self.level(p);
        }
    }
    pub fn level(&self, id: Id) -> f64 {
        let v = self.explicit(id, "scriptlevel").or_else(|| self.inherited(id, "scriptlevel"));
        match v {
            Some(super::tree::Val::Number(n)) => *n,
            Some(v) => v.to_string().parse().unwrap_or(0.),
            None => 0.,
        }
    }
    fn update(&mut self, id: Id, core: Option<Id>) {
        let Some(c) = core else { return };
        let class = self.class_of(c);
        let prev = self.nodes[c].prev.take();
        let level = std::mem::take(&mut self.nodes[c].prev_level);
        let n = &mut self.nodes[id];
        (n.prev, n.prev_level, n.class) = (prev, level, class);
    }
    fn alone(&mut self, id: Id) {
        for k in self.kids(id) {
            self.classify(k, None);
        }
    }
    /// Assign the class of one element. Returns the atom that the next
    /// element follows.
    pub fn classify(&mut self, id: Id, prev: Option<Id>) -> Option<Id> {
        match self.kind(id) {
            "mspace" => prev,
            "mo" => {
                if !self.nodes[id].mark.class && (self.set(id, "lspace") || self.set(id, "rspace")) {
                    return None;
                }
                if self.class_of(id) == Some(REL) && self.flag(id, "fence") {
                    let form = self.explicit(id, "form").or_else(|| self.inherited(id, "form"));
                    match form.map(|v| v.to_string()).as_deref() {
                        Some("prefix") => self.nodes[id].class = Some(OPEN),
                        Some("postfix") => self.nodes[id].class = Some(CLOSE),
                        _ => {}
                    }
                }
                self.adjust(id, prev)
            }
            "mi" => {
                self.previous(id, prev);
                let mut name = self.nodes[id].text.bytes();
                let named = self.nodes[id].text.len() > 1
                    && name.next().is_some_and(|b| b.is_ascii_alphabetic())
                    && name.all(|b| b.is_ascii_alphanumeric());
                let variant = self.explicit(id, "mathvariant").or_else(|| self.inherited(id, "mathvariant"));
                if named
                    && variant.is_none_or(|v| v.to_string() == "normal")
                    && self.nodes[id].mark.auto.is_none()
                    && !self.nodes[id].mark.class
                {
                    self.nodes[id].class = Some(OP);
                    self.nodes[id].mark.auto = Some(true);
                }
                Some(id)
            }
            "mrow" if self.nodes[id].mark.fenced => {
                self.previous(id, prev);
                let mut last = None;
                for k in self.kids(id) {
                    last = self.classify(k, last)
                }
                if self.nodes[id].class.is_none() {
                    self.nodes[id].class = Some(super::tree::INNER)
                }
                last
            }
            "mrow" | "inferredMrow" => {
                let mut last = prev;
                for k in self.kids(id) {
                    last = self.classify(k, last)
                }
                self.update(id, self.kid(id, 0));
                last
            }
            "TeXAtom" => {
                let row = self.kid(id, 0)?;
                self.classify(row, None);
                self.adjust(id, prev)
            }
            "mstyle" | "mpadded" | "mphantom" | "menclose" | "math" => {
                let row = self.kid(id, 0)?;
                let last = self.classify(row, prev);
                self.update(id, Some(row));
                last
            }
            "maction" => {
                let last = self.kid(id, 0).and_then(|k| self.classify(k, prev));
                self.update(id, self.kid(id, 0));
                last
            }
            "mfrac" | "msqrt" | "mroot" | "mtable" | "mtr" | "mlabeledtr" | "mtd" => {
                self.previous(id, prev);
                self.alone(id);
                Some(id)
            }
            k if super::tree::is(k, "msubsup") || super::tree::is(k, "munderover") => {
                self.previous(id, prev);
                self.nodes[id].class = Some(ORD);
                let mut last = Some(id);
                if let Some(base) = self.kid(id, 0) {
                    if self.embellished(id) || self.kind(base) == "mi" {
                        last = self.classify(base, prev);
                        self.update(id, Some(base));
                    } else {
                        self.classify(base, None);
                    }
                }
                for k in self.nodes[id].kids.clone().into_iter().skip(1).flatten() {
                    self.classify(k, None);
                }
                last
            }
            _ => {
                self.previous(id, prev);
                if self.nodes[id].class.is_some() { Some(id) } else { prev }
            }
        }
    }
    // A binary operator with nothing to join becomes an ordinary atom.
    fn adjust(&mut self, id: Id, prev: Option<Id>) -> Option<Id> {
        let class = self.class_of(id).unwrap_or(ORD);
        if class == NONE {
            return prev;
        }
        let before = match prev {
            Some(p) => {
                if self.nodes[p].mark.auto == Some(true) && matches!(class, BIN | REL) {
                    self.nodes[p].class = Some(ORD)
                }
                let level = self.inherited(id, "scriptlevel");
                self.nodes[id].prev_level =
                    level.map_or(0., |v| if let super::tree::Val::Number(n) = v { *n } else { 0. });
                self.class_of(p).unwrap_or(ORD)
            }
            None => NONE,
        };
        self.nodes[id].prev = Some(before);
        if class == BIN && matches!(before, NONE | BIN | OP | REL | OPEN | PUNCT) {
            self.nodes[id].class = Some(ORD)
        } else if before == BIN && matches!(class, REL | CLOSE | PUNCT) {
            if let Some(p) = prev {
                self.nodes[p].class = Some(ORD)
            }
            self.nodes[id].prev = Some(ORD);
        } else if class == BIN {
            let mut child = id;
            let mut parent = self.nodes[id].parent;
            while let Some(p) = parent.filter(|p| {
                self.nodes[*p].parent.is_some()
                    && self.embellished(*p)
                    && (self.nodes[*p].kids.len() == 1 || !self.is(*p, "mrow") && self.core_child(*p) == child)
            }) {
                child = p;
                parent = self.nodes[p].parent;
            }
            if parent.is_some_and(|p| self.nodes[p].kids.last() == Some(&Some(child))) {
                self.nodes[id].class = Some(ORD)
            }
        }
        Some(id)
    }
}
