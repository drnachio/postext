//! Editable cells, merged areas, table notes and cell-level formatting.
use super::super::{
    Code, Error,
    format::{Alignment, ListKind},
    resources::{Properties, StyleKind},
    story::{Cell, CellKind, Table},
};
use super::{
    editions::slug,
    inline::{Env, Place},
    setup::rounded,
    style::pt,
    *,
};
use Severity::*;
use indexmap::IndexMap;

#[derive(Hash, Eq, PartialEq)]
pub(super) struct Key {
    source: String,
    size: Option<u64>,
    family: Option<String>,
    inset: Option<i64>,
    height: u64,
    border: u64,
    edge: String,
    fill: String,
    bold: Option<bool>,
}
fn hex(color: &Option<Value>) -> String {
    color.as_ref().and_then(|v| v["hex"].as_str()).unwrap_or_default().into()
}
fn mode<K>(values: IndexMap<K, usize>) -> Option<K> {
    values.into_iter().rev().max_by_key(|v| v.1).map(|p| p.0)
}
fn attr<'a>(p: &'a Properties, key: &str) -> Option<&'a str> {
    p.attrs.get(key).map(String::as_str)
}
fn num(p: &Properties, key: &str) -> Option<f64> {
    attr(p, key)?.parse::<f64>().ok().filter(|v| v.is_finite())
}
#[derive(Default)]
struct CellText {
    text: String,
    align: Option<Alignment>,
    size: Option<f64>,
    family: Option<String>,
    bold: bool,
    color: Option<Value>,
}
#[derive(Default)]
struct Stats {
    sizes: IndexMap<u64, usize>,
    families: IndexMap<String, usize>,
    insets: IndexMap<i64, usize>,
    headers: usize,
    bold: usize,
    fill: Option<Value>,
    color: Option<Value>,
}
const CONFLICT: &str = "Two table cells claim the same place (overlapping merges); the first one written keeps it";

impl<'p> Context<'p> {
    fn cell_text(&mut self, cell: &'p Cell, env: &mut Env<'p>) -> Result<CellText> {
        let mut lines = Vec::new();
        let mut t = CellText::default();
        let mut number = 0;
        for p in &cell.paragraphs {
            env.look = self.looks.ensure(p);
            let r = self.inline(p, env)?;
            let text = marks::line_breaks(r.text, true);
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            let look = &self.looks.all[env.look];
            if t.align.is_none() && !matches!(look.pf.align, Alignment::Left | Alignment::Justify) {
                t.align = Some(look.pf.align)
            }
            t.size.get_or_insert(look.cf.point_size);
            if t.family.is_none() {
                t.family = look.cf.font_family.clone()
            }
            if lines.is_empty() {
                t.bold = look.weight >= 600;
                t.color = self.palette.color(&mut self.rep, look.cf.fill_color.as_deref(), look.cf.fill_tint, None)?;
            }
            self.counts.paragraphs += 1;
            lines.push(match look.pf.list.as_ref().map(|l| l.kind) {
                Some(ListKind::Numbered) => {
                    number += 1;
                    format!("{number}. {text}")
                }
                Some(ListKind::Bullet) => format!("• {text}"),
                None => text.into(),
            });
        }
        t.text = lines.join("\n");
        Ok(t)
    }
    fn table_style(&mut self, table: &Table, stats: Stats) -> Result<String> {
        let named =
            table.table_style.as_deref().and_then(|id| self.doc.resources.styles.table.get(id)).filter(|s| !s.root);
        let tp = self
            .looks
            .resolver
            .computed(StyleKind::Table, table.table_style.as_deref().unwrap_or(""))
            .merged(&table.props);
        let border = num(&tp, "TopBorderStrokeWeight").unwrap_or(0.);
        let edge = if border > 0. {
            self.palette.color(
                &mut self.rep,
                attr(&tp, "TopBorderStrokeColor"),
                num(&tp, "TopBorderStrokeTint"),
                Some("table border"),
            )?
        } else {
            None
        };
        let size = mode(stats.sizes).map(f64::from_bits);
        let family = mode(stats.families);
        let inset = mode(stats.insets);
        let row = table.rows.iter().map(|r| r.height).filter(|n| *n > 0.).reduce(f64::min);
        let bold = stats.headers > 0 && stats.bold * 2 >= stats.headers;
        let key = Key {
            source: named.map(|s| s.id.clone()).unwrap_or_default(),
            size: size.map(f64::to_bits),
            family: family.clone(),
            inset,
            height: row.unwrap_or(9999.).min(9999.).to_bits(),
            border: border.to_bits(),
            edge: hex(&edge),
            fill: hex(&stats.fill),
            bold: (stats.headers > 0).then_some(bold),
        };
        if let Some(style) = self.table_styles.get(&key) {
            return Ok(style["id"].as_str().expect("assigned table style").into());
        }
        let name = named.filter(|s| !s.name.starts_with('[')).map_or("Table", |s| &s.name);
        let id = self.style_ids.take(&slug(name, "table", false));
        let mut style = json!({"id":id,"name":name,"borders":border>0.,"headerBold":bold,"headerBackgroundEnabled":stats.fill.is_some()});
        if let Some(size) = size {
            style["headerFontSize"] = pt(size);
            style["bodyFontSize"] = pt(size)
        }
        if let Some(f) = family.as_deref().filter(|v| !v.is_empty()) {
            style["bodyFontFamily"] = f.into();
            style["headerFontFamily"] = f.into()
        }
        if let Some(n) = inset {
            let inset = n as f64 / 10.;
            let ratio = self
                .looks
                .body
                .map(|i| &self.looks.all[i].cf)
                .filter(|c| c.point_size > 0.)
                .map_or(1.2, |c| c.leading / c.point_size);
            let fit = row.zip(size).map_or(inset, |(h, s)| (h - s * ratio) / 2.);
            style["cellPadding"] = pt(rounded((inset / 2.).max(inset.min(fit)), 100.))
        }
        if let Some(c) = edge {
            style["borderColor"] = c
        }
        if border > 0. {
            style["borderWidth"] = pt(border)
        }
        if let Some(c) = stats.fill {
            style["headerBackground"] = c
        }
        if let Some(c) = stats.color {
            style["headerColor"] = c
        }
        self.table_styles.insert(key, style);
        Ok(id)
    }
    pub fn inline_table(&mut self, table: &'p Table, outer: &mut Env<'p>) -> Result<()> {
        checkpoint(self.cancel)?;
        self.counts.tables += 1;
        let rows = if table.rows.is_empty() {
            table.cells.iter().map(|c| c.row.min(2000) + 1).max().unwrap_or(0)
        } else {
            table.rows.len()
        };
        let cols = if table.columns.is_empty() {
            table.cells.iter().map(|c| c.col.min(2000) + 1).max().unwrap_or(0)
        } else {
            table.columns.len()
        };
        self.grid_budget = self
            .grid_budget
            .checked_sub(rows.saturating_mul(cols.max(1)))
            .ok_or_else(|| Error::new(Code::TooLarge, "IDML table grids exceed the conversion limit"))?;
        let mut grid = vec![vec![Value::Null; cols]; rows];
        let mut env = Env {
            pending: std::mem::take(&mut outer.pending),
            place: Place::Snippet,
            target: outer.target,
            depth: outer.depth + 1,
            page_name: outer.page_name,
            in_note: outer.in_note,
            ..Default::default()
        };
        let mut stats = Stats::default();
        let sample = format!("table of {cols} × {rows}");
        for cell in &table.cells {
            checkpoint(self.cancel)?;
            let cp = self
                .looks
                .resolver
                .computed(StyleKind::Cell, cell.cell_style.as_deref().unwrap_or(""))
                .merged(&cell.props);
            for side in ["TextTopInset", "TextBottomInset", "TextLeftInset", "TextRightInset"] {
                let value = rounded(num(&cp, side).unwrap_or(4.) * 10., 1.) as i64;
                *stats.insets.entry(value).or_default() += 1;
            }
            let (r, c) = (cell.row, cell.col);
            if r >= rows || c >= cols {
                self.rep.add("tableCellOffGrid",Loss,"A table cell that stands outside its table's rows and columns is left out: the table has the cells of its grid only",Some(&sample));
                continue;
            }
            if !grid[r][c].is_null() {
                self.rep.add("tableSpanConflict", Warning, CONFLICT, Some(&sample));
                continue;
            }
            let t = self.cell_text(cell, &mut env)?;
            let mut out = json!({"content":t.text});
            let mut w = cell.col_span.min(cols - c);
            let mut h = cell.row_span.min(rows - r);
            if w != cell.col_span || h != cell.row_span {
                self.rep.add(
                    "tableSpanOffGrid",
                    Warning,
                    "A merged cell that runs past its table is cut at the table's edge",
                    Some(&sample),
                );
            }
            if let Some(end) = (c + 1..c + w).find(|&x| !grid[r][x].is_null()) {
                w = end - c
            }
            if let Some(end) = (r + 1..r + h).find(|&y| grid[y][c..c + w].iter().any(|v| !v.is_null())) {
                h = end - r;
                self.rep.add("tableSpanConflict", Warning, CONFLICT, Some(&sample));
            }
            if w > 1 {
                out["colSpan"] = w.into()
            }
            if h > 1 {
                out["rowSpan"] = h.into()
            }
            if let Some(a) = t.align {
                out["align"] = json!(a)
            }
            match attr(&cp, "VerticalJustification") {
                Some("CenterAlign") => out["verticalAlign"] = "middle".into(),
                Some("BottomAlign") => out["verticalAlign"] = "bottom".into(),
                _ => {}
            }
            let fill =
                self.palette.color(&mut self.rep, attr(&cp, "FillColor"), num(&cp, "FillTint"), Some("table cell"))?;
            if let Some(color) = &fill {
                out["background"] = color.clone()
            }
            if r < table.header_rows {
                out["isHeader"] = true.into();
                stats.headers += 1;
                stats.bold += usize::from(t.bold);
                if stats.fill.is_none() {
                    stats.fill = fill
                }
                if stats.color.is_none() {
                    stats.color = t.color
                }
            } else {
                if let Some(n) = t.size {
                    *stats.sizes.entry(n.to_bits()).or_default() += 1
                }
                if let Some(f) = t.family.filter(|s| !s.is_empty()) {
                    *stats.families.entry(f).or_default() += 1
                }
            }
            let label = if t.text.is_empty() { &sample } else { prefix(&t.text, 40) };
            if num(&cp, "RotationAngle").unwrap_or(0.) != 0. {
                self.rep.add(
                    "rotatedCell",
                    Loss,
                    "Text turned inside a table cell is set upright: Postext turns whole tables, not cells",
                    Some(label),
                );
            }
            if ["TopLeftDiagonalLine", "TopRightDiagonalLine"].iter().any(|k| attr(&cp, k) == Some("true")) {
                self.rep.add(
                    "diagonalCellLines",
                    Loss,
                    "Diagonal lines across a table cell are not drawn: the cell is set without them",
                    Some(label),
                );
            }
            if cell
                .paragraphs
                .iter()
                .flat_map(|p| &p.runs)
                .flat_map(|r| &r.content)
                .any(|i| matches!(i, Inline::Table { .. }))
            {
                self.rep.add(
                    "nestedTable",
                    Warning,
                    "A table inside a table cell is set as a table of its own after the outer one",
                    Some(&sample),
                )
            }
            if cell.kind == CellKind::Graphic {
                if let Some(item) = cell.items.iter().find(|i| i.graphic.is_some())
                    && let Some(id) = self.picture(item, Default::default())?
                {
                    let res = self.resources.last().expect("picture just added");
                    let pic = if res["kind"] == "bitmap" { &res["bitmap"] } else { &res["svg"] };
                    let cw: f64 = table.columns.iter().skip(c).take(w).map(|v| v.width).sum();
                    let ch: f64 = table.rows.iter().skip(r).take(h).map(|v| v.height).sum();
                    let pw = pic["width"].as_f64().unwrap_or(0.);
                    let ph = pic["height"].as_f64().unwrap_or(0.);
                    let fit = if [pw, ph, cw, ch].iter().all(|x| *x > 0.) { (ch * (pw / ph)) / cw } else { 1. };
                    out["image"] = json!({"resourceId":id,"width":rounded(fit.clamp(0.05,1.),1000.)})
                } else {
                    self.rep.add(
                        "emptyGraphicCell",
                        Info,
                        "A graphic cell that holds no picture is an empty cell",
                        Some(&sample),
                    )
                }
            }
            for row in grid.iter_mut().skip(r).take(h) {
                for slot in row.iter_mut().skip(c).take(w) {
                    *slot = json!({"content":"","hiddenBy":{"row":r,"col":c}});
                }
            }
            grid[r][c] = out;
        }
        let mut result = Vec::with_capacity(rows);
        for (r, mut row) in grid.into_iter().enumerate() {
            checkpoint(self.cancel)?;
            for v in row.iter_mut().filter(|v| v.is_null()) {
                *v = if r < table.header_rows { json!({"content":"","isHeader":true}) } else { json!({"content":""}) };
            }
            result.push(Value::Array(row));
        }
        let mut model = json!({});
        model["rows"] = Value::Array(result);
        if table.header_rows > 0 {
            model["headerRowCount"] = table.header_rows.min(rows).into()
        }
        if table.footer_rows > 0 {
            self.rep.count(
                "tableFooterRows",
                Warning,
                "Footer rows of a table are set as its last rows: Postext repeats header rows only",
                Some(&sample),
                table.footer_rows,
            )
        }
        let widths: Vec<_> = table.columns.iter().map(|c| c.width).collect();
        if widths.len() == cols && widths.iter().all(|w| *w > 0.) {
            let min = widths.iter().copied().fold(f64::INFINITY, f64::min);
            model["columnWidths"] = Value::Array(widths.iter().map(|w| rounded(w / min, 1000.).into()).collect());
        }
        let style = self.table_style(table, stats)?;
        let id = self.resource_ids.take("table");
        let total: f64 = widths.iter().sum();
        let mut resource = json!({"id":id,"typeId":"grid","kind":"table","createdAt":0,"updatedAt":0,
            "table":{"styleId":style},"placement":{"position":"here","span":"column","align":"left"}});
        resource["table"]["model"] = model;
        if total > 0. {
            resource["placement"]["width"] = pt(total)
        }
        if !env.snippet_notes.is_empty() {
            resource["note"] = env
                .snippet_notes
                .into_iter()
                .enumerate()
                .map(|(i, s)| format!("^{}^ {s}", i + 1))
                .collect::<Vec<_>>()
                .join(" \\\\ ")
                .into()
        }
        self.resources.push(resource);
        outer.pending = env.pending;
        outer.after.push(format!(r#"::resource{{id="{id}"}}"#));
        outer.after.extend(env.after);
        outer.before.extend(env.before);
        Ok(())
    }
}
