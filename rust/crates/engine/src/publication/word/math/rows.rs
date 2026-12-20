//! Group consecutive MathML atoms into editable delimiters, functions
//! and large operators. Operands borrow nodes from the presentation tree.
use super::{Error, Node, Result, Writer, accents};
use crate::math::Fence;

pub(super) fn unwrap(mut n: &Node) -> &Node {
    while matches!(n.name(), "math" | "mrow" | "mstyle") && n.children().len() == 1 {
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
    (apply || head.operator_name()) && head.text().len() >= 2 && head.text().bytes().all(|c| c.is_ascii_alphabetic())
}

fn fences(node: &Node) -> Option<(&str, &[Node], &str)> {
    if node.name() != "mrow" {
        return None;
    }
    let [first, inner @ .., last] = node.children() else { return None };
    let (a, b) = (unwrap(first), unwrap(last));
    if a.name() != "mo"
        || b.name() != "mo"
        || a.attribute("stretchy") == Some("false")
        || b.attribute("stretchy") == Some("false")
    {
        return None;
    }
    if a.fence == Fence::Left && b.fence == Fence::Right {
        return Some((a.text(), inner, b.text()));
    }
    // A sized operator is paired by its explicit TeX class. A binomial
    // uses two ordinary sized parentheses around its rule-less fraction.
    if (a.attribute("minsize").is_some() || b.attribute("minsize").is_some())
        && !matches!(inner,[one] if one.name()=="mfrac"&&one.attribute("linethickness")==Some("0"))
    {
        return None;
    }
    let sides = a.fence_depth() == 1 && (b.fence_depth() == -1 || b.text().is_empty())
        || a.text().is_empty() && b.fence_depth() == -1
        || a.text() == b.text() && matches!(a.text(), "|" | "‖" | "∣" | "∥" | "");
    sides.then_some((a.text(), inner, b.text()))
}

// Sized TeX parentheses can delimit an entire term even when their
// presentation nodes are siblings. Pair once, from the inside out.
// Keep the row flat so unmatched atoms and deeply nested inputs cannot
// cause an unbounded allocation or recursive destruction.
#[derive(Clone, Copy)]
struct Atom<'a> {
    node: &'a Node,
    span: usize,
}

fn expand<'a>(out: &mut Vec<Atom<'a>>, row: &'a [Node]) {
    for n in row {
        if match n.name() {
            "math" => true,
            "mrow" => fences(n).is_none(),
            "mstyle" => n.attribute("displaystyle").is_none(),
            "mpadded" => !accents::padded(n),
            _ => false,
        } {
            expand(out, n.children())
        } else {
            out.push(Atom { node: n, span: 1 })
        }
    }
}

fn pair(atoms: &mut [Atom<'_>]) {
    let mut opens = Vec::new();
    for i in 0..atoms.len() {
        match atoms[i].node.fence {
            Fence::Open => opens.push(i),
            Fence::Close => {
                if let Some(j) = opens.pop() {
                    atoms[j].span = i + 1 - j
                }
            }
            _ => {}
        }
    }
}

fn bracketed(nodes: &[Atom<'_>]) -> Option<usize> {
    let head = nodes.first()?;
    if head.span > 1 {
        return Some(head.span);
    }
    if head.node.fence_depth() != 1 {
        return None;
    }
    let mut depth = 0i32;
    let mut at = 0;
    while let Some(atom) = nodes.get(at) {
        if atom.span == 1 {
            depth += i32::from(atom.node.fence_depth())
        }
        at += atom.span;
        if depth == 0 {
            return Some(at);
        }
    }
    Some(nodes.len())
}

fn argument(nodes: &[Atom<'_>]) -> usize {
    let Some((head, rest)) = nodes.split_first() else { return 0 };
    if let Some(size) = bracketed(nodes) {
        return size;
    }
    if head.node.separates_terms() {
        return 0;
    }
    if head.node.name() == "mi" {
        if let Some(size) = bracketed(rest) {
            return 1 + size;
        }
        if rest.first().is_some_and(|a| fences(a.node).is_some()) {
            return 2;
        }
    }
    1
}

fn term(nodes: &[Atom<'_>]) -> usize {
    let mut depth = 0;
    let mut at = 0;
    while let Some(atom) = nodes.get(at) {
        if atom.span == 1 {
            if atom.node.separates_terms() {
                return at;
            }
            depth += i32::from(atom.node.fence_depth());
            if depth < 0 {
                return at;
            }
        }
        at += atom.span;
    }
    at
}

impl Writer {
    pub(super) fn row(&mut self, children: &[Node], display: bool) -> Result<()> {
        let mut nodes = Vec::with_capacity(children.len());
        expand(&mut nodes, children);
        pair(&mut nodes);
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
                let mid = |n: &Node| n.fence == Fence::Middle;
                let sep = inner.iter().find(|c| mid(c)).map(Node::text);
                if inner.iter().any(|c| mid(c) && Some(c.text()) != sep) {
                    return Err(Error::Unsupported("mixed Office Math separators".into()));
                }
                self.open(left, sep, right)?;
                for part in inner.split(mid) {
                    self.out.push_str("<m:e>");
                    self.row(part, display)?;
                    self.out.push_str("</m:e>");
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
