//! Group consecutive MathML atoms into editable delimiters, functions
//! and large operators. Operands borrow nodes from the presentation tree.
use super::{Error, Node, Result, Writer, accents};

const OP: i8 = 1;
const OPEN: i8 = 4;
const CLOSE: i8 = 5;
const INNER: i8 = 7;

/// The only element inside elements that just group.
pub(super) fn unwrap(mut n: &Node) -> &Node {
    while matches!(n.name(), "math" | "mrow" | "mstyle" | "mpadded") && n.children().len() == 1 {
        n = &n.children()[0]
    }
    n
}

fn script(n: &Node) -> bool {
    matches!(n.name(), "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover")
}

fn nucleus(n: &Node) -> &Node {
    let n = unwrap(n);
    if script(n) { n.children().first().map(unwrap).unwrap_or(n) } else { n }
}

fn big(n: &Node) -> bool {
    let base = nucleus(n);
    base.name() == "mo" && base.text().chars().count() == 1 && "∑∏∐∫∬∭⨌∮∯∰∱∲∳⋃⋂⋁⋀⨀⨁⨂⨄⨆".contains(base.text())
}

fn function(n: &Node, apply: bool) -> bool {
    let head = nucleus(n);
    let text = head.text();
    matches!(head.name(), "mi" | "mo")
        && (apply || head.tex.own == OP)
        && text.len() >= 2
        && text.bytes().all(|c| c.is_ascii_alphabetic())
}

fn empty(n: &Node) -> bool {
    n.name() == "mrow" && n.children().iter().all(empty)
}

/// The class of a sign by itself, not of an expression that holds one.
fn class(n: &Node) -> i8 {
    let n = unwrap(n);
    if n.name() == "mo" { n.tex.own } else { -1 }
}

/// Delimiters that grow with what they hold.
fn fences(node: &Node) -> Option<(&str, &[Node], &str)> {
    if node.name() != "mrow" || node.tex.own != INNER {
        return None;
    }
    let [first, inner @ .., last] = node.children() else { return None };
    (first.name() == "mo" && last.name() == "mo").then_some((first.text(), inner, last.text()))
}

/// A sign that grows between two parts of a delimited group. TeX leaves an
/// empty atom on both sides of it.
fn divides(inner: &[Node], i: usize) -> bool {
    inner[i].name() == "mo"
        && i.checked_sub(1).and_then(|p| inner.get(p)).is_some_and(empty)
        && inner.get(i + 1).is_some_and(empty)
}

// Sized TeX parentheses can delimit an entire term even when their
// presentation nodes are siblings. Pair once, from the inside out.
// Keep the row flat so unmatched atoms and deeply nested inputs cannot
// cause an unbounded allocation or recursive destruction.
#[derive(Clone, Copy)]
struct Atom<'a> {
    node: &'a Node,
    span: usize,
    /// One opens, minus one closes, until the row is paired.
    side: i8,
}

fn expand<'a>(out: &mut Vec<Atom<'a>>, row: &'a [Node]) {
    let start = out.len();
    for n in row {
        let own = n.tex.own;
        if n.name() == "mrow" && matches!(own, OPEN | CLOSE) {
            if empty(n) {
                continue;
            }
            let node = unwrap(n);
            if node.name() == "mo" {
                out.push(Atom { node, span: 1, side: if own == OPEN { 1 } else { -1 } });
                continue;
            }
        }
        if match n.name() {
            "math" => true,
            "mrow" => own != INNER,
            "mstyle" => n.attribute("displaystyle").is_none(),
            "mpadded" => !accents::padded(n),
            _ => false,
        } {
            expand(out, n.children())
        } else {
            out.push(Atom { node: n, span: 1, side: 0 })
        }
    }
    pair(&mut out[start..]);
}

fn pair(atoms: &mut [Atom<'_>]) {
    let mut opens = Vec::new();
    for i in 0..atoms.len() {
        match std::mem::take(&mut atoms[i].side) {
            1 => opens.push(i),
            -1 => {
                if let Some(j) = opens.pop() {
                    atoms[j].span = i + 1 - j
                }
            }
            _ => {}
        }
    }
}

impl Atom<'_> {
    fn class(&self) -> i8 {
        if self.span == 1 { class(self.node) } else { -1 }
    }
    fn separates(&self) -> bool {
        matches!(self.class(), 2 | 3 | 6)
    }
    fn depth(&self) -> i32 {
        match self.class() {
            OPEN => 1,
            CLOSE => -1,
            _ => 0,
        }
    }
}

fn bracketed(nodes: &[Atom<'_>]) -> Option<usize> {
    if nodes.first()?.depth() != 1 {
        return None;
    }
    let mut depth = 0i32;
    let mut at = 0;
    while let Some(atom) = nodes.get(at) {
        depth += atom.depth();
        at += atom.span;
        if depth == 0 {
            return Some(at);
        }
    }
    Some(nodes.len())
}

fn argument(nodes: &[Atom<'_>]) -> usize {
    let Some(head) = nodes.first().filter(|a| !a.separates()) else { return 0 };
    if let Some(size) = bracketed(nodes) {
        return size;
    }
    if head.span == 1 && unwrap(head.node).name() == "mi" {
        let rest = &nodes[1..];
        if let Some(size) = bracketed(rest) {
            return 1 + size;
        }
        if let Some(next) = rest.first().filter(|a| a.span > 1 || fences(a.node).is_some()) {
            return 1 + next.span;
        }
    }
    head.span
}

fn term(nodes: &[Atom<'_>]) -> usize {
    let mut depth = 0;
    let mut at = 0;
    while let Some(atom) = nodes.get(at).filter(|a| !a.separates()) {
        depth += atom.depth();
        if depth < 0 {
            break;
        }
        at += atom.span;
    }
    at
}

impl Writer {
    pub(super) fn row(&mut self, children: &[Node], display: bool) -> Result<()> {
        let mut nodes = Vec::with_capacity(children.len());
        expand(&mut nodes, children);
        self.emit(&nodes, display)
    }

    fn open(&mut self, left: &str, separator: Option<&str>, right: &str) -> Result<()> {
        self.out.push_str("<m:d><m:dPr>");
        self.value("begChr", left)?;
        if let Some(sep) = separator {
            self.value("sepChr", sep)?
        }
        self.value("endChr", right)?;
        self.out.push_str("</m:dPr>");
        Ok(())
    }

    fn emit(&mut self, mut row: &[Atom<'_>], display: bool) -> Result<()> {
        if self.depth >= 96 {
            return Err(Error::Limit("Office Math nesting"));
        }
        self.depth += 1;
        while let Some((atom, _)) = row.split_first() {
            let n = atom.node;
            let group = &row[..atom.span];
            row = &row[atom.span..];
            if atom.span > 1 {
                self.open(n.text(), None, group[atom.span - 1].node.text())?;
                self.out.push_str("<m:e>");
                self.emit(&group[1..atom.span - 1], display)?;
                self.out.push_str("</m:e></m:d>");
            } else if let Some((left, inner, right)) = fences(n) {
                let marks: Vec<_> = (0..inner.len()).filter(|i| divides(inner, *i)).collect();
                let sep = marks.first().map(|i| inner[*i].text());
                if marks.iter().any(|i| Some(inner[*i].text()) != sep) {
                    return Err(Error::Unsupported("mixed Office Math separators".into()));
                }
                self.open(left, sep, right)?;
                let mut at = 0;
                for end in marks.into_iter().chain([inner.len()]) {
                    self.out.push_str("<m:e>");
                    self.row(&inner[at..end], display)?;
                    self.out.push_str("</m:e>");
                    at = end + 1
                }
                self.out.push_str("</m:d>");
            } else if big(n) {
                let size = term(row);
                self.nary(n, &row[..size], display)?;
                row = &row[size..];
            } else {
                let apply = row.first().map(|a| a.node).is_some_and(|n| n.name() == "mo" && n.text() == "\u{2061}");
                if function(n, apply) {
                    if apply {
                        row = &row[1..]
                    }
                    let size = argument(row);
                    if size > 0 || apply {
                        self.out.push_str("<m:func><m:fName>");
                        self.expr(n, display)?;
                        self.out.push_str("</m:fName><m:e>");
                        self.emit(&row[..size], display)?;
                        self.out.push_str("</m:e></m:func>");
                        row = &row[size..];
                        continue;
                    }
                }
                self.expr(n, display)?;
            }
        }
        self.depth -= 1;
        Ok(())
    }

    fn nary(&mut self, n: &Node, body: &[Atom<'_>], display: bool) -> Result<()> {
        let n = unwrap(n);
        let base = nucleus(n);
        let c = n.children();
        let lower = matches!(n.name(), "msub" | "msubsup" | "munder" | "munderover").then(|| c.get(1)).flatten();
        let upper = match n.name() {
            "msup" | "mover" => c.get(1),
            "msubsup" | "munderover" => c.get(2),
            _ => None,
        };
        let under = if script(n) {
            matches!(n.name(), "munder" | "mover" | "munderover") && (display || !base.movable_limits())
        } else {
            !matches!(base.text().chars().next(), Some('∫'..='∳' | '⨋'..='⨜'))
        };
        self.out.push_str("<m:nary><m:naryPr>");
        self.value("chr", base.text())?;
        self.value("limLoc", if under { "undOvr" } else { "subSup" })?;
        if lower.is_none() {
            self.value("subHide", "1")?
        }
        if upper.is_none() {
            self.value("supHide", "1")?
        }
        self.out.push_str("</m:naryPr>");
        self.slot("sub", lower, false)?;
        self.slot("sup", upper, false)?;
        self.out.push_str("<m:e>");
        self.emit(body, display)?;
        self.out.push_str("</m:e></m:nary>");
        Ok(())
    }
}
