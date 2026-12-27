//! Proof trees, whose rows say what they are in an attribute of their own.
use super::read::tag;
use super::{Id, Mml, Tree};

/// Value of a mark such as `bspr_inferenceRule:down`.
fn mark<'a>(node: Mml<'a, 'a>, name: &str) -> Option<&'a str> {
    let all = node.attribute("semantics")?.split(';');
    all.filter_map(|m| m.split_once(':')).rfind(|(n, _)| n.split_once('_').is_some_and(|n| n.1 == name)).map(|m| m.1)
}
fn child<'a>(node: Mml<'a, 'a>, at: usize) -> Option<Mml<'a, 'a>> {
    node.children().nth(at)
}
/// The row with a mark, through the rows around it.
fn nested<'a>(node: Mml<'a, 'a>, name: &str, value: Option<&str>) -> Option<Mml<'a, 'a>> {
    let mut around = node;
    for _ in 0..4 {
        let is = |n: &Mml| mark(*n, name).is_some_and(|m| !m.is_empty() && value.is_none_or(|v| v == m));
        let found = around.children().find(|n| tag(*n) == "mrow" || tag(*n) != "mspace" && is(n))?;
        if tag(found) != "mrow" {
            return Some(found);
        }
        around = found
    }
    None
}

impl<'a> Tree<'a> {
    pub fn proof(&mut self, mml: Mml<'a, 'a>) -> Id {
        if mark(mml, "axiom").is_some() {
            let kids: Vec<_> = mml.children().filter(|n| tag(*n) != "mspace").collect();
            let id = if kids.is_empty() {
                self.empty()
            } else {
                let kids = self.parse_all(&kids);
                self.branch("inference", kids, vec![])
            };
            self.role(id, "axiom");
            self.nodes[id].source = Some(mml);
            return id;
        }
        let Some(id) = self.inference(mml) else { return self.missing() };
        if mark(mml, "proof").is_some() {
            self.role(id, "proof");
            self.role(self.kids(id)[0], "final")
        }
        id
    }
    fn inference(&mut self, mml: Mml<'a, 'a>) -> Option<Id> {
        let mut labels = vec![];
        let mut rule = mml;
        if mark(mml, "inferenceRule").is_none() {
            let sides = mark(mml, "labelledRule").unwrap_or("");
            for side in ["left", "right"] {
                if sides != side && sides != "both" {
                    continue;
                }
                let label = nested(mml, "prooflabel", Some(side))?;
                let kids = self.parse_all(&label.children().collect::<Vec<_>>());
                let id = self.branch("rulelabel", kids, vec![]);
                self.role(id, side);
                self.nodes[id].source = Some(label);
                labels.push(id)
            }
            rule = nested(mml, "inferenceRule", None)?
        }
        let up = usize::from(mark(rule, "inferenceRule") == Some("up"));
        let table = child(child(child(rule, up)?, 0)?, 0)?;
        let mut tops = vec![];
        for cell in child(table, 0)?.children().step_by(2) {
            let inside = child(cell, 0)?;
            tops.push(self.parse(inside))
        }
        let cell = child(child(rule, 1 - up)?, 0)?;
        let first = *self.parse_all(&cell.children().collect::<Vec<_>>()).first()?;
        let premises = self.branch("premises", tops, vec![]);
        self.nodes[premises].source = Some(table);
        let conclusion = self.branch("conclusion", vec![first], vec![]);
        self.nodes[conclusion].source = child(cell, 0);
        let id = self.branch("inference", vec![conclusion, premises], labels);
        self.nodes[id].source = Some(mml);
        Some(id)
    }
}
