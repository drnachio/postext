//! Modified expressions, fractions, radicals, cancellation and rows.
use super::{Last, Node, Writer, alone, any, barless, function, relation};

/// The mark at one side of an expression, in one or more signs.
fn mark(n: &Node) -> Option<&'static str> {
    let n = alone(n);
    if n.name() != "mo" && n.text() != "_" {
        return None;
    }
    Some(match n.text() {
        "¯" | "―" | "‾" | "_" => ":",
        "^" => "_<",
        "ˇ" => "_%",
        "˙" => "*",
        "¨" => "**",
        "~" if n.attribute("stretchy") == Some("false") => "@:",
        "~" => "@,:",
        "⏞" => ".(",
        "⏟" => ".)",
        "→" => "$O",
        "←" => "$[33",
        "↔" => "$[33O",
        _ => return None,
    })
}
/// A combining mark that the code does not list has no agreed cells.
fn unknown(n: &Node) -> bool {
    matches!(alone(n).text(), "˘" | "´" | "`" | "˚")
}
/// The order of a fraction. One inside a script does not count (13.1).
fn nested(n: &Node) -> usize {
    let add = usize::from(n.name() == "mfrac" && !barless(n));
    let inner = if matches!(n.name(), "msup" | "msub" | "msubsup") { &n.children()[..1] } else { n.children() };
    add + inner.iter().map(nested).max().unwrap_or_default()
}
/// Whether a part of a fraction holds only units, as in km/h.
fn measure(n: &Node) -> bool {
    let n = alone(n);
    match n.name() {
        "mtext" => n.text().chars().any(char::is_alphabetic) && !function(n.text()) || n.text() == "min",
        "msup" | "mstyle" | "mrow" | "menclose" => n.children().iter().any(measure) && !any(n, &|n| n.name() == "mi"),
        _ => false,
    }
}

impl Writer {
    pub fn fraction(&mut self, node: &Node) -> Option<()> {
        let children = node.children();
        if barless(node) {
            // Only a binomial inside its own parentheses has a notation.
            if self.last != Last::Open || !self.out.ends_with('(') {
                return None;
            }
            self.visit(&children[0])?;
            self.put("%");
            return self.visit(&children[1]);
        }
        // A numeral and its fraction have their own indicators (13.4).
        let digits = |n: &Node| alone(n).name() == "mn";
        let mixed = self.last == Last::Number
            && !self.thin
            && self.level == self.scripts
            && self.out.ends_with(|c: char| c.is_ascii_digit())
            && children.iter().all(digits);
        if mixed {
            self.put("_")
        }
        // Capitals alone can be the dimensions of a quantity.
        let after = matches!(self.last, Last::Number | Last::Close);
        let lower = |n: &Node| n.name() == "mtext" && n.text().chars().any(char::is_lowercase);
        let units = children.iter().all(measure) && (after || any(node, &lower));
        if units && after {
            self.space()
        }
        self.operand();
        let prefix = ",".repeat(nested(node) - 1);
        for (part, bar) in children.iter().zip(["?", "/"]) {
            self.put(&format!("{prefix}{bar}"));
            self.last = if units { Last::Link } else { Last::Start };
            self.visit(part)?;
        }
        self.put(&format!("{}{prefix}#", if mixed { "_" } else { "" }));
        self.last = Last::Close;
        Some(())
    }

    pub fn radical(&mut self, node: &Node) -> Option<()> {
        let children = node.children();
        let order = ".".repeat(self.roots);
        self.operand();
        self.roots += 1;
        let body = if node.name() == "mroot" {
            self.put("<");
            self.visit(&children[1])?;
            &children[..1]
        } else {
            children
        };
        self.put(&format!("{order}>"));
        self.last = Last::Start;
        self.sequence(body)?;
        self.put(&format!("{order}]"));
        self.last = Last::Close;
        self.roots -= 1;
        Some(())
    }

    /// The spaces of an abbreviation stay outside the indicators (10.6.1).
    pub fn cancel(&mut self, children: &[Node]) -> Option<()> {
        let unit = children.iter().any(measure);
        if unit && matches!(self.last, Last::Number | Last::Close) {
            self.space()
        }
        self.operand();
        let before = self.last;
        self.put("[");
        self.last = if unit && before != Last::Start { Last::Link } else { Last::Start };
        self.sequence(children)?;
        let after = self.last;
        self.put("]");
        if after == Last::Unit {
            self.last = after
        }
        Some(())
    }

    /// The five steps of 15.2.1, with every order of modifier below the
    /// expression before those above it (15.3, 15.4).
    pub fn modified(&mut self, node: &Node) -> Option<()> {
        let (mut under, mut over) = (Vec::new(), Vec::new());
        let mut base = node;
        while (std::ptr::eq(base, node) || !base.name().starts_with("ms")) && base.children().len() > 1 {
            let children = base.children();
            match base.name() {
                "mover" | "msup" => over.insert(0, &children[1]),
                "munder" | "msub" => under.insert(0, &children[1]),
                "munderover" | "msubsup" => {
                    under.insert(0, &children[1]);
                    over.insert(0, &children[2]);
                }
                _ => break,
            }
            base = alone(&children[0]);
        }
        // A style around one sign, as the arrows of a reaction have.
        if let Some(only) = Some(base).filter(|n| n.name() == "mstyle" && n.children().len() == 1) {
            base = alone(&only.children()[0]);
        }
        if under.iter().chain(&over).any(|n| unknown(n)) {
            return None;
        }
        // An arrow or an equals sign with a label is still a comparison.
        let compares = base.name() == "mo" && relation(base.text()).is_some();
        if compares {
            self.space()
        } else {
            self.operand()
        }

        // A bar at one side of a letter or digit is contracted (15.2.2).
        let small = matches!(base.name(), "mi" | "mn") && base.text().chars().count() == 1;
        if let ([], [only]) | ([only], []) = (&under[..], &over[..])
            && small
            && mark(only) == Some(":")
        {
            self.visit(base)?;
            self.out.push_str(if over.is_empty() { "%:" } else { ":" });
            self.last = Last::Other;
            return Some(());
        }
        if !self.scripts.is_empty() && !self.out.ends_with(&*self.scripts) {
            self.level.clear(); // Restate the level (15.7).
        }
        self.reach();
        self.out.push('"');
        self.last = Last::Start;
        if compares {
            self.out.push_str(match base.text() {
                "→" => "$33O", // Only an arrow by itself is contracted (22.1).
                text => relation(text)?,
            });
        } else if base.name() == "mo" {
            self.limits(base.text())?;
        } else {
            self.visit(base)?;
        }
        let kind = self.last;
        for (side, marks) in [('%', under), ('<', over)] {
            for (order, n) in marks.into_iter().enumerate() {
                self.put(&String::from(side).repeat(order + 1));
                self.last = Last::Start;
                if let Some(sign) = mark(n) { self.out.push_str(sign) } else { self.visit(n)? }
            }
        }
        self.put("]");
        if compares {
            self.pause()
        } else if kind == Last::Function {
            self.last = kind
        }
        Some(())
    }

    pub fn table(&mut self, node: &Node, left: &str, right: &str) -> Option<()> {
        for (r, row) in node.children().iter().enumerate() {
            if r != 0 || !matches!(self.last, Last::Start | Last::Open) {
                self.space()
            }
            self.put(left);
            self.last = Last::Open;
            for (i, cell) in row.children().iter().enumerate() {
                if i != 0 {
                    self.space();
                    self.last = Last::Open;
                }
                if cell.children().is_empty() {
                    self.out.push_str("  ");
                } else {
                    self.visit(cell)?;
                }
            }
            if !right.is_empty() {
                self.tighten();
                self.put(right)
            }
        }
        self.last = Last::Table;
        Some(())
    }
}
