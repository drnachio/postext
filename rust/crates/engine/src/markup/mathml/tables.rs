//! Tables, which are matrices, cases or equations in lines, and scripts on
//! both sides of a base.
use super::convert::{Within, Writer};
use super::read::Element;
use super::tex::{argument, join};
use crate::markup::edges::{space, trim};

/// The cells of a row, without the label of one that has it.
fn cells<'a>(row: &'a Element<'a>) -> impl Iterator<Item = &'a Element<'a>> {
    row.elements().filter(|e| e.name() == "mtd").skip(usize::from(row.name() == "mlabeledtr"))
}

impl Writer {
    /// A table as an environment. `kind` comes from the fences around it.
    /// Without them it is `align` for the lines of a displayed formula that
    /// have labels, `aligned` for columns that go right and left in turn,
    /// `matrix` for centred ones and `array` for the rest.
    pub(super) fn table<'a>(&mut self, e: &'a Element<'a>, at: Within<'a>, kind: Option<&str>) -> String {
        let rows: Vec<_> = e.elements().filter(|e| matches!(e.name(), "mtr" | "mlabeledtr")).collect();
        let columns = rows.iter().map(|r| cells(r).count()).max().unwrap_or(0);
        let named = trim(e.attr("columnalign").unwrap_or("center")).split(space).filter(|s| !s.is_empty());
        let mut sides: Vec<_> = named
            .map(|side| match side {
                "left" => 'l',
                "right" => 'r',
                _ => 'c',
            })
            .take(columns)
            .collect();
        sides.resize(columns, sides.last().copied().unwrap_or('c'));
        let whole = at.table.is_some_and(|t| std::ptr::eq(t, e));
        let named = rows.iter().any(|r| r.set("id").is_some());
        let labelled = named || rows.iter().any(|r| r.name() == "mlabeledtr");
        let kind = kind.unwrap_or_else(|| {
            if whole && labelled {
                if named { "align" } else { "align*" }
            } else if columns > 1 && sides.iter().zip(['r', 'l'].iter().cycle()).all(|(a, b)| a == b) {
                "aligned"
            } else if sides.iter().all(|side| *side == 'c') {
                "matrix"
            } else {
                "array"
            }
        });
        let mut body = vec![];
        for row in rows {
            let cells: Vec<_> = cells(row).map(|c| self.row(c, Within { table: None, ..at })).collect();
            let mut line = cells.join(" & ");
            if kind.starts_with("align") && kind != "aligned" {
                let label = row.child(0).filter(|_| row.name() == "mlabeledtr").map(words).unwrap_or_default();
                if let Some(id) = row.set("id") {
                    line += &format!(" \\label{{{id}}}");
                } else if !label.is_empty() {
                    let bare = label.strip_prefix('(').and_then(|s| s.strip_suffix(')')).unwrap_or(&label);
                    if !bare.is_empty() {
                        line += &format!(" \\tag{{{bare}}}");
                    }
                }
            }
            body.push(line);
        }
        let spec = if kind == "array" { format!("{{{}}}", sides.iter().collect::<String>()) } else { String::new() };
        format!("\\begin{{{kind}}}{spec} {} \\end{{{kind}}}", body.join(" \\\\ "))
    }

    /// Scripts after the base, and those after `mprescripts` before it.
    pub(super) fn multiscripts<'a>(&mut self, e: &'a Element<'a>, at: Within<'a>) -> String {
        let mut parts = e.elements().peekable();
        let base = parts.next().map(|e| self.element(e, at)).unwrap_or_default();
        // After the base and before it, each below and above.
        let mut sides = [[vec![], vec![]], [vec![], vec![]]];
        let mut side = 0;
        while let Some(part) = parts.next() {
            if part.name() == "mprescripts" {
                side = 1;
                continue;
            }
            sides[side][0].push(self.element(part, at));
            if let Some(above) = parts.next_if(|e| e.name() != "mprescripts") {
                sides[side][1].push(self.element(above, at));
            }
        }
        let [after, before] = sides.map(|[below, above]| {
            [('_', join(below)), ('^', join(above))]
                .into_iter()
                .filter(|(_, tex)| !tex.is_empty())
                .map(|(mark, tex)| format!("{mark}{}", argument(&tex)))
                .collect::<String>()
        });
        let before = if before.is_empty() { before } else { format!("{{}}{before}") };
        format!("{before}{}{after}", argument(&base))
    }
}

/// The words of a label, whatever its elements.
fn words(e: &Element<'_>) -> String {
    if e.child(0).is_none() { e.token() } else { e.elements().map(words).collect() }
}
