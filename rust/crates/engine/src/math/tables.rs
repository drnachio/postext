use super::{
    Node,
    parser::{Reader, Stop, bad},
};
use crate::Result;

pub(super) fn fence(c: char) -> Node {
    if c == '.' {
        Node::token("mo", "").attr("fence", "true").attr("stretchy", "true").attr("symmetric", "true")
    } else {
        Node::token("mo", c)
    }
}

impl Reader<'_> {
    pub(super) fn table(&mut self, depth: usize) -> Result<Node> {
        let kind = self.raw()?.trim();
        let mut table = Node::group("mtable", vec![]);
        let mut opening = None;
        let mut spacing = "1em";
        let mut leading = "4pt";
        match kind {
            "aligned" | "align" | "align*" => {
                table = table.attr("displaystyle", "true").attr("columnalign", "right left");
                spacing = "0em";
                leading = "3pt";
            }
            "gather" | "gather*" | "gathered" => {
                table = table.attr("displaystyle", "true");
                leading = "3pt"
            }
            "cases" => {
                opening = Some(('{', '.'));
                table = table.attr("columnalign", "left left");
                leading = ".2em"
            }
            "array" => {
                let mut cols = Vec::new();
                for c in self.raw()?.chars() {
                    match c {
                        'l' => cols.push("left"),
                        'c' => cols.push("center"),
                        'r' => cols.push("right"),
                        c if c.is_whitespace() => (),
                        _ => return Err(bad("array column style")),
                    }
                }
                if !cols.is_empty() {
                    table = table.attr("columnalign", cols.join(" "))
                }
            }
            "matrix" => (),
            "pmatrix" => opening = Some(('(', ')')),
            "bmatrix" => opening = Some(('[', ']')),
            "Bmatrix" => opening = Some(('{', '}')),
            "vmatrix" => opening = Some(('|', '|')),
            "Vmatrix" => opening = Some(('‖', '‖')),
            _ => return Err(bad("unknown math environment")),
        }
        table = table.attr("columnspacing", spacing).attr("rowspacing", leading);
        let mut row_start = self.labels.len();
        let mut cells = Vec::new();
        loop {
            let nodes = self.row(Stop::Cell, depth)?;
            cells.push(Node::group("mtd", nodes));
            if self.eat("&") {
                continue;
            }
            if !table.children.is_empty()
                && cells.len() == 1
                && cells[0].children.is_empty()
                && self.rest.starts_with("\\end")
            {
                break;
            }
            let mut row = Node::group("mtr", std::mem::take(&mut cells));
            row.tagged = self.labels.len() > row_start;
            row_start = self.labels.len();
            table.children.push(row);
            if !self.eat("\\\\") {
                break;
            }
            if self.eat("[") {
                let Some((amount, rest)) = self.rest.split_once(']') else { return Err(bad("row spacing")) };
                if !amount.is_empty() {
                    return Err(bad("explicit matrix spacing"));
                }
                self.rest = rest;
            }
        }
        if !self.eat("\\end") || self.raw()?.trim() != kind {
            return Err(bad("unmatched environment"));
        }
        if let Some(alignment) = table.attribute("columnalign").map(str::to_owned) {
            for row in &mut table.children {
                for cell in &mut row.children {
                    for child in &mut cell.children {
                        if child.name == "mtable" && child.attribute("columnalign") == Some(&alignment) {
                            child.attrs.retain(|(k, _)| *k != "columnalign")
                        }
                    }
                }
            }
        }
        Ok(if let Some((left, right)) = opening { Node::row(vec![fence(left), table, fence(right)]) } else { table })
    }
}
