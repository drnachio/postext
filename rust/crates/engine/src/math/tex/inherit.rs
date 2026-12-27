//! Values an element takes from its ancestors. Style, script level and the
//! accent of a limit decide sizes and which attributes are redundant.
use super::{
    classes::only,
    tree::{Id, Tree, Val, arity, is, token},
};

/// Attribute, element that set it and its value.
type Passed = Vec<(&'static str, &'static str, Val)>;

fn takes(kind: &str, key: &str) -> bool {
    match key {
        "mathbackground" | "mathcolor" | "mathsize" | "dir" => true,
        "mathvariant" => token(kind),
        "columnalign" | "rowalign" => matches!(kind, "mtable" | "mtr" | "mlabeledtr" | "mtd"),
        "movablelimits" => kind == "mo",
        "width" | "height" | "depth" => matches!(kind, "mpadded" | "mspace"),
        _ => false,
    }
}
fn with(list: &Passed, key: &'static str, kind: &'static str, value: Val) -> Passed {
    let mut next = list.clone();
    match next.iter_mut().find(|p| p.0 == key) {
        Some(slot) => (slot.1, slot.2) = (kind, value),
        None => next.push((key, kind, value)),
    }
    next
}
fn accent(c: char) -> bool {
    matches!(c as u32, 0x5e | 0x60 | 0x7e | 0xa8 | 0xaf | 0xb4 | 0x2c6 | 0x2c7 | 0x2c9..=0x2cb | 0x2d8..=0x2da | 0x2dc
        | 0x300..=0x304 | 0x306..=0x308 | 0x30a | 0x30c | 0x20d7 | 0x20db | 0x20dc | 0x2192)
}
fn split(v: Option<&Val>) -> Vec<String> {
    v.map(|v| v.to_string().split_whitespace().map(str::to_owned).collect()).unwrap_or_default()
}

impl Tree {
    pub fn spread(&mut self, id: Id, passed: &Passed, display: bool, level: f64, prime: bool) {
        let kind = self.kind(id);
        if kind == "MathChoice" {
            let at = if display { 0 } else { level.clamp(0., 2.) as usize + 1 };
            let child = self.kid(id, at).unwrap_or_else(|| self.node("mrow", &[]));
            self.replace(child, id);
            return self.spread(child, passed, display, level, prime);
        }
        for (key, from, value) in passed {
            let own = *from == "mstyle"
                && (kind == "mpadded" && matches!(*key, "width" | "height" | "depth" | "lspace" | "voffset")
                    || kind == "mtable" && matches!(*key, "width" | "height" | "depth" | "align"));
            if takes(kind, key) && !own {
                self.inherit(id, key, value.clone())
            }
        }
        if self.explicit(id, "displaystyle").is_none() {
            self.inherit(id, "displaystyle", display.into())
        }
        if self.explicit(id, "scriptlevel").is_none() {
            self.inherit(id, "scriptlevel", level.into())
        }
        if prime {
            self.nodes[id].mark.cramped = true
        }
        if let Some(n) = arity(kind).filter(|n| *n > 1) {
            self.nodes[id].kids.truncate(n);
            while self.nodes[id].kids.len() < n {
                let row = self.node("mrow", &[]);
                self.append(id, row)
            }
        }
        self.children(id, kind, passed, display, level, prime);
        match kind {
            "mi" => {
                let mut c = self.nodes[id].text.chars();
                let single = c.next().is_some()
                    && c.all(
                        |c| matches!(c as u32, 0x300..=0x36f | 0x1ab0..=0x1abe | 0x1dc0..=0x1dff | 0x20d0..=0x20ef),
                    );
                if single && !passed.iter().any(|p| p.0 == "mathvariant") {
                    self.inherit(id, "mathvariant", "italic".into())
                }
            }
            "mo" => {
                self.settle(id);
                self.scriptlike(id);
                let base = |t: &Self, p: Id| t.kid(p, 0).and_then(|b| t.core(b)) == Some(id);
                if self.parent(id).is_some_and(|p| self.is(p, "munderover") && !base(self, p))
                    && only(&self.nodes[id].text).is_some_and(accent)
                {
                    self.nodes[id].mark.accent = true
                }
            }
            _ => {}
        }
    }
    fn all(&mut self, id: Id, passed: &Passed, display: bool, level: f64, prime: bool) {
        let mut i = 0;
        while let Some(k) = self.nodes[id].kids.get(i).copied() {
            if let Some(k) = k {
                self.spread(k, passed, display, level, prime)
            }
            i += 1;
        }
    }
    fn at(&mut self, id: Id, i: usize, passed: &Passed, display: bool, level: f64, prime: bool) {
        if let Some(k) = self.kid(id, i) {
            self.spread(k, passed, display, level, prime)
        }
    }
    fn children(
        &mut self,
        id: Id,
        kind: &'static str,
        passed: &Passed,
        mut display: bool,
        mut level: f64,
        mut prime: bool,
    ) {
        match kind {
            "mstyle" => {
                if let Some(v) = self.explicit(id, "scriptlevel") {
                    let s = v.to_string();
                    let n: f64 = s.trim().parse().unwrap_or(0.);
                    level = if s.trim_start().starts_with(['+', '-']) { level + n } else { n };
                    prime = false;
                }
                if let Some(v) = self.explicit(id, "displaystyle") {
                    display = *v == Val::Flag(true);
                    prime = false;
                }
                if let Some(v) = self.explicit(id, "data-cramped") {
                    prime = v.on()
                }
                let mut next = passed.clone();
                for (k, v) in self.nodes[id].attrs.clone() {
                    if !matches!(k, "displaystyle" | "scriptlevel" | "style") {
                        next = with(&next, k, kind, v)
                    }
                }
                self.all(id, &next, display, level, prime)
            }
            "mfrac" => {
                if !display || level > 0. {
                    level += 1.
                }
                self.at(id, 0, passed, false, level, prime);
                self.at(id, 1, passed, false, level, true);
            }
            "msqrt" => self.all(id, passed, display, level, true),
            "mroot" => {
                self.at(id, 0, passed, display, level, true);
                self.at(id, 1, passed, false, level + 2., prime);
            }
            "mmultiscripts" => self.corners(id, passed, display, level, prime),
            "mtable" => {
                level = self.nodes[id].mark.level.filter(|n| *n != 0.).unwrap_or(level);
                display = self.explicit(id, "displaystyle").is_some_and(Val::on);
                let align = self.explicit(id, "columnalign").or_else(|| self.inherited(id, "columnalign"));
                let next = with(passed, "columnalign", kind, align.cloned().unwrap_or_else(|| "center".into()));
                let next = with(&next, "rowalign", kind, "baseline".into());
                let prime = self.explicit(id, "data-cramped").is_some_and(Val::on);
                self.all(id, &next, display, level, prime)
            }
            "mtr" | "mlabeledtr" => {
                let align = self.explicit(id, "columnalign").or_else(|| self.inherited(id, "columnalign"));
                let mut names = split(align);
                if kind == "mlabeledtr" {
                    names.insert(0, "right".into())
                }
                let mut names = names.into_iter();
                let mut next = with(passed, "columnalign", kind, "center".into());
                for k in self.kids(id) {
                    if let Some(n) = names.next() {
                        next = with(&next, "columnalign", kind, n.into())
                    }
                    self.spread(k, &next, display, level, prime)
                }
            }
            _ if is(kind, "msubsup") => {
                self.at(id, 0, passed, display, level, prime);
                self.at(id, 1, passed, false, level + 1., prime || kind != "msup");
                self.at(id, 2, passed, false, level + 1., prime);
            }
            _ if is(kind, "munderover") => {
                let over = if kind == "mover" { 1 } else { 2 };
                self.at(id, 0, passed, display, level, prime || self.kid(id, over).is_some());
                let core = self.kid(id, 0).map(|b| self.core_or_self(b));
                let force = !display && core.is_some_and(|c| self.flag(c, "movablelimits"));
                for i in 1..=2 {
                    let accent = if i == over { "accent" } else { "accentunder" };
                    let next = |t: &Self| if force || !t.flag(id, accent) { level + 1. } else { level };
                    let Some(k) = self.kid(id, i) else { continue };
                    self.spread(k, passed, false, next(self), prime || i != over);
                    if self.explicit(id, accent).is_none()
                        && let Some(core) = self.kid(id, i).and_then(|k| self.core(k))
                    {
                        let on = self.flag(core, "accent");
                        self.inherit(id, accent, on.into());
                        if on {
                            let level = next(self);
                            self.at(id, i, &vec![], display, level, prime)
                        }
                    }
                }
            }
            _ => self.all(id, passed, display, level, prime),
        }
    }
    fn corners(&mut self, id: Id, passed: &Passed, display: bool, level: f64, prime: bool) {
        self.at(id, 0, passed, display, level, prime);
        let (mut i, mut n, mut before) = (1, 0, false);
        while i < self.nodes[id].kids.len() {
            if self.kid(id, i).is_some_and(|k| self.kind(k) == "mprescripts") {
                if !before && i % 2 == 0 {
                    let row = self.node("mrow", &[]);
                    self.nodes[row].parent = Some(id);
                    self.nodes[id].kids.insert(i, Some(row));
                    i += 1;
                }
                before = true;
            } else {
                self.at(id, i, passed, false, level + 1., prime || n % 2 == 0);
                n += 1;
            }
            i += 1;
        }
        if self.nodes[id].kids.len() % 2 == usize::from(before) {
            let row = self.node("mrow", &[]);
            self.append(id, row);
            self.spread(row, passed, false, level + 1., prime);
        }
    }
    // Primes and quotes next to a base take no operator space.
    fn scriptlike(&mut self, id: Id) {
        let text = &self.nodes[id].text;
        let raised = |c: char| {
            matches!(c as u32, 0x22 | 0x27 | 0x2a | 0x60 | 0xaa | 0xb0 | 0xb2..=0xb4 | 0xb9 | 0xba | 0x2018..=0x201f
                | 0x2032..=0x2037 | 0x2057 | 0x2070 | 0x2071 | 0x2074..=0x207f | 0x2080..=0x208e)
        };
        if text.is_empty() || !text.chars().all(raised) {
            return;
        }
        let mut top = id;
        while let Some(p) = self.nodes[top].parent.filter(|p| self.kind(*p) != "math" && self.core(*p) == Some(id)) {
            top = p
        }
        let above = self.parent(top);
        if above.is_none_or(|p| !self.is(p, "msubsup") || self.kind(p) == "msub") {
            self.inherit(id, "lspace", 0_f64.into());
            self.inherit(id, "rspace", 0_f64.into());
        } else {
            self.nodes[id].mark.raised = true
        }
    }
}
