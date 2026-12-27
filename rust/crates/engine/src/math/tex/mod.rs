//! TeX to a presentation tree. Follows MathJax step by step, so a formula
//! has the same elements, attributes and atom classes in both engines.
mod balance;
mod bars;
mod chem;
mod classes;
mod color;
mod commands;
mod data;
mod define;
mod environments;
mod filter;
mod inherit;
mod items;
mod keys;
mod mathtools;
mod packages;
mod parser;
mod proofs;
mod source;
mod tables;
mod tags;
mod text;
mod tree;
mod units;

use super::{Node, Tex};
use crate::Result;
use parser::bad;
use parser::{P, State};
use tree::{Id, NONE, Tree};

pub(super) struct Read {
    pub root: Node,
    pub labels: Vec<String>,
    pub unknown: Vec<String>,
}
pub(super) fn read(tex: &str, display: bool) -> Result<Read> {
    let mut st = State::default();
    let mut body = P::whole(tex, display, &mut st)?;
    if st.tags.again {
        st = State { tags: st.tags.second(), ..State::default() };
        body = P::whole(tex, display, &mut st)?;
    }
    if tex.trim().is_empty() {
        return Err(bad("empty expression"));
    }
    let math = st.tree.node("math", &[body]);
    st.tree.check()?;
    filter::clean(&mut st, math, display)?;
    st.tree.check()?;
    let mut labels = vec![];
    let row = st.tree.kid(math, 0).unwrap_or(math);
    let children = nodes(&st.tree, row, &mut labels);
    let mut root = Node::row(children);
    root.tex = place(&st.tree, math);
    if st.unknown.len() > 1 {
        // In the order they show. A proof tree reads its labels first.
        let mut shown = vec![];
        texts(&root, &mut shown);
        st.unknown.sort_by_key(|s| shown.iter().position(|t| t == s).unwrap_or(usize::MAX))
    }
    Ok(Read { root, labels, unknown: st.unknown })
}
fn texts<'a>(n: &'a Node, out: &mut Vec<&'a str>) {
    if n.name == "mtext" && n.text.starts_with('\\') {
        out.push(&n.text)
    }
    n.children.iter().for_each(|c| texts(c, out))
}
fn nodes(t: &Tree, id: Id, labels: &mut Vec<String>) -> Vec<Node> {
    t.kids(id).into_iter().map(|k| node(t, k, labels)).collect()
}
/// What the drawing needs besides the MathML.
fn place(t: &Tree, id: Id) -> Tex {
    let n = &t.nodes[id];
    let flag = |k| t.flag(id, k);
    let mut flags = 0;
    let mut marks = 0;
    let mut mark = |bit, on: bool| marks |= if on { bit } else { 0 };
    if n.kind == "mo" {
        for (bit, k) in [
            (classes::LARGE, "largeop"),
            (classes::STRETCHY, "stretchy"),
            (classes::SYMMETRIC, "symmetric"),
            (classes::MOVABLE, "movablelimits"),
            (classes::ACCENT, "accent"),
            (classes::FENCE, "fence"),
        ] {
            if flag(k) {
                flags |= bit
            }
        }
        mark(Tex::ACCENT, n.mark.accent);
        mark(Tex::ABOVE, flags & classes::ACCENT != 0 && above(t, id));
        mark(Tex::PRIMES, !n.text.is_empty() && n.text.chars().all(quote));
        mark(Tex::FLAT, t.inherited(id, "lspace").is_some());
    }
    if tree::is(n.kind, "munderover") {
        flags |= (u8::from(flag("accent")) * Tex::OVER) | (u8::from(flag("accentunder")) * Tex::UNDER);
    }
    let level = t.level(id);
    mark(Tex::SCRIPT, n.prev_level > 0. || level > 0.);
    mark(Tex::DISPLAY, flag("displaystyle"));
    mark(Tex::CRAMPED, n.mark.cramped);
    mark(Tex::ATOM, n.kind == "TeXAtom");
    mark(Tex::RAGGED, n.mark.ragged);
    mark(Tex::VARIANT, (n.mark.variant || n.mark.raised) && t.explicit(id, "mathvariant").is_none());
    mark(Tex::DELIMITED, n.mark.delimited);
    mark(Tex::LEFT, n.mark.left);
    let core = t.core_at(id);
    mark(Tex::TOP, core != 0 && n.parent.is_none_or(|p| !t.embellished(p)));
    let find = |key, names: [&str; 4]| {
        let v = t.explicit(id, key).or_else(|| t.inherited(id, key)).map(|v| v.to_string()).unwrap_or_default();
        names.iter().position(|n| *n == v).unwrap_or(0) as u8
    };
    let align = if n.kind == "mtd" {
        [
            find("columnalign", ["center", "left", "right", ""]),
            find("rowalign", ["baseline", "top", "bottom", "center"]),
        ]
    } else {
        [0; 2]
    };
    Tex {
        class: if n.kind == "mo" { t.class_of(id) } else { n.class }.unwrap_or(0),
        own: n.own,
        prev: n.prev.unwrap_or(NONE),
        level: level.clamp(0., 9.) as u8,
        flags,
        marks,
        core,
        align,
    }
}
fn quote(c: char) -> bool {
    matches!(c, '"' | '\'' | '`' | '\u{2018}'..='\u{201f}')
}
// An accent sign takes its own designs in limits nobody set as accents.
fn above(t: &Tree, id: Id) -> bool {
    let mut up = t.nodes[id].parent;
    while let Some(p) = up.filter(|p| t.kind(*p) != "math" && t.core(*p) == Some(id)) {
        up = t.nodes[p].parent;
    }
    let Some(p) = up else { return false };
    let on = |i| t.kid(p, i).is_some_and(|k| t.core_or_self(k) == id);
    let key = match t.kind(p) {
        "mover" => "accent",
        "munder" => "accentunder",
        "munderover" if on(2) => "accent",
        "munderover" if on(1) => "accentunder",
        _ => return false,
    };
    t.explicit(p, key).is_none()
}
fn node(t: &Tree, id: Id, labels: &mut Vec<String>) -> Node {
    let n = &t.nodes[id];
    let mut out = Node::token(
        match n.kind {
            "TeXAtom" | "inferredMrow" => "mrow",
            "mlabeledtr" => "mtr",
            k => k,
        },
        n.text.as_str(),
    );
    out.tex = place(t, id);
    if n.kind != "TeXAtom" {
        out.attrs = n.attrs.iter().map(|(k, v)| (*k, v.to_string())).collect()
    }
    let mut kids = t.kids(id);
    if n.kind == "mlabeledtr" && !kids.is_empty() {
        let label = kids.remove(0);
        labels.push(t.text(label).trim().to_owned());
        out.label = Some(Box::new(node(t, label, &mut vec![])));
    }
    // A row that is only inferred opens into its parent. In a place that
    // takes one element it stays a row.
    let slots = tree::arity(n.kind).is_some_and(|n| n > 1) || n.kind == "mmultiscripts";
    for k in kids {
        if t.inferred(k) && !slots {
            out.children.extend(nodes(t, k, labels))
        } else {
            let mut child = node(t, k, labels);
            child.inferred = t.inferred(k);
            out.children.push(child)
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_command_is_known() {
        for (kind, make) in [(b'm', "{}{}{}{}{}{}"), (b't', "{}{}")] {
            for name in data::names(kind) {
                let _ = read(&format!("\\{name}{make}"), true);
            }
        }
        for name in data::names(b'e') {
            let _ = read(&format!("\\begin{{{name}}}{{2}}a&b\\\\c\\end{{{name}}}"), true);
        }
    }
}
