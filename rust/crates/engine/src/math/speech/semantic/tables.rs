//! Tables: matrices, vectors, cases, systems of equations and lines.
use super::read::tag;
use super::{Id, Mml, Tree, UNKNOWN, part};

/// How a relation in a column is met.
#[derive(Clone, Copy)]
enum Side {
    Alone,
    Before,
    After,
}

impl<'a> Tree<'a> {
    /// A table of one column is a list of lines.
    pub fn lines_of(&mut self, table: Id) -> Id {
        if !self.one_column(table) {
            return self.subcases(table);
        }
        self.nodes[table].kind = "multiline";
        for row in self.kids(table).to_vec() {
            if !self.is(row, "row") {
                continue;
            }
            self.nodes[row].kind = "line";
            self.role(row, "multiline");
            if let [cell] = self.kids(row)[..]
                && self.is(cell, "cell")
            {
                self.nodes[row].children = std::mem::take(&mut self.nodes[cell].children)
            }
        }
        if let [line] = self.kids(table)[..]
            && !self.labelled(line)
            && let first = self.kids(line).first().copied()
            && self.fenced_one(first)
            && let Some(fenced) = first
        {
            let inside = self.kids(fenced)[0];
            self.nodes[fenced].children = vec![table];
            self.nodes[line].children = vec![inside];
            self.matrix(fenced);
        }
        self.binomial(table);
        self.line_role(table);
        table
    }
    /// Lines that all begin with the same relation.
    pub fn line_role(&mut self, table: Id) {
        let first = self.kids(table).iter().find_map(|line| self.kids(*line).first());
        let Some(role) = first.map(|c| self.nodes[*c].role).filter(|r| *r != UNKNOWN) else { return };
        let same = |line: &Id| {
            self.kids(*line)
                .first()
                .is_none_or(|c| self.nodes[*c].role == role && matches!(self.nodes[*c].kind, "relation" | "relseq"))
        };
        if self.kids(table).iter().all(same) {
            self.role(table, role)
        }
    }
    pub fn table_role(&mut self, table: Id) {
        let mut columns: Vec<Vec<Id>> = vec![];
        for row in self.kids(table) {
            for (at, cell) in self.kids(*row).iter().enumerate() {
                match columns.get_mut(at) {
                    Some(column) => column.push(*cell),
                    None => columns.push(vec![*cell]),
                }
            }
        }
        let role =
            [("equality", &["equality"][..]), ("inequality", &["inequality", "equality"]), ("arrow", &["arrow"])]
                .into_iter()
                .find(|(_, roles)| {
                    let test = |at: usize, side| self.column(&columns[at], roles, side);
                    columns.len() == 3 && test(1, Side::Alone)
                        || columns.len() == 2 && (test(1, Side::Before) || test(0, Side::After))
                });
        if let Some((role, _)) = role {
            return self.role(table, role);
        }
        let ruled = |name| {
            self.nodes[table].source.and_then(|s| s.attribute(name)).is_some_and(|lines| {
                let mut lines = lines.split(' ');
                matches!(lines.next(), Some("solid" | "dashed")) && lines.all(|l| l == "none")
            })
        };
        if ruled("columnlines") && ruled("rowlines") {
            self.role(table, "cayley")
        }
    }
    fn column(&self, cells: &[Id], roles: &[&str], side: Side) -> bool {
        let relates = |id: Id| {
            let role = roles.contains(&self.nodes[id].role);
            let end = match side {
                Side::Alone => None,
                Side::Before => self.kids(id).first(),
                Side::After => self.kids(id).last(),
            };
            role && (self.is(id, "relation") || self.is(id, "relseq") && end.is_some_and(|e| self.is(*e, "empty")))
        };
        let firsts: Vec<_> = cells.iter().filter_map(|c| self.kids(*c).first()).collect();
        !firsts.is_empty() && firsts.iter().all(|c| relates(**c))
    }
    pub fn binomial(&mut self, id: Id) {
        if self.has_role(id, UNKNOWN)
            && let [a, b] = self.kids(id)[..]
        {
            for id in [id, a, b] {
                self.role(id, "binomial")
            }
        }
    }
    /// A table between fences.
    fn matrix(&mut self, fenced: Id) -> Id {
        let grid = self.kids(fenced)[0];
        let rows = self.kids(grid).len();
        if self.is(grid, "multiline") {
            self.nodes[grid].kind = "vector";
            if rows == 1 { self.square(fenced, grid) } else { self.binomial(grid) }
        } else {
            self.nodes[grid].kind = "matrix";
            if rows > 0 && rows == self.kids(self.kids(grid)[0]).len() {
                self.square(fenced, grid)
            } else if rows == 1 {
                self.role(grid, "rowvector")
            }
        }
        let marks = self.nodes[fenced].content.clone();
        self.nodes[grid].content.extend(marks);
        let role = match self.nodes[grid].role {
            "" | UNKNOWN => self.nodes[grid].kind,
            role => role,
        };
        self.rows_role(grid, role);
        grid
    }
    fn square(&mut self, fenced: Id, grid: Id) {
        if self.has_role(grid, UNKNOWN) {
            let role = if self.neutral(fenced) { "determinant" } else { "squarematrix" };
            self.role(grid, role)
        }
    }
    fn rows_role(&mut self, grid: Id, role: &'a str) {
        for row in self.kids(grid).to_vec() {
            match self.nodes[row].kind {
                "line" => self.role(row, role),
                "row" => {
                    self.role(row, role);
                    for cell in self.kids(row).to_vec() {
                        if self.is(cell, "cell") {
                            self.role(cell, role)
                        }
                    }
                }
                _ => {}
            }
        }
    }
    pub fn grids_in_row(&mut self, nodes: Vec<Id>) -> Vec<Id> {
        let nodes: Vec<_> =
            nodes.into_iter().map(|id| if self.fenced_grid(id) { self.matrix(id) } else { id }).collect();
        let parts = part(&nodes, |id| self.grid(id));
        let mut list = vec![];
        for (at, mut before) in parts.runs.into_iter().enumerate() {
            let grid = parts.cuts.get(at).copied();
            if let Some(grid) = grid
                && let Some(last) = before.pop_if(|last| self.has_role(*last, "openfence"))
            {
                self.rows_role(grid, "cases");
                self.nodes[grid].kind = "cases";
                self.nodes[grid].content.push(last);
                if self.one_column(grid) {
                    self.binomial(grid)
                }
            }
            list.extend(before);
            list.extend(grid)
        }
        list
    }
    /// A big brace with cases inside another table.
    fn subcases(&mut self, table: Id) -> Id {
        let Some(first) = self.kids(table).first().copied() else { return self.missing() };
        let (Some(&left), Some(&right)) = (self.kids(first).first(), self.kids(first).last()) else {
            return self.missing();
        };
        let rest = self.kids(table)[1..].to_vec();
        let width = self.kids(first).len();
        let mut from_left = self.braced(left);
        if from_left {
            for row in &rest {
                match self.kids(*row).first() {
                    None => return self.missing(),
                    Some(cell) if !self.kids(*cell).is_empty() => {
                        from_left = false;
                        break;
                    }
                    _ => {}
                }
            }
        }
        let from_right = self.braced(right) && rest.iter().all(|row| self.kids(*row).len() < width);
        if self.fault || !from_left && !from_right {
            self.table_role(table);
            return table;
        }
        let mut row = vec![];
        if from_left {
            let Some(cell) = self.kids(left).first().copied() else { return self.missing() };
            row = self.uncell(cell, true);
            for line in self.kids(table).to_vec() {
                if !self.kids(line).is_empty() {
                    self.nodes[line].children.remove(0);
                }
            }
        }
        row.push(table);
        if from_right {
            let last = self.kids(first).last().and_then(|c| self.kids(*c).first()).copied();
            let Some(cell) = last else { return self.missing() };
            let cells = self.uncell(cell, false);
            row.extend(cells);
            self.nodes[first].children.pop();
        }
        self.lines_of(table);
        self.row(row)
    }
    fn braced(&mut self, cell: Id) -> bool {
        let Some(source) = self.nodes[cell].source else {
            self.missing();
            return false;
        };
        let pad = |n: Option<Mml<'a, 'a>>| n.filter(|n| tag(*n) == "mpadded");
        pad(source.first_child()).is_some_and(|outer| {
            pad(outer.first_child()).is_some() && outer.last_child().is_some_and(|n| tag(n) == "mphantom")
        })
    }
    /// What a cell held, with its brace as a fence again.
    fn uncell(&mut self, mut cell: Id, left: bool) -> Vec<Id> {
        let ends = |list: &[Id]| if left { (list[list.len() - 1], list[0]) } else { (list[0], list[list.len() - 1]) };
        if self.kids(cell).is_empty() {
            self.punct_to_fence(cell);
            return vec![cell];
        }
        let mut fence = None;
        if self.is(cell, "punctuated") && self.has_role(cell, if left { "endpunct" } else { "startpunct" }) {
            let (mark, other) = ends(self.kids(cell));
            if self.punct_to_fence(mark) {
                (cell, fence) = (other, Some(mark))
            }
        }
        let mut list = vec![cell];
        let kind = self.nodes[cell].kind;
        if matches!(kind, "punctuated" | "relseq" | "multirel" | "infixop" | "prefixop" | "postfixop") {
            let (kids, signs) = (self.kids(cell).to_vec(), self.nodes[cell].content.clone());
            self.punct_to_fence(ends(&kids).0);
            list = match kind {
                "relseq" | "multirel" | "infixop" => {
                    let mut signs = signs.into_iter();
                    kids.into_iter().flat_map(|k| [Some(k), signs.next()]).flatten().collect()
                }
                "prefixop" => [signs, kids].concat(),
                "postfixop" => [kids, signs].concat(),
                _ => kids,
            }
        }
        if let Some(fence) = fence {
            list.insert(if left { list.len() } else { 0 }, fence)
        }
        list
    }
    fn punct_to_fence(&mut self, id: Id) -> bool {
        if !self.is(id, "punctuation") {
            return false;
        }
        let role = match self.nodes[id].role {
            "metric" => "metric",
            "vbar" => "neutral",
            "openfence" => "open",
            "closefence" => "close",
            _ => return false,
        };
        self.nodes[id].kind = "fence";
        self.role(id, role);
        true
    }
}
