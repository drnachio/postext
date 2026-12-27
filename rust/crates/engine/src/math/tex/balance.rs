//! Moves the parts of a finished proof tree, so that every line is as wide
//! as its premises and its conclusion need. Widths are measured in the tree
//! as it stands, in the order of the reference.
use super::{
    node,
    tree::{Id, Tree, Val},
    units,
};
use crate::{Result, math::drawing::Measure};

/// Proof trees of a formula, once its attributes are settled.
pub(super) fn proofs(t: &mut Tree, root: Id) -> Result<()> {
    if t.proofs.props.is_empty() {
        return Ok(());
    }
    let live = t.live(root);
    let on = |list: &mut Vec<Id>| {
        let mut list = std::mem::take(list);
        list.retain(|n| live.binary_search(n).is_ok());
        list
    };
    let (inferences, sequents) = (on(&mut t.proofs.inferences), on(&mut t.proofs.sequents));
    let ruler = Measure::default();
    let mut b = Balance { t, ruler };
    b.sequents(sequents)?;
    for n in inferences {
        b.inference(n)?
    }
    for n in t.live(root) {
        let Some(all) = t.proofs.props.get(&n) else { continue };
        let shown = all.iter().filter(|p| p.0 != "maxAdjust");
        let text = shown.map(|(k, v)| format!("bspr_{k}:{}", written(v))).collect::<Vec<_>>().join(";");
        if !text.is_empty() {
            t.attr(n, "semantics", text)
        }
    }
    t.check()
}
/// Very small numbers have an exponent, as in the reference.
fn written(v: &Val) -> String {
    match v {
        Val::Number(n) if *n != 0. && n.abs() < 1e-6 => format!("{n:e}"),
        _ => v.to_string(),
    }
}

struct Balance<'t> {
    t: &'t mut Tree,
    ruler: Measure,
}
impl Balance<'_> {
    /// Width of an element in its own size. Measuring settles the classes of
    /// its atoms as if it stood alone.
    fn width(&mut self, id: Id) -> Result<f64> {
        self.t.classify(id, None);
        self.ruler.width(&node(self.t, id, &mut vec![]))
    }
    fn at(&self, id: Id, path: &[usize]) -> Option<Id> {
        path.iter().try_fold(id, |n, i| self.t.kid(n, *i))
    }
    fn number(&self, id: Id, key: &str) -> Option<f64> {
        match self.t.prop(id, key) {
            Some(Val::Number(n)) => Some(*n),
            _ => None,
        }
    }
    /// The table of an inference, without its labels and spaces.
    fn rule(&self, id: Id) -> Option<Id> {
        let (mut n, mut i) = (id, 0);
        while self.t.kind(n) != "mtable" {
            if self.t.kind(n) == "mrow" {
                n = self.t.kid(n, 0)?;
                i = 0;
                continue;
            }
            n = self.t.kid(self.t.nodes[n].parent?, i)?;
            i += 1;
        }
        Some(n)
    }
    fn up(&self, rule: Id) -> bool {
        self.t.prop(rule, "inferenceRule").is_some_and(|v| *v == Val::from("up"))
    }
    fn premises(&self, rule: Id) -> Option<Id> {
        self.at(rule, &[usize::from(self.up(rule)), 0, 0, 0, 0])
    }
    fn conclusion(&self, rule: Id) -> Option<Id> {
        self.at(rule, &[usize::from(!self.up(rule)), 0, 0, 0])
    }
    fn above(&self, id: Id, test: impl Fn(&Self, Id) -> bool) -> Option<Id> {
        std::iter::successors(Some(id), |n| self.t.nodes[*n].parent).find(|n| test(self, *n))
    }
    fn within(&self, id: Id) -> Option<Id> {
        self.above(id, |b, n| b.t.prop(n, "inference").is_some())
    }

    fn end(&self, row: Id, right: bool) -> Option<Id> {
        let kids = &self.t.nodes[row].kids;
        *if right { kids.last() } else { kids.first() }?
    }
    /// Space and label on one side of the table of an inference.
    fn spaces(&mut self, inf: Id, rule: Id, right: bool) -> Result<f64> {
        let mut out = 0.;
        let Some(parent) = self.t.nodes[rule].parent.filter(|_| inf != rule) else { return Ok(out) };
        if inf != parent
            && let Some(k) = self.end(inf, right).filter(|k| self.t.kind(*k) == "mspace")
        {
            out += self.width(k)?
        }
        if let Some(k) = self.end(parent, right).filter(|k| *k != rule) {
            out += self.width(k)?
        }
        Ok(out)
    }
    /// From the edge of an inference to its conclusion.
    fn aside(&mut self, inf: Id, right: bool) -> Result<f64> {
        let Some(rule) = self.rule(inf) else { return Ok(0.) };
        let Some(end) = self.conclusion(rule) else { return Ok(0.) };
        let w = self.spaces(inf, rule, right)?;
        let x = self.width(rule)?;
        let y = self.width(end)?;
        Ok(w + (x - y) / 2.)
    }
    fn space(&mut self, width: String) -> Id {
        let n = self.t.node("mspace", &[]);
        self.t.attr(n, "width", width);
        n
    }
    fn before(&mut self, row: Id, n: Id) {
        self.t.append(row, n);
        self.t.nodes[row].kids.rotate_right(1)
    }
    /// Widen or narrow one side of an inference.
    fn add(&mut self, mut inf: Id, space: f64, right: bool) {
        if self.t.prop(inf, "inferenceRule").is_some() || self.t.prop(inf, "labelledRule").is_some() {
            let row = self.t.node("mrow", &[]);
            self.t.replace(row, inf);
            self.t.append(row, inf);
            for key in ["inference", "proof", "maxAdjust", "labelledRule"] {
                if let Some(v) = self.t.take_prop(inf, key) {
                    self.t.set_prop(row, key, v)
                }
            }
            inf = row
        }
        if let Some(k) = self.end(inf, right).filter(|k| self.t.kind(*k) == "mspace") {
            let old = self.t.explicit(k, "width").map_or(0., |v| units::to_em(&v.to_string()));
            self.t.attr(k, "width", units::em(old + space));
            return;
        }
        let gap = self.space(units::em(space));
        if right { self.t.append(inf, gap) } else { self.before(inf, gap) }
    }
    fn inference(&mut self, inf: Id) -> Result<()> {
        let proof = self.t.prop(inf, "proof").is_some();
        let Some(rule) = self.rule(inf) else { return Ok(()) };
        let Some(premises) = self.premises(rule) else { return Ok(()) };
        let side = |b: &Self, right| b.at(b.end(premises, right)?, &[0, 0]);
        if let Some(first) = side(self, false).filter(|n| self.number(*n, "inference").is_some_and(|n| n != 0.)) {
            let adjust = self.aside(first, false)?;
            if adjust != 0. {
                self.add(first, -adjust, false);
                let w = self.spaces(inf, rule, false)?;
                self.add(inf, adjust - w, false)
            }
        }
        let Some(last) = side(self, true).filter(|n| self.t.prop(*n, "inference").is_some()) else { return Ok(()) };
        let mut adjust = self.aside(last, true)?;
        self.add(last, -adjust, true);
        let w = self.spaces(inf, rule, true)?;
        if let Some(most) = self.number(inf, "maxAdjust") {
            adjust = adjust.max(most)
        }
        let column = self.above(inf, |b, n| b.t.kind(n) == "mtd").filter(|_| !proof);
        let Some(column) = column else {
            let at = if self.t.prop(inf, "proof").is_some() { Some(inf) } else { self.t.nodes[inf].parent };
            if let Some(n) = at {
                self.add(n, adjust - w, true)
            }
            return Ok(());
        };
        let next = self.t.nodes[column].parent.and_then(|row| {
            let kids = &self.t.nodes[row].kids;
            let i = kids.iter().position(|k| *k == Some(column))?;
            kids.get(i + 1).copied().flatten()
        });
        if let Some(cell) = next {
            // The empty column between two premises takes the rest.
            let gap = self.space(format!("{}em", written(&Val::Number(adjust - w))));
            self.t.append(cell, gap);
        } else if let Some(outer) = self.within(column) {
            // The last premise passes it on to the inference it belongs to.
            let most = self.number(outer, "maxAdjust").filter(|n| *n != 0.);
            self.t.set_prop(outer, "maxAdjust", most.map_or(adjust, |n| n.max(adjust)))
        }
        Ok(())
    }

    /// Set the signs of sequents under each other, along the inferences of
    /// one premise.
    fn sequents(&mut self, rows: Vec<Id>) -> Result<()> {
        for &row in rows.iter().rev() {
            if self.t.take_prop(row, "sequentProcessed").is_some() {
                continue;
            }
            let mut inf = self.within(row);
            let single = |b: &Self, n: &Id| b.number(*n, "inference") == Some(1.);
            if inf.filter(|n| single(self, n)).is_none() {
                continue;
            }
            let mut all = vec![row];
            while let Some(n) = inf.filter(|n| single(self, n)) {
                inf = self.rule(n).and_then(|r| self.at(self.premises(r)?, &[0, 0, 0]));
                let Some(premise) = inf else { break };
                let line = if self.t.prop(premise, "inferenceRule").is_some() { self.conclusion(premise) } else { inf };
                let line = line.filter(|n| self.t.prop(*n, "sequent").is_some());
                if let Some(row) = line.and_then(|n| self.t.kid(n, 0)) {
                    all.push(row);
                    self.t.set_prop(row, "sequentProcessed", true)
                }
            }
            for pair in all.windows(2).rev() {
                self.pair(pair[1], pair[0])?
            }
        }
        Ok(())
    }
    fn pair(&mut self, top: Id, low: Id) -> Result<()> {
        let mut size = |row, i| match self.t.kid(row, i) {
            Some(cell) => self.width(cell),
            None => Ok(0.),
        };
        let (tr, br) = (size(top, 2)?, size(low, 2)?);
        let (tl, bl) = (size(top, 0)?, size(low, 0)?);
        let axiom = |b: &Self| b.t.nodes[top].parent.is_some_and(|p| b.t.prop(p, "axiom").is_some());
        if !axiom(self) {
            return Ok(());
        }
        for (i, right, more) in [(0, false, tl - bl), (2, true, tr - br)] {
            let row = if more < 0. { top } else { low };
            let gap = self.space(units::em(more.abs()));
            let Some(line) = self.at(row, &[i, 0]) else { continue };
            if right {
                self.t.append(line, gap)
            } else {
                self.before(line, gap)
            }
            if let Some(table) = self.t.nodes[row].parent {
                self.t.set_prop(table, if right { "sequentAdjust_right" } else { "sequentAdjust_left" }, more.abs())
            }
        }
        Ok(())
    }
}
