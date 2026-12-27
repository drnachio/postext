//! Proof trees: the environment and commands of bussproofs. Finished
//! premises wait on the environment until an inference takes them.
use super::{
    data::Entry,
    items::{Check, Elem, Kind},
    parser::{Env, NESTED, P, bad, trim},
    tree::{Id, Tree, Val},
};
use crate::{Error, Result};
use std::collections::HashMap;

/// What the balance of a finished tree has to know of its elements. The
/// names are those the MathML of the reference shows.
#[derive(Debug, Default)]
pub(super) struct Proofs {
    pub props: HashMap<Id, Vec<(&'static str, Val)>>,
    pub inferences: Vec<Id>,
    /// Rows of premises, sign and conclusions.
    pub sequents: Vec<Id>,
}
impl Tree {
    pub fn prop(&self, id: Id, key: &str) -> Option<&Val> {
        self.proofs.props.get(&id)?.iter().find(|p| p.0 == key).map(|p| &p.1)
    }
    pub fn set_prop(&mut self, id: Id, key: &'static str, value: impl Into<Val>) {
        super::tree::put(self.proofs.props.entry(id).or_default(), key, value.into())
    }
    pub fn take_prop(&mut self, id: Id, key: &str) -> Option<Val> {
        let all = self.proofs.props.get_mut(&id)?;
        let at = all.iter().position(|p| p.0 == key)?;
        Some(all.remove(at).1)
    }
    /// A copy takes part in the balance as its original does.
    pub(super) fn copy_proof(&mut self, old: Id, new: Id) {
        let p = &mut self.proofs;
        if let Some(all) = p.props.get(&old).cloned() {
            p.props.insert(new, all);
        }
        for list in [&mut p.inferences, &mut p.sequents] {
            if list.contains(&old) {
                list.push(new)
            }
        }
    }
}

#[derive(Debug)]
pub(super) struct Proof {
    line: &'static str,
    /// The style of the next line only.
    current: &'static str,
    up: bool,
    left: Option<Id>,
    right: Option<Id>,
    /// A stack for everything that is not a proof command.
    inner: Vec<Elem>,
}
impl Default for Proof {
    fn default() -> Self {
        let inner = vec![Elem::new(Kind::Start)];
        Self { line: "solid", current: "solid", up: false, left: None, right: None, inner }
    }
}

impl P<'_> {
    pub fn proof_command(&mut self, e: Entry, name: &str) -> Result<()> {
        if e.func == "BussFCenter" {
            return Ok(());
        }
        self.proof()?;
        match e.func {
            "BussAxiom" | "BussAxiomF" => {
                let n = if e.func == "BussAxiom" { self.padded_line()? } else { self.sequent(name)? };
                self.st.tree.set_prop(n, "axiom", true);
                self.top().nodes.push(n)
            }
            "BussInference" | "BussInferenceF" => self.inference(e)?,
            "BussLabel" => {
                let arg = self.argument()?;
                let n = self.internal(&arg, Some(0.), None)?;
                let p = self.proof()?;
                *(if e.arg(0) == Some("left") { &mut p.left } else { &mut p.right }) = Some(n)
            }
            "BussSetLine" => {
                let p = self.proof()?;
                p.current = e.text(0);
                if e.on(1) {
                    p.line = p.current
                }
            }
            _ => self.proof()?.up = e.on(0),
        }
        Ok(())
    }
    fn proof(&mut self) -> Result<&mut Proof> {
        match &mut self.top().kind {
            Kind::Proof(p) => Ok(p),
            _ => Err(bad("proof command outside a proof tree")),
        }
    }
    fn padded_line(&mut self) -> Result<Id> {
        let arg = self.argument()?;
        let body = self.internal(trim(&arg), Some(0.), None)?;
        let t = &self.st.tree;
        if t.kid(body, 0).is_none_or(|r| t.nodes[r].kids.is_empty()) {
            return Ok(self.make("mrow", &[], &[]));
        }
        let [a, b] = [0; 2].map(|_| self.make("mspace", &[], &[("width", ".5ex".into())]));
        Ok(self.make("mrow", &[a, body, b], &[]))
    }
    /// Premises and conclusions on both sides of \fCenter, as a table.
    fn sequent(&mut self, name: &str) -> Result<Id> {
        if !self.eat('$') {
            return Err(bad(&format!("use of \\{name}")));
        }
        let text = self.up_to("$")?;
        let mut parts = text.split("\\fCenter");
        let (Some(left), Some(right)) = (parts.next(), parts.next()) else {
            return Err(bad(&format!("missing \\fCenter in \\{name}")));
        };
        let (left, right) = (self.sub(left)?, self.sub(right)?);
        let sign = self.sub("\\fCenter")?;
        let cells = [left, sign, right].map(|n| self.make("mtd", &[n], &[]));
        let row = self.make("mtr", &cells, &[]);
        let set = [("columnspacing", ".5ex".into()), ("columnalign", "center 2".into())];
        let table = self.make("mtable", &[row], &set);
        self.st.tree.set_prop(table, "sequent", true);
        self.st.tree.proofs.sequents.push(row);
        Ok(table)
    }
    fn inference(&mut self, e: Entry) -> Result<()> {
        let n = e.number(0) as usize;
        let up = self.proof()?.up;
        let nodes = &mut self.top().nodes;
        let Some(first) = nodes.len().checked_sub(n) else { return Err(bad("proof tree without a premise")) };
        let premises = nodes.split_off(first);
        // One premise that is empty is an axiom under a line.
        let count = if n == 1 && self.st.tree.nodes[premises[0]].kids.is_empty() { 0 } else { n };
        let mut cells = vec![];
        for p in premises {
            if !cells.is_empty() {
                cells.push(self.make("mtd", &[], &[]))
            }
            let side = if up { "top" } else { "bottom" };
            cells.push(self.make("mtd", &[p], &[("rowalign", side.into())]))
        }
        let row = self.make("mtr", &cells, &[]);
        let table = self.make("mtable", &[row], &[("framespacing", "0 0".into())]);
        let end = if e.func == "BussInference" { self.padded_line()? } else { self.sequent("UnaryInf")? };
        let p = self.proof()?;
        let style = std::mem::replace(&mut p.current, p.line);
        let labels = [("left", p.left.take()), ("right", p.right.take())];
        let [upper, lower] = [table, end].map(|n| {
            let cell = self.make("mtd", &[n], &[]);
            self.make("mtr", &[cell], &[])
        });
        let rows = if up { [lower, upper] } else { [upper, lower] };
        let set = [("align", "top 2".into()), ("rowlines", style.into()), ("framespacing", "0 0".into())];
        let mut rule = self.make("mtable", &rows, &set);
        self.st.tree.set_prop(rule, "inferenceRule", if up { "up" } else { "down" });
        let [left, right] = labels.map(|(side, n)| {
            let set = [("height", "+.5em".into()), ("width", "+.5em".into()), ("voffset", "-.15em".into())];
            let pad = self.make("mpadded", &[n?], &set);
            self.st.tree.set_prop(pad, "prooflabel", side);
            Some(pad)
        });
        let sides = match (left, right) {
            (Some(_), Some(_)) => "both",
            (Some(_), None) => "left",
            (None, Some(_)) => "right",
            _ => "",
        };
        if !sides.is_empty() {
            let all: Vec<_> = [left, Some(rule), right].into_iter().flatten().collect();
            rule = self.make("mrow", &all, &[]);
            self.st.tree.set_prop(rule, "labelledRule", sides)
        }
        self.st.tree.set_prop(rule, "inference", count as f64);
        self.st.tree.proofs.inferences.push(rule);
        self.top().nodes.push(rule);
        Ok(())
    }

    /// An item that reaches an open proof tree.
    pub(super) fn check_proof(&mut self, p: &mut Proof, nodes: &[Id], item: Elem) -> Result<Check> {
        match &item.kind {
            Kind::End(name) if name == "prooftree" => {
                let id = self.end_proof(p, nodes)?;
                self.st.tree.set_prop(id, "proof", true);
                Ok(Check::Replace(vec![Elem::node(id), item]))
            }
            Kind::Stop => Err(bad("environment without an end")),
            _ => {
                self.beside_proof(p, item)?;
                Ok(Check::Stop)
            }
        }
    }
    fn end_proof(&mut self, p: &mut Proof, nodes: &[Id]) -> Result<Id> {
        let tree = Elem { kind: Kind::Mml, nodes: nodes.to_vec(), env: Env::default() }.row(&mut self.st.tree, true);
        if matches!(p.inner.as_slice(), [Elem { kind: Kind::Start, nodes, .. }] if nodes.is_empty()) {
            return Ok(tree);
        }
        self.beside_proof(p, Elem::new(Kind::Stop))?;
        let Some(before) = p.inner.pop() else { return Ok(tree) };
        let before = before.row(&mut self.st.tree, true);
        Ok(self.make("mrow", &[before, tree], &[]))
    }
    // The stack of the tree stands in for the one of the parser.
    fn beside_proof(&mut self, p: &mut Proof, item: Elem) -> Result<()> {
        self.st.nested += 1;
        if self.st.nested > NESTED {
            return Err(Error::Limit("formula nesting"));
        }
        let inner = std::mem::replace(&mut self.global.inner, true);
        std::mem::swap(&mut self.stack, &mut p.inner);
        let done = self.push(item);
        std::mem::swap(&mut self.stack, &mut p.inner);
        self.global.inner = inner;
        self.st.nested -= 1;
        done
    }
}
