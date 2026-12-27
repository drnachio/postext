//! Siblings in order: enclosed lists, decimal commas, systems and spaces.
use super::{Last, Node, Writer, alone, any, barless, function, is_shape, relation, shape, sign, signs};

fn opens(s: &str) -> bool {
    matches!(s, "(" | "[" | "{" | "⟨" | "⌊" | "⌈")
}
fn closes(s: &str) -> bool {
    matches!(s, ")" | "]" | "}" | "⟩" | "⌋" | "⌉")
}
fn operator(n: &Node) -> bool {
    alone(n).name() == "mo"
}
/// Operators with their limits above and below in a display.
fn large(n: &Node) -> bool {
    matches!(alone(n).text(), "∑" | "∏" | "⋃" | "⋂")
}
/// Whether a quantity, and not a bare unit, starts at this node.
fn valued(n: &Node) -> bool {
    let n = alone(n);
    n.name() == "mn"
        || (n.name() == "msup" && n.children().first().is_some_and(valued))
        || (n.name() == "mtext" && n.text().trim_start().starts_with(|c: char| c.is_ascii_digit()))
}
/// The opening signs of enclosed lists. A list has two items or more, with
/// no comparison, no word and no other punctuation (3.5.1).
fn enclosed(nodes: &[Node]) -> Vec<usize> {
    let mut lists = Vec::new();
    // For each open sign, its place, its commas and whether it can be a list.
    let mut open: Vec<(usize, bool, bool)> = Vec::new();
    let spoils = |n: &Node| match n.name() {
        "mo" => matches!(n.text(), ";" | ":" | ".") || relation(n.text()).is_some(),
        "mtext" => n.text().chars().any(char::is_alphabetic) && !function(n.text()),
        _ => false,
    };
    let mut end = |open: &mut Vec<(usize, bool, bool)>| {
        if let Some((at, commas, plain)) = open.pop() {
            if commas && plain {
                lists.push(at)
            }
            if let Some(outer) = open.last_mut() {
                outer.2 &= plain
            }
        }
    };
    for (i, n) in nodes.iter().enumerate() {
        let text = if operator(n) { alone(n).text() } else { "" };
        if closes(text) {
            end(&mut open)
        } else if opens(text) {
            open.push((i, false, true))
        } else if let Some(list) = open.last_mut() {
            list.1 |= n.name() == "mo" && text == ",";
            list.2 &= !any(n, &spoils);
        }
    }
    while !open.is_empty() {
        end(&mut open)
    }
    lists.sort_unstable();
    lists
}
/// `{,}` is how TeX writes the comma of a decimal numeral.
fn decimal(n: &[Node]) -> bool {
    matches!(n, [a, comma, b, ..] if a.name() == "mn" && b.name() == "mn"
        && comma.name() == "mrow" && alone(comma).name() == "mo" && alone(comma).text() == ",")
}

impl Writer {
    pub fn sequence(&mut self, children: &[Node]) -> Option<()> {
        let lists = enclosed(children);
        let mut bar = false;
        let mut previous = None;
        let mut i = 0;
        while i < children.len() {
            let rest = &children[i..];
            let n = alone(&rest[0]);
            let before = i.checked_sub(1).map(|p| alone(&children[p]));
            i += 1;
            let next = children.get(i).map(alone);
            // Each row of a system carries its grouping signs (19.6).
            if n.name() == "mo"
                && let Some(left) = signs::enlarged(n.text())
                && !closes(n.text())
                && let Some(table) = next.filter(|n| n.name() == "mtable")
            {
                i += 1;
                let mut right = "";
                if let Some(end) = children.get(i).map(alone).filter(|n| n.name() == "mo" && !opens(n.text()))
                    && (closes(end.text()) || matches!(end.text(), "|" | "∣" | "∥" | "‖" | ""))
                {
                    right = signs::enlarged(end.text())?;
                    i += 1;
                }
                self.table(table, left, right)?;
                previous = Some("mtable");
                continue;
            }
            if is_shape(n) {
                self.draw_shape(n, before, next)?;
                previous = Some("shape");
                continue;
            }
            match n.name() {
                "mn" => {
                    let mut digits = n.text().to_owned();
                    while decimal(&children[i - 1..]) {
                        digits.push(',');
                        digits.push_str(children[i + 1].text());
                        i += 2;
                    }
                    match n.attribute("mathvariant") {
                        Some(face) => self.faced(face, &digits)?,
                        None => self.number(&digits)?,
                    }
                }
                "mo" => {
                    let text = n.text();
                    let (left, right) = (previous == Some("shape"), next.is_some_and(is_shape));
                    if (left || right) && self.shape_operator(text, left, right) {
                        if left && text == ":" && next.is_some_and(|n| n.name() == "mn") {
                            self.out.push('#');
                        }
                        previous = Some("mo");
                        continue;
                    }
                    match text {
                        "." if matches!(rest, [_, a, b, ..] if [a, b].iter().all(|n| operator(n) && alone(n).text() == ".")) =>
                        {
                            i += 2;
                            self.ellipsis("'''");
                        }
                        ":" if next.is_some_and(|n| n.name() == "mo" && n.text() == ":") => {
                            i += 1;
                            self.relate(";2"); // The proportion sign in two parts.
                        }
                        // The colon of a time is not the sign of a ratio.
                        ":" if next.is_some_and(|n| n.name() == "mn") && (previous != Some("mn") || i > 2) => {
                            self.punctuate("3");
                            self.out.push('#');
                        }
                        "|" => {
                            if bar {
                                self.close("\\");
                                bar = false;
                            } else {
                                // Side by side, two bars are not one double bar (24.1).
                                if self.out.ends_with('\\') {
                                    self.reach();
                                    self.out.push('"')
                                }
                                bar = children[i..]
                                    .iter()
                                    .map(alone)
                                    .take_while(|n| !closes(n.text()))
                                    .any(|n| n.name() == "mo" && n.text() == "|");
                                if bar { self.open("\\", false) } else { self.put("\\") }
                            }
                        }
                        // An invisible sign after the name of a function.
                        "⁡" => (),
                        _ if opens(text) => {
                            self.open(sign(text.chars().next()?)?, lists.binary_search(&(i - 1)).is_ok())
                        }
                        _ => self.operator(n, next)?,
                    }
                }
                // Without a bar only the parentheses of a binomial tell the
                // two parts from the line around them.
                _ if barless(n) && next.is_none_or(|n| n.text() != ")") => {
                    return None;
                }
                _ => self.visit(n)?,
            }
            if self.last == Last::Function {
                let next = children[i..].iter().map(alone).find(|n| n.text() != "⁡" && n.name() != "mstyle");
                let ends = |s: &str| closes(s) || matches!(s, "," | "." | ";") || (s == "|" && bar);
                if next.is_some_and(|n| !ends(n.text())) {
                    self.pause();
                    self.last = Last::Other;
                }
            }
            previous = Some(n.name());
        }
        Some(())
    }

    fn operator(&mut self, n: &Node, next: Option<&Node>) -> Option<()> {
        let text = n.text();
        if n.attribute("movablelimits") == Some("true") {
            return self.limits(text);
        }
        // The same two bars are a relation or the sides of a norm.
        if text == "∥" && n.tex.class != 3 {
            return self.symbol('‖', false);
        }
        if let Some(sign) = relation(text) {
            self.relate(sign);
            return Some(());
        }
        for c in text.chars() {
            self.symbol(c, next.is_some_and(valued))?
        }
        Some(())
    }
    /// An operator whose limits go above and below it.
    pub fn limits(&mut self, text: &str) -> Option<()> {
        self.operand();
        self.reach();
        for c in text.chars() {
            if c.is_whitespace() { self.out.push(' ') } else { signs::letter(c, &mut self.out)? }
        }
        self.thin = false;
        let name = text.chars().all(|c| c.is_ascii_alphabetic() || c.is_whitespace());
        self.last = if name { Last::Function } else { Last::Other };
        Some(())
    }

    pub fn visit(&mut self, node: &Node) -> Option<()> {
        let children = node.children();
        if let Some(sign) = shape(node) {
            self.operand();
            self.put(sign);
            return Some(());
        }
        match node.name() {
            "mrow" | "mstyle" | "mtd" | "mpadded" => self.sequence(children)?,
            "mphantom" => (),
            "mspace" => {
                if matches!(node.attribute("width"), Some("1em" | "2em")) {
                    if self.out.ends_with(' ') {
                        self.last = Last::Start
                    }
                    self.out.push(' ');
                    self.level.clear();
                } else {
                    self.thin = true
                }
            }
            "mn" | "mo" => self.sequence(std::slice::from_ref(node))?,
            "mi" => self.identifier(node)?,
            "mtext" => self.text(node.text())?,
            // The TeX limit override affects visual placement. The
            // transcription still follows the operator and its arguments.
            "msup" | "msub" if alone(&children[0]).text() == "∫" || large(&children[0]) => self.modified(node)?,
            "msubsup" if large(&children[0]) => self.modified(node)?,
            "munderover" if children[0].text() == "∫" => self.script(node)?,
            "msup" | "msub" | "msubsup" => self.script(node)?,
            "msqrt" | "mroot" => self.radical(node)?,
            "mfrac" => self.fraction(node)?,
            "mover" | "munder" | "munderover" => self.modified(node)?,
            "mtable" => self.table(node, "", "")?,
            "menclose" if node.attribute("notation") == Some("updiagonalstrike") => self.cancel(children)?,
            _ => return None,
        }
        Some(())
    }
}
