//! Rows and cells of arrays, aligned equations and matrices.
use super::{
    items::{Check, Elem, Kind},
    parser::{P, bad},
    tree::{Id, REL, Tree, Val},
    units,
};
use crate::Result;

type Def = Vec<(&'static str, Val)>;

/// Settings a formula can change with \mathtoolsset.
#[derive(Clone, Debug)]
pub(super) struct Settings {
    pub gap: String,
    pub place: String,
    pub first: String,
    pub last: String,
    pub small: String,
    pub above: String,
    pub below: String,
    pub center: bool,
    pub raise: String,
    pub shift: String,
    pub narrow: String,
    pub unicode: bool,
    pub scripts: [String; 3],
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            gap: "1em".into(),
            place: "c".into(),
            first: String::new(),
            last: String::new(),
            small: "c".into(),
            above: ".2em".into(),
            below: ".2em".into(),
            center: false,
            raise: ".04em".into(),
            shift: "-.04em".into(),
            narrow: "-.08em".into(),
            unicode: false,
            scripts: Default::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Style {
    #[default]
    Plain,
    Aligned,
    Multline,
    Multlined,
    /// Columns that fill the measure, with an empty first one or not.
    Full {
        padded: bool,
        center: bool,
    },
}
#[derive(Clone, Debug, Default)]
pub(super) struct Array {
    pub style: Style,
    pub table: Vec<Id>,
    pub row: Vec<Id>,
    pub frame: Vec<&'static str>,
    pub fill: Vec<usize>,
    pub def: Def,
    pub dashed: bool,
    pub closes: bool,
    pub cases: bool,
    pub cases_env: Option<String>,
    pub numbered: bool,
    pub number_cases: bool,
    pub open: Option<String>,
    pub close: Option<String>,
    pub ragged: bool,
    pub shove: Option<&'static str>,
    pub pairs: usize,
    pub loose_label: bool,
    pub flush: Option<usize>,
    pub gap: Option<f64>,
    pub color: [String; 2],
    pub columns: Vec<String>,
    pub arrow: [String; 2],
    pub colored: bool,
    pub widest: usize,
}
impl Array {
    pub fn set(&mut self, key: &'static str, v: impl Into<Val>) {
        let v = v.into();
        match self.def.iter_mut().find(|d| d.0 == key) {
            Some(d) => d.1 = v,
            None => self.def.push((key, v)),
        }
    }
    fn get(&self, key: &str) -> Option<String> {
        self.def.iter().find(|d| d.0 == key).map(|d| d.1.to_string()).filter(|s| !s.is_empty())
    }
    pub fn list(&self, key: &str) -> Vec<String> {
        self.get(key).map(|s| s.split(' ').map(str::to_owned).collect()).unwrap_or_default()
    }
    pub fn row_spacing(&mut self, extra: &str) {
        let mut rows = self.list("rowspacing");
        let Some(first) = rows.first() else { return };
        let gap = *self.gap.get_or_insert_with(|| units::to_em(first));
        let n = self.table.len();
        while rows.len() < n {
            rows.push(units::em(gap))
        }
        if n > 0 {
            rows[n - 1] = units::em((gap + units::to_em(extra)).max(0.));
        }
        self.set("rowspacing", rows.join(" "))
    }
    fn lines(&mut self) {
        let mut lines = self.list("rowlines");
        if !lines.is_empty() {
            if lines.len() == self.table.len() {
                self.frame.push("bottom");
                lines.pop();
                self.set("rowlines", lines.join(" "));
            } else if lines.len() + 1 < self.table.len() {
                self.set("rowlines", lines.join(" ") + " none");
            }
        }
        if let Some(gap) = self.gap.filter(|g| *g != 0.) {
            let mut rows = self.list("rowspacing");
            while rows.len() < self.table.len() {
                rows.push(format!("{gap}em"))
            }
            self.set("rowspacing", rows.join(" "));
        }
    }
    fn extend(&mut self, key: &'static str, most: usize) {
        let columns = self.list(key);
        if columns.len() > 1 {
            let all: Vec<_> = columns.iter().cycle().take(most.max(columns.len())).take(most).cloned().collect();
            self.set(key, all.join(" "))
        }
    }
}
pub(super) fn alignment(s: &str) -> String {
    let names = s.chars().filter_map(|c| match c {
        'l' => Some("left"),
        'r' => Some("right"),
        'c' => Some("center"),
        _ => None,
    });
    names.collect::<Vec<_>>().join(" ")
}
pub(super) fn place(a: &mut Array, at: Option<&str>) {
    let at = match super::parser::trim(at.unwrap_or("")) {
        "" => return,
        "t" => "baseline 1",
        "b" => "baseline -1",
        "c" => "axis",
        s => s,
    };
    a.set("align", at.to_owned())
}
/// An operator at the start of a cell keeps the space it has inside a row.
fn lead(t: &mut Tree, nodes: &mut Vec<Id>) {
    let empty = |t: &Tree, n: Id| t.kid(n, 0).is_none_or(|r| t.nodes[r].kids.is_empty());
    let first = nodes.iter().find(|n| t.kind(**n) != "mspace" && (t.kind(**n) != "TeXAtom" || !empty(t, **n)));
    let Some(&n) = first else { return };
    if t.embellished(n) || t.kind(n) == "TeXAtom" && t.nodes[n].class == Some(REL) {
        let mi = t.node("mi", &[]);
        nodes.insert(0, mi)
    }
}

impl P<'_> {
    /// Work on the open table. The stack is free meanwhile.
    pub fn in_table<T>(&mut self, f: impl FnOnce(&mut Self, &mut Vec<Id>, &mut Array) -> Result<T>) -> Result<T> {
        let none = || bad("command outside a table");
        let mut e = self.stack.pop().ok_or_else(none)?;
        let Kind::Array(a) = &mut e.kind else { return Err(none()) };
        let out = f(self, &mut e.nodes, a);
        self.stack.push(e);
        out
    }
    pub fn end_entry(&mut self, nodes: &mut Vec<Id>, a: &mut Array) -> Result<()> {
        let lead_from = match a.style {
            Style::Plain => false,
            Style::Multline | Style::Multlined => !a.table.is_empty(),
            _ => !a.row.is_empty(),
        };
        if lead_from {
            lead(&mut self.st.tree, nodes)
        }
        let cell = self.make("mtd", nodes, &[]);
        let t = &mut self.st.tree;
        match a.style {
            Style::Multline | Style::Multlined => {
                if let Some(s) = a.shove.take() {
                    t.attr(cell, "columnalign", s)
                }
            }
            Style::Plain => {
                let (left, right) = (a.fill.first() == Some(&0), a.fill.last() == Some(&nodes.len()));
                let side = match (left, right) {
                    (true, true) => Some("center"),
                    (true, false) => Some("right"),
                    (false, true) => Some("left"),
                    _ => None,
                };
                if let Some(s) = side {
                    t.attr(cell, "columnalign", s)
                }
                a.fill.clear();
                let [own, row] = &a.color;
                let color = [own, row].into_iter().chain(a.columns.get(a.row.len())).find(|c| !c.is_empty());
                if let Some(c) = color.cloned() {
                    t.attr(cell, "mathbackground", c);
                    a.color[0].clear();
                    a.colored = true;
                }
            }
            _ => {}
        }
        a.row.push(cell);
        nodes.clear();
        if a.pairs > 0 && a.row.len() > a.pairs {
            return Err(bad("too many columns"));
        }
        Ok(())
    }
    pub fn end_row(&mut self, a: &mut Array) -> Result<()> {
        let mut kind = "mtr";
        let mut row = std::mem::take(&mut a.row);
        match a.style {
            Style::Plain => {
                if a.numbered && row.len() == 3 {
                    row.rotate_right(1);
                    kind = "mlabeledtr";
                }
                a.color[1].clear();
            }
            Style::Multline | Style::Multlined => {
                if row.len() != 1 {
                    return Err(bad("two columns in a multline"));
                }
            }
            Style::Aligned | Style::Full { .. } => {
                if let Style::Full { padded, .. } = a.style {
                    while row.len() < a.pairs {
                        row.push(self.make("mtd", &[], &[]))
                    }
                    let mut all = vec![];
                    if padded {
                        all.push(self.make("mtd", &[], &[]))
                    }
                    let n = row.len();
                    for (i, pair) in row.chunks(2).enumerate() {
                        all.extend(pair);
                        if padded || 2 * i + 2 < n {
                            all.push(self.make("mtd", &[], &[]))
                        }
                    }
                    row = all;
                }
                a.widest = a.widest.max(row.len());
                if let Some(tag) = self.tag()? {
                    row.insert(0, tag);
                    kind = "mlabeledtr";
                    if a.loose_label {
                        let body = self.st.tree.kid(tag, 0).unwrap_or(tag);
                        let kids = std::mem::take(&mut self.st.tree.nodes[body].kids);
                        let kids: Vec<_> = kids.into_iter().flatten().collect();
                        let attrs = [("width", 0_f64.into()), ("lspace", "-1width".into())];
                        let pad = self.make("mpadded", &kids, &attrs);
                        self.st.tree.append(tag, pad);
                    }
                }
                self.st.tags.clear();
            }
        }
        let id = self.st.tree.node(kind, &row);
        a.table.push(id);
        Ok(())
    }
    fn end_table(&mut self, nodes: &mut Vec<Id>, a: &mut Array) -> Result<()> {
        if !nodes.is_empty() || !a.row.is_empty() {
            self.end_entry(nodes, a)?;
            self.end_row(a)?;
        }
        if a.style == Style::Multlined && a.table.len() > 1 {
            self.multline_gaps(a)
        }
        a.lines();
        match a.style {
            Style::Plain => {}
            Style::Multline | Style::Multlined => {
                let t = &mut self.st.tree;
                for (row, side) in [(a.table.first(), "left"), (a.table.last(), "right")] {
                    if let Some(cell) = row.and_then(|r| t.kid(*r, 0))
                        && t.explicit(cell, "columnalign").is_none()
                    {
                        t.attr(cell, "columnalign", side)
                    }
                }
                if let Some(tag) = self.tag()?
                    && let Some(last) = a.table.last_mut()
                {
                    let mut kids = self.st.tree.kids(*last);
                    kids.insert(0, tag);
                    *last = self.st.tree.node("mlabeledtr", &kids);
                }
                self.st.tags.end();
            }
            Style::Aligned | Style::Full { .. } => {
                self.st.tags.end();
                a.extend("columnalign", a.widest);
                a.extend("columnwidth", a.widest);
                a.extend("columnspacing", a.widest.saturating_sub(1));
                if matches!(a.style, Style::Full { center: true, .. }) && a.widest <= 2 {
                    a.def.retain(|d| d.0 != "width")
                }
            }
        }
        Ok(())
    }
    fn multline_gaps(&mut self, a: &Array) {
        let s = self.st.settings.clone();
        let or = |v: String| if v.is_empty() { s.gap.clone() } else { v };
        let (first, last) = (or(s.first.clone()), or(s.last.clone()));
        let side = |t: &Tree, c: Id| t.explicit(c, "columnalign").map(|v| v.to_string());
        let cell = |t: &Tree, r: Option<&Id>| r.and_then(|r| t.kid(*r, 0));
        if let Some(c) = cell(&self.st.tree, a.table.first())
            && side(&self.st.tree, c).as_deref() != Some("right")
        {
            let gap = self.make("mspace", &[], &[("width", first.into())]);
            self.st.tree.append(c, gap)
        }
        if let Some(c) = cell(&self.st.tree, a.table.last())
            && side(&self.st.tree, c).as_deref() != Some("left")
            && let Some(body) = self.st.tree.kid(c, 0)
        {
            let gap = self.make("mspace", &[], &[("width", last.into())]);
            self.st.tree.nodes[body].kids.insert(0, None);
            self.st.tree.set_kid(body, 0, Some(gap));
        }
    }
    fn table_node(&mut self, a: &mut Array) -> Id {
        let level = a.def.iter().position(|d| d.0 == "scriptlevel").map(|i| a.def.remove(i).1);
        let mut id = self.make("mtable", &a.table, &a.def);
        let table = id;
        let t = &mut self.st.tree;
        if let Some(Val::Number(n)) = level {
            t.nodes[id].mark.level = Some(n)
        }
        t.nodes[id].mark.ragged = a.ragged;
        if a.frame.len() == 4 {
            t.attr(id, "frame", if a.dashed { "dashed" } else { "solid" });
        } else if !a.frame.is_empty() {
            t.attr(id, "frame", "");
            id = t.node("menclose", &[id]);
            t.attr(id, "notation", a.frame.join(" "));
            let lined = |a: &Array, k| a.get(k).is_some_and(|s| s != "none");
            if let Some(rows) = a.get("rowlines") {
                let head = rows.trim_end_matches(" none");
                let rows = if head.len() < rows.len() && !head.ends_with("none") {
                    head.to_owned() + " none"
                } else {
                    head.into()
                };
                // The table was made before its lines are shortened.
                a.set("rowlines", rows);
            }
            if lined(a, "columnlines") || lined(a, "rowlines") {
                t.attr(id, "data-padding", 0.)
            }
        }
        if a.colored && t.explicit(table, "frame").is_none() {
            t.attr(table, "frame", "")
        }
        if a.open.is_some() || a.close.is_some() {
            let (open, close) = (a.open.take().unwrap_or_default(), a.close.take().unwrap_or_default());
            id = self.fenced(&open, id, &close, None)
        }
        id
    }
    /// Something that ends a cell, a row or the whole table.
    pub fn close_table(&mut self, top: &mut Elem, item: Elem) -> Result<Check> {
        let Kind::Array(a) = &mut top.kind else { return Err(bad("table")) };
        match item.kind {
            Kind::Entry | Kind::Row(_) => {
                self.end_entry(&mut top.nodes, a)?;
                if matches!(item.kind, Kind::Row(_)) {
                    self.end_row(a)?
                }
                top.env = super::parser::Env::default();
                Ok(Check::Stop)
            }
            _ => {
                self.end_table(&mut top.nodes, a)?;
                let table = Elem::node(self.table_node(a));
                if !a.closes {
                    return Ok(Check::Replace(vec![table, item]));
                }
                match item.kind {
                    Kind::Close => Ok(Check::Replace(vec![table])),
                    _ => Err(bad("missing closing brace")),
                }
            }
        }
    }

    /// The next cell. Text columns of a list of cases are read as text.
    pub fn entry(&mut self) -> Result<()> {
        self.push(Elem::new(Kind::Entry))?;
        let Some(a) = self.table() else { return Ok(()) };
        let numbered = a.number_cases;
        let env = a.cases_env.clone();
        if !a.cases && env.is_none() && !numbered {
            return Ok(());
        }
        let end = env.map(|e| format!("{{{e}}}"));
        let s = self.rest();
        let mut depth = 0;
        let mut close = None;
        let mut i = 0;
        while let Some(c) = s[i..].chars().next() {
            let tail = &s[i + c.len_utf8()..];
            let name = &tail[..super::parser::word(tail)];
            match c {
                '{' => depth += 1,
                '}' if depth == 0 => break,
                '}' => {
                    depth -= 1;
                    if depth == 0 && close.is_none() {
                        close = Some(i)
                    }
                }
                '&' if depth == 0 => return Err(bad("extra column in a list of cases")),
                '\\' if numbered => {
                    if depth == 0 {
                        if tail.starts_with('\\') || matches!(name, "cr" | "end" | "label") {
                            break;
                        }
                        i += name.len().max(tail.chars().next().map_or(0, char::len_utf8));
                    }
                }
                '\\' => {
                    let ends = end.as_ref().is_some_and(|e| name == "end" && tail[3..].trim_start().starts_with(e));
                    if tail.starts_with('\\') || ends || name == "cr" && tail.len() > 2 {
                        break;
                    }
                    i += tail.chars().next().map_or(0, char::len_utf8);
                }
                _ => {}
            }
            i += c.len_utf8();
        }
        let text = s[..i].to_owned();
        let start = text.trim_start();
        // A cell that is one \text group already says so.
        let boxed = start.strip_prefix("\\text").is_some_and(|r| super::parser::word(r) == 0)
            && close.is_some_and(|c| c + 1 == text.trim_end().len());
        if numbered || !boxed {
            let text = if numbered { start } else { super::parser::trim(&text) };
            let id = self.internal(text, Some(0.), None)?;
            self.push_node(id)?;
            self.i += i;
        }
        Ok(())
    }
    pub fn row_break(&mut self, plain: bool) -> Result<()> {
        let mut gap = None;
        if !plain {
            if self.rest().starts_with('*') {
                self.i += 1
            }
            if self.rest().starts_with('[')
                && let Some(s) = self.brackets()?.filter(|s| !s.is_empty())
            {
                let read = units::dimension(&s).filter(|(_, n)| s[*n..].trim().is_empty());
                gap = Some(read.ok_or_else(|| bad("row space without a dimension"))?.0);
            }
        }
        self.push(Elem::new(Kind::Row(true)))?;
        if let Some(a) = self.table() {
            if let Some(g) = gap {
                a.row_spacing(&g)
            }
            return Ok(());
        }
        if let Some(g) = gap {
            let n = self.make("mspace", &[], &[("depth", g.into())]);
            self.push_node(n)?
        }
        let n = self.make("mspace", &[], &[("linebreak", "newline".into())]);
        self.push_node(n)
    }
    pub fn line(&mut self, style: Option<&'static str>) -> Result<()> {
        let empty = self.top().nodes.is_empty();
        let Some(a) = self.table().filter(|_| empty) else { return Err(bad("line outside a table")) };
        let n = a.table.len();
        if n == 0 {
            a.frame.push("top");
            return Ok(());
        }
        let mut lines = a.list("rowlines");
        lines.resize(n.max(lines.len()), "none".into());
        lines[n - 1] = style.unwrap_or("solid").into();
        a.set("rowlines", lines.join(" "));
        Ok(())
    }
    pub fn fill(&mut self) -> Result<()> {
        let n = self.top().nodes.len();
        self.table().ok_or_else(|| bad("fill outside a table"))?.fill.push(n);
        Ok(())
    }
}
