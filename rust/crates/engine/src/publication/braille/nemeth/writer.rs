//! The state of a transcription. Level indicators, spaces and the numeric
//! indicator depend on what is already written, not on the tree.
use super::{Node, alone, any, relation, signs, text::typeform};

/// What the last sign was, for the spaces and indicators of the next one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Last {
    #[default]
    Start,
    Open,
    Close,
    Number,
    /// Digits below a letter without a level indicator.
    Subscript,
    Letter,
    Word,
    /// An abbreviation of measurement.
    Unit,
    /// A slash or dot between two units.
    Link,
    Function,
    Operation,
    Ellipsis,
    Table,
    Other,
}

#[derive(Default)]
pub(super) struct Writer {
    pub out: String,
    /// The level the next sign belongs to.
    pub scripts: String,
    /// The level in effect at the end of the output (14.8).
    pub level: String,
    pub last: Last,
    /// A thin space of the print since the last sign.
    pub thin: bool,
    pub roots: usize,
    /// For each open grouping sign, whether it holds an enclosed list.
    pub lists: Vec<bool>,
    /// The tree of a chemical formula, with element symbols.
    pub chemical: bool,
}

/// The chemistry notation puts each count on an invisible letter.
pub(super) fn phantom(node: &Node) -> bool {
    any(node, &|n| n.name() == "mphantom") && !any(node, &|n| n.name() == "mn")
}

impl Writer {
    pub fn new(root: &Node) -> Self {
        let chemical = any(root, &|n| {
            matches!(n.name(), "msub" | "msup" | "msubsup") && n.children().first().is_some_and(phantom)
        });
        Self { chemical, ..Self::default() }
    }

    /// Return to the level of the next sign (14.9.1, 14.9.5).
    pub fn reach(&mut self) {
        if self.level != self.scripts {
            self.out.push_str(if self.scripts.is_empty() { "\"" } else { &self.scripts });
            self.level.clone_from(&self.scripts);
        }
    }
    pub fn put(&mut self, s: &str) {
        self.reach();
        self.out.push_str(s);
        self.last = Last::Other;
        self.thin = false;
    }
    fn blank(&mut self) {
        if !self.out.is_empty() && !self.out.ends_with(' ') {
            self.out.push(' ')
        }
    }
    /// A space ends the level in effect (14.8.3, 14.8.7).
    pub fn space(&mut self) {
        self.blank();
        self.level.clear();
    }
    /// The space after a function name, a comparison or an ellipsis
    /// keeps or restores the level (14.8.4, 14.8.6, 14.8.7).
    pub fn pause(&mut self) {
        self.blank();
        self.level.clone_from(&self.scripts);
        self.thin = false;
    }
    /// Space an operand from the unit or system before it (10.6.1).
    pub fn operand(&mut self) {
        if matches!(self.last, Last::Unit | Last::Table) {
            self.space()
        }
    }
    /// An ellipsis touches the comma or grouping sign after it.
    pub fn tighten(&mut self) {
        if self.last == Last::Ellipsis && self.out.ends_with(' ') {
            self.out.pop();
        }
    }

    pub fn number(&mut self, digits: &str) -> Option<()> {
        if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | ' ')) {
            return None;
        }
        let same = self.level == self.scripts;
        if self.last == Last::Number && same && self.out.ends_with(|c: char| c.is_ascii_digit() || c == '.') {
            // A numeral in short segments (3.4.3).
            if self.thin {
                self.out.push(' ')
            }
        } else {
            if self.last == Last::Word {
                self.space()
            }
            self.operand();
            // A digit after a letter would be its subscript (24.1).
            if same && matches!(self.last, Last::Letter | Last::Subscript) && !self.out.ends_with(' ') {
                self.out.push('"')
            }
            self.reach();
            if self.introduces() {
                self.out.push('#')
            }
        }
        self.out.push_str(digits);
        self.last = Last::Number;
        self.thin = false;
        Some(())
    }
    /// A numeral in a typeform always has its indicator (7.2.2).
    pub fn faced(&mut self, face: &str, digits: &str) -> Option<()> {
        if self.last == Last::Word {
            self.space()
        }
        self.operand();
        self.put(typeform(face)?);
        self.out.push('#');
        self.out.push_str(digits);
        self.last = Last::Number;
        Some(())
    }
    /// Digits printed above or below the line inside a text.
    pub fn raised(&mut self, side: char, cell: char) {
        let kind = self.last;
        if side == ';'
            && self.scripts.is_empty()
            && self.level.is_empty()
            && matches!(kind, Last::Letter | Last::Subscript)
        {
            self.out.push(cell); // 14.6
            self.last = Last::Subscript;
            return;
        }
        self.scripts.push(side);
        self.put(cell.encode_utf8(&mut [0; 4]));
        self.scripts.pop();
        self.last = match kind {
            Last::Number | Last::Unit | Last::Close => kind,
            _ => Last::Other,
        };
    }
    /// A simple fraction in one character of the print.
    pub fn vulgar(&mut self, parts: &str) {
        let mixed = self.last == Last::Number && !self.thin && self.level == self.scripts && !self.out.ends_with(' ');
        self.operand();
        let mark = if mixed { "_" } else { "" };
        self.put(&format!("{mark}?{parts}{mark}#"));
        self.last = Last::Close;
    }
    /// An opening quotation mark touches the sign after it.
    pub fn quote(&mut self) {
        self.operand();
        let after = !self.out.is_empty() && !self.out.ends_with(' ');
        self.put(if after { "_8" } else { "8" });
        self.last = Last::Open;
    }
    /// Whether a numeral here needs its indicator (3.3, 3.4.1).
    fn introduces(&self) -> bool {
        let s = self.out.strip_suffix('"').unwrap_or(&self.out);
        let s = s.strip_suffix('-').unwrap_or(s);
        if s.ends_with(", ") && self.lists.last() == Some(&true) {
            return false; // An item of an enclosed list (3.5.2).
        }
        s.is_empty()
            || s.ends_with([' '])
            || s.ends_with(",(")
            || s.ends_with(",\\")
            || s.ends_with("@#")
            || s.ends_with(".#")
            || s.ends_with("@,S")
            || s.ends_with("@,P")
            || (self.last == Last::Open && s.ends_with('8')) // An opening quotation mark.
    }

    pub fn relate(&mut self, sign: &str) {
        if self.last != Last::Open {
            // The blank of an alignment stays before the sign.
            if self.out.ends_with(' ') && self.last == Last::Start {
                self.out.push(' ')
            }
            self.space();
        }
        self.put(sign);
        self.pause();
    }
    pub fn ellipsis(&mut self, cells: &str) {
        if self.last != Last::Open && !self.out.ends_with('[') {
            self.blank();
        }
        self.put(cells);
        self.pause();
        self.last = Last::Ellipsis;
    }
    /// Words and abbreviations take literary punctuation (8.3.2, 10.4).
    fn literary(&self) -> bool {
        matches!(self.last, Last::Word | Last::Unit) && self.level == self.scripts
    }
    pub fn comma(&mut self) {
        self.tighten();
        if self.scripts.is_empty() {
            self.out.push(if self.literary() { '1' } else { ',' });
            self.out.push(' ');
            self.level.clear();
        } else {
            // The contraction for a comma and its space (14.7).
            self.put("[");
        }
        self.last = Last::Other;
        self.thin = false;
    }
    pub fn punctuate(&mut self, cell: &str) {
        self.tighten();
        if !self.literary() {
            // The indicator returns to the baseline (14.8.2).
            self.out.push_str(&self.scripts);
            self.out.push('_');
            self.level.clear();
        }
        self.out.push_str(cell);
        self.last = Last::Other;
        self.thin = false;
    }
    pub fn open(&mut self, sign: &str, list: bool) {
        self.operand();
        self.put(sign);
        self.lists.push(list);
        self.last = Last::Open;
    }
    pub fn close(&mut self, sign: &str) {
        self.tighten();
        self.put(sign);
        self.lists.pop();
        self.last = Last::Close;
    }
    /// A sign of operation. `valued` tells that a number follows it.
    pub fn operate(&mut self, c: char, valued: bool) -> Option<()> {
        let sign = signs::sign(c)?;
        let dot = matches!(c, '⋅' | '·' | '∙' | '•');
        if self.last == Last::Unit {
            if c == '/' || (dot && !valued) {
                self.put(sign);
                self.last = Last::Link;
                return Some(());
            }
            self.space();
        } else if self.last == Last::Operation && c != '/' {
            self.reach();
            self.out.push('"'); // Side by side, not one above the other (24.1).
        }
        self.put(sign);
        self.last = if c == '/' { Last::Other } else { Last::Operation };
        Some(())
    }
    /// The hollow dot of a degree is at the superscript level (23.10).
    pub fn degree(&mut self) {
        self.reach();
        self.level.push('^');
        self.out.push_str(&self.level);
        self.out.push_str(".*");
        self.last = Last::Other;
        self.thin = false;
    }

    pub fn script(&mut self, node: &Node) -> Option<()> {
        let children = node.children();
        let base = &children[0];
        let hidden = phantom(base);
        let before = self.last;
        if hidden || (matches!(base.name(), "mrow" | "mi") && base.children().is_empty() && base.text().is_empty()) {
            // A left script, or a count of the chemistry notation.
            if self.level != self.scripts {
                self.reach()
            }
        } else {
            self.visit(base)?
        }
        let kind = if hidden { before } else { self.last };
        let mut upper = (node.name() != "msub").then(|| std::slice::from_ref(children.last().unwrap()));
        // Primes come before any other script (14.12).
        if let Some([only]) = upper {
            let inner = if only.name() == "mrow" { only.children() } else { std::slice::from_ref(only) };
            let primes = inner.iter().take_while(|n| n.text().starts_with('′')).count();
            for n in &inner[..primes] {
                self.put(&"'".repeat(n.text().chars().count()));
            }
            if primes > 0 {
                upper = Some(&inner[primes..]).filter(|rest| !rest.is_empty());
            }
        }
        if node.name() != "msup" {
            let lower = alone(match alone(&children[1]) {
                n if n.name() == "mpadded" && n.children().len() == 1 => &n.children()[0],
                n => n,
            });
            // Conditions of 14.6 for digits without the indicator.
            let lettered = match kind {
                Last::Letter => alone(base).name() == "mi" || hidden,
                Last::Function => true,
                _ => kind == Last::Other && alone(base).name() == "mi" && self.out.ends_with('\''),
            };
            if self.scripts.is_empty()
                && self.level.is_empty()
                && lettered
                && lower.name() == "mn"
                && lower.text().bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b','))
            {
                if let Some(face) = lower.attribute("mathvariant") {
                    self.out.push_str(typeform(face)?);
                    self.out.push('#');
                }
                self.out.push_str(lower.text());
                self.last = Last::Subscript;
                if upper.is_none() {
                    if kind == Last::Function {
                        self.last = kind
                    }
                    return Some(());
                }
            } else {
                self.shift(';', &children[1..2])?;
            }
        }
        if let Some(nodes) = upper {
            self.shift('^', nodes)?;
        }
        self.last = match kind {
            Last::Number | Last::Unit | Last::Function | Last::Close => kind,
            _ => Last::Other,
        };
        self.thin = false;
        Some(())
    }
    fn shift(&mut self, indicator: char, nodes: &[Node]) -> Option<()> {
        let (start, level, last) = (self.out.len(), self.level.clone(), self.last);
        self.scripts.push(indicator);
        self.out.push_str(&self.scripts);
        let empty = self.out.len();
        self.level.clone_from(&self.scripts);
        self.last = Last::Start;
        // A comparison sign by itself touches the indicator (21.13).
        match nodes {
            [only] if alone(only).name() == "mo" && relation(alone(only).text()).is_some() => {
                self.put(relation(alone(only).text())?)
            }
            _ => self.sequence(nodes)?,
        }
        self.scripts.pop();
        if self.out.len() == empty {
            // Nothing is printed there.
            self.out.truncate(start);
            self.level = level;
            self.last = last;
        }
        Some(())
    }
}
