//! Passes over the finished tree, in the order of the reference.
use super::{
    classes::STRETCHY,
    parser::State,
    tree::{Id, Item, NONE, ORD, REL, Tree, Val, is},
};
use crate::Result;

fn bolder(face: &str) -> Option<&'static str> {
    Some(match face {
        "normal" => "bold",
        "italic" | "-tex-mathit" => "bold-italic",
        "fraktur" => "bold-fraktur",
        "script" => "bold-script",
        "sans-serif" => "bold-sans-serif",
        "-tex-calligraphic" => "-tex-bold-calligraphic",
        "-tex-oldstyle" => "-tex-bold-oldstyle",
        _ => return None,
    })
}
pub(super) fn clean(st: &mut State, root: Id, display: bool) -> Result<()> {
    let t = &mut st.tree;
    for n in t.live(root) {
        if t.nodes[n].mark.prescript {
            prescript(t, n)
        }
        if matches!(t.kind(n), "msubsup" | "munderover") {
            one_script(t, n)
        }
    }
    t.spread(root, &vec![], display, 0., false);
    for n in t.live(root) {
        if t.nodes[n].mark.nonscript {
            nonscript(t, n)
        }
    }
    let all = t.live(root);
    for n in &all {
        move_limits(t, *n)
    }
    for n in &all {
        if t.nodes[*n].mark.stretch {
            still(t, *n)
        }
    }
    for n in t.live(root) {
        let Item { kind, inherited, attrs, mark, .. } = &mut t.nodes[n];
        if !mark.keep {
            attrs.retain(|(k, v)| match inherited.iter().find(|(name, _)| name == k) {
                Some((_, old)) => old != v,
                None => usual(kind, k).as_ref() != Some(v),
            })
        }
    }
    for n in &all {
        if t.kind(*n) == "mo" {
            relations(t, *n)
        }
    }
    super::balance::proofs(t, root)?;
    for n in all {
        if t.nodes[n].mark.bold {
            let old = t.explicit(n, "mathvariant").or_else(|| t.inherited(n, "mathvariant")).map(|v| v.to_string());
            match old {
                None => t.attr(n, "mathvariant", "bold"),
                Some(v) => {
                    let new = bolder(&v).map_or_else(|| Val::from(v), Val::from);
                    t.attr(n, "mathvariant", new)
                }
            }
        }
    }
    for n in std::mem::take(&mut st.centers) {
        let t = &mut st.tree;
        let first = t.kid(n, 0).and_then(|r| if t.inferred(r) { t.kid(r, 0) } else { Some(r) });
        let class = first.and_then(|k| t.class_of(k));
        // Through the hidden copy and its two boxes, to the group.
        let group = (0..6).try_fold(n, |n, _| t.nodes[n].parent);
        if let (Some(c), Some(g)) = (class, group) {
            t.class(g, c)
        }
    }
    for n in st.tree.live(root) {
        st.tree.nodes[n].own = st.tree.class_of(n).unwrap_or(NONE)
    }
    st.tree.classify(root, None);
    Ok(())
}
impl Tree {
    /// Nodes below a root, in the order they were made.
    pub fn live(&self, root: Id) -> Vec<Id> {
        let mut out = vec![];
        let mut open = vec![root];
        while let Some(n) = open.pop() {
            out.push(n);
            open.extend(self.nodes[n].kids.iter().flatten())
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}
fn prescript(t: &mut Tree, n: Id) {
    let mut missing = 0;
    for i in [1, 2] {
        if t.kid(n, i).is_none() {
            let none = t.node("none", &[]);
            t.set_kid(n, i, Some(none));
            missing += 1;
        }
    }
    for i in [4, 5] {
        if t.kid(n, i).is_some_and(|k| t.is(k, "mrow") && t.nodes[k].kids.is_empty()) {
            let none = t.node("none", &[]);
            t.set_kid(n, i, Some(none))
        }
    }
    if missing == 2 {
        t.nodes[n].kids.drain(1..3);
    }
}
fn one_script(t: &mut Tree, n: Id) {
    let (low, high) = (t.kid(n, 1), t.kid(n, 2));
    if low.is_some() && high.is_some() {
        return;
    }
    let under = t.kind(n) == "munderover";
    let base = t.kid(n, 0);
    t.nodes[n].kids.clear();
    t.nodes[n].kind = match (under, low.is_some()) {
        (true, true) => "munder",
        (true, false) => "mover",
        (false, true) => "msub",
        _ => "msup",
    };
    for k in [base, low.or(high)].into_iter().flatten() {
        t.append(n, k)
    }
}
fn nonscript(t: &mut Tree, n: Id) {
    let Some(p) = t.nodes[n].parent else { return };
    if t.level(n) > 0. {
        t.nodes[p].kids.retain(|k| *k != Some(n))
    } else if t.kind(n) == "mrow"
        && let Some(k) = t.kid(n, 0)
    {
        t.replace(k, n)
    }
}
fn move_limits(t: &mut Tree, n: Id) {
    if !is(t.kind(n), "munderover") || t.flag(n, "displaystyle") {
        return;
    }
    let Some(base) = t.kid(n, 0) else { return };
    let core = t.core_or_self(base);
    if t.nodes[base].mark.movable == Some(true) && !t.explicit(core, "movablelimits").is_some_and(Val::on) {
        t.nodes[n].kind = match t.kind(n) {
            "munder" => "msub",
            "mover" => "msup",
            _ => "msubsup",
        }
    }
}
/// The value MathML gives an attribute nobody set.
fn usual(kind: &str, key: &str) -> Option<Val> {
    let text = |s: &'static str| Some(Val::from(s));
    let number = |n: f64| Some(Val::Number(n));
    match (kind, key) {
        ("mo", "form") => text("infix"),
        ("mo", "fence" | "separator" | "stretchy" | "symmetric" | "largeop" | "movablelimits" | "accent")
        | ("munder" | "mover" | "munderover", "accent" | "accentunder")
        | ("mfrac", "bevelled")
        | ("mtable", "equalrows" | "equalcolumns" | "displaystyle") => Some(false.into()),
        ("mo", "lspace" | "rspace") => text("thickmathspace"),
        ("mo", "maxsize") => text("infinity"),
        ("mo", "minsize") | ("mspace", "width") => text("0em"),
        ("mspace", "height" | "depth") => text("0ex"),
        ("mfrac", "linethickness") => text("medium"),
        ("mfrac", "numalign" | "denomalign") | ("mtable", "columnalign") => text("center"),
        ("munder" | "mover" | "munderover", "align") => text("center"),
        ("mpadded", "width" | "height" | "depth") => text(""),
        ("mpadded", "lspace" | "voffset") => number(0.),
        ("menclose", "notation") => text("longdiv"),
        ("mtd", "rowspan" | "columnspan") => number(1.),
        ("mtable", "align") => text("axis"),
        ("mtable", "rowalign") => text("baseline"),
        ("mtable", "columnwidth" | "width") => text("auto"),
        ("mtable", "rowspacing") => text("1ex"),
        ("mtable", "columnspacing" | "minlabelspacing") => {
            text(".8em").filter(|_| key == "columnspacing").or(text("0.8em"))
        }
        ("mtable", "rowlines" | "columnlines" | "frame") => text("none"),
        ("mtable", "framespacing") => text("0.4em 0.5ex"),
        ("mtable", "side") => text("right"),
        ("maction", "actiontype") => text("toggle"),
        ("maction", "selection") => number(1.),
        ("mstyle", "scriptlevel" | "displaystyle") => None,
        (_, "scriptlevel") => number(0.),
        (_, "displaystyle") => Some(false.into()),
        (_, "mathvariant") => text("normal"),
        _ => None,
    }
}
fn still(t: &mut Tree, n: Id) {
    let entry = t.operator(n);
    if entry.is_some_and(|e| e.1 & STRETCHY != 0) {
        t.attr(n, "stretchy", false)
    }
    if t.class_of(n).unwrap_or(ORD) == ORD && entry.is_none_or(|e| e.0 == ORD) {
        let Some(p) = t.nodes[n].parent else { return };
        let at = t.nodes[p].kids.iter().position(|k| *k == Some(n));
        let atom = t.node("TeXAtom", &[n]);
        if let Some(i) = at {
            t.set_kid(p, i, Some(atom))
        }
        let (display, level) = (t.flag(n, "displaystyle"), t.level(n));
        let cramped = t.nodes[n].mark.cramped;
        t.spread(atom, &vec![], display, level, cramped);
    }
    t.nodes[n].mark.stretch = false;
}
// Relations in a row make one operator when they look the same.
fn relations(t: &mut Tree, n: Id) {
    let Some(p) = t.nodes[n].parent.filter(|p| t.is(*p, "mrow")) else { return };
    if t.nodes[n].mark.joined || t.class_of(n) != Some(REL) {
        return;
    }
    let Some(at) = t.nodes[p].kids.iter().position(|k| *k == Some(n)) else { return };
    while let Some(m) = t.kid(p, at + 1).filter(|m| t.kind(*m) == "mo" && t.class_of(*m) == Some(REL)) {
        if t.nodes[n].mark.variant == t.nodes[m].mark.variant && alike(t, n, m) {
            let text = std::mem::take(&mut t.nodes[m].text);
            t.nodes[n].text.push_str(&text);
            for key in ["stretchy", "rspace"] {
                if let Some(v) = t.explicit(m, key).cloned() {
                    t.attr(n, key, v)
                }
            }
            t.nodes[p].kids.remove(at + 1);
            t.nodes[m].mark.joined = true;
            t.nodes[m].parent = None;
        } else {
            if t.explicit(n, "rspace").is_none() {
                t.attr(n, "rspace", "0pt")
            }
            if t.explicit(m, "lspace").is_none() {
                t.attr(m, "lspace", "0pt")
            }
            break;
        }
    }
    let form = ["infix", "prefix", "postfix"][t.forms(n)[0] as usize];
    t.inherit(n, "form", form.into());
}
fn alike(t: &Tree, a: Id, b: Id) -> bool {
    let of = |n: Id, skip: &'static str| {
        let all = t.nodes[n].attrs.iter();
        all.filter(move |(k, v)| *k != skip && (*k != "stretchy" || v.on())).collect::<Vec<_>>()
    };
    let (a, b) = (of(a, "lspace"), of(b, "rspace"));
    a.len() == b.len() && a.iter().all(|x| b.contains(x))
}
