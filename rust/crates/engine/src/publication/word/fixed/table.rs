//! Page-anchored, editable fixed-grid tables. Round the page anchor and
//! cumulative offsets inside the table separately, as Word does.
use super::{
    PageWriter, Result,
    text::{Content, paragraph},
    twips,
};
use crate::{
    BlockKind, Color, Fragment, Rect,
    markup::Text,
    vdt::{Cell, Table, TableRules},
};
use serde_json::json;
use std::{collections::BTreeMap, fmt::Write};

const MARGINS: &str = r#"<w:top w:w="0" w:type="dxa"/><w:left w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/>"#;

// If every cell across a boundary is merged, no geometry is lost by
// distributing the unobservable grid lines uniformly in that span.
fn grid(mut boundaries: Vec<f64>, dpi: f64) -> Vec<i64> {
    let mut previous = 0;
    for i in 1..boundaries.len() {
        if !boundaries[i].is_finite() {
            continue;
        }
        let from = boundaries[previous];
        let step = (boundaries[i] - from) / (i - previous) as f64;
        for (k, v) in boundaries[previous + 1..i].iter_mut().enumerate() {
            *v = from + (k + 1) as f64 * step;
        }
        previous = i;
    }
    let origin = boundaries[0];
    boundaries.into_iter().map(|n| twips(n - origin, dpi)).collect()
}

fn borders(xml: &mut String, t: &Table, cell: &Cell, row: usize, dpi: f64) -> Result<()> {
    let c = t.stroke;
    let size = (t.stroke_width * 576. / dpi).round().clamp(2., 96.) as i64;
    xml.push_str("<w:tcBorders>");
    let edges = match t.rules {
        TableRules::Grid => [true; 4],
        TableRules::Horizontal => [true, false, true, false],
        TableRules::Outer => {
            [row == 0, cell.column == 0, row + 1 == t.rows, cell.column + cell.column_span == t.columns]
        }
        TableRules::None | TableRules::Booktabs(_) => [false; 4],
    };
    for (side, stroke) in ["top", "left", "bottom", "right"].into_iter().zip(edges) {
        if !stroke || c.a == 0 || t.stroke_width <= 0. {
            write!(xml, r#"<w:{side} w:val="nil"/>"#)?;
        } else {
            write!(
                xml,
                r#"<w:{side} w:val="single" w:sz="{size}" w:space="0" w:color="{:02X}{:02X}{:02X}"/>"#,
                c.r, c.g, c.b
            )?;
        }
    }
    xml.push_str("</w:tcBorders>");
    Ok(())
}

// Horizontal runs followed by adjacent rows with the same column interval.
// Keep first occurrence order, including for non-contiguous equal fills.
fn shading(table: &Table) -> Vec<(Color, Rect)> {
    let mut index = BTreeMap::new();
    let mut groups = Vec::<(Color, Vec<&Cell>)>::new();
    for cell in table.cells.iter().filter(|c| c.fill.a > 0) {
        let c = cell.fill;
        let slot = *index.entry([c.r, c.g, c.b, c.a]).or_insert_with(|| {
            let i = groups.len();
            groups.push((c, vec![]));
            i
        });
        groups[slot].1.push(cell);
    }
    let mut out = Vec::<(Color, Rect)>::new();
    for (fill, cells) in groups {
        if cells.len() < 2 {
            continue;
        }
        let mut above = BTreeMap::<(usize, usize), usize>::new();
        let mut cells = cells.into_iter().peekable();
        while let Some(c) = cells.next() {
            let mut r = c.bounds;
            let mut end = c.column + c.column_span;
            while let Some(next) =
                cells.next_if(|item| item.row == c.row && item.column == end && item.row_span == c.row_span)
            {
                end += next.column_span;
                r = r.union(next.bounds);
            }
            if let Some(&j) = above.get(&(c.column, end))
                && (out[j].1.bottom() - r.y).abs() < 1e-6
            {
                out[j].1 = out[j].1.union(r);
            } else {
                above.insert((c.column, end), out.len());
                out.push((fill, r));
            }
        }
    }
    out
}

impl PageWriter<'_, '_> {
    fn cell(&mut self, xml: &mut String, f: &Fragment, c: &Cell) -> Result<()> {
        let lines = &f.lines[c.lines.clone()];
        let Some(first) = lines.first() else {
            super::anchor(xml, 20, "")?;
            xml.push_str("</w:p>");
            return Ok(());
        };
        let plain;
        let text = if let Some(rich) = c.rich_text.as_deref() {
            rich
        } else {
            plain = Text::plain(&c.content, 0);
            &plain
        };
        let size = first.line.runs.first().map_or(first.line.height, |r| r.size);
        let ctx = Content { text: Some(text), offset: 0, note_prefix: 0, size, role: "cell" };
        let (body, log) = self.lines(lines, &ctx)?;
        let (open, close) = if let Some(id) = f.anchor.as_deref().or_else(|| match &self.view.block(f.block)?.kind {
            BlockKind::Resource(key) => Some(key.as_ref()),
            _ => None,
        }) && let Some(column) = c.source_column
            && let Some(res) = self.view.document().resource(id)
        {
            self.writer.review.resource(self.view.document(), res)?;
            let block = format!("r{id}:cell:{}:{column}", c.row);
            let target = json!({"kind":"resource","resourceId":id,"field":"cell","row":c.row,"col":column});
            self.bookmark(log, block, self.chapter_base + f.block.chapter, "cell", Some(target))?
        } else {
            Default::default()
        };
        let indent = twips(first.origin().x - c.bounds.x, self.dpi).max(0);
        let gap = twips(first.bounds.y - c.bounds.y, self.dpi).max(0);
        let pitch = twips(first.line.height, self.dpi).clamp(20, 31680);
        xml.push_str(&paragraph("Cell", pitch, first.line.rtl, "left", [indent, 0, 0], gap)?);
        write!(xml, "{open}{body}{close}</w:p>")?;
        Ok(())
    }

    // A native Word float cannot be turned. Its trailing anchor and
    // final paragraph also need 80 twips at the foot of the sheet.
    pub(super) fn floating_table(&self, f: &Fragment, t: &Table) -> bool {
        let r = t.bounds;
        f.transform == crate::Transform::IDENTITY
            && r.x >= 0.
            && r.y >= 0.
            && r.right() <= self.page.bounds.width + 0.5
            && r.bottom() <= self.page.bounds.height - 80. * self.dpi / 1440.
    }

    pub(super) fn table(&mut self, f: &Fragment, t: &Table) -> Result<()> {
        if t.columns == 0 || t.rows == 0 {
            return Ok(());
        }
        let mut xs = vec![f64::NAN; t.columns + 1];
        let mut ys = vec![f64::NAN; t.rows + 1];
        xs[0] = t.bounds.x;
        xs[t.columns] = t.bounds.right();
        ys[0] = t.bounds.y;
        ys[t.rows] = t.bounds.bottom();
        let mut rows = vec![Vec::<&Cell>::new(); t.rows];
        for c in t.cells.iter() {
            xs[c.column] = c.bounds.x;
            xs[c.column + c.column_span] = c.bounds.right();
            ys[c.row] = c.bounds.y;
            ys[c.row + c.row_span] = c.bounds.bottom();
            for row in &mut rows[c.row..c.row + c.row_span] {
                row.push(c);
            }
        }
        let floating = self.floating_table(f, t);
        let (r, turn) = super::sheet_rect(t.bounds, f.transform);
        if turn == 0. {
            let inset = if matches!(t.rules, TableRules::Booktabs(_)) { 1. } else { t.stroke_width.max(1.) };
            for (fill, r) in shading(t) {
                let inner = if r.width <= 2. * inset || r.height <= 2. * inset { r } else { r.expand(-inset) };
                self.shape(inner, 0., super::Shape::Panel(fill))?;
            }
        }
        if let TableRules::Booktabs(rules) = &t.rules {
            for &rule in rules.iter() {
                self.rule(f.transform.bounds(rule), t.stroke)?;
            }
        }
        let xs = grid(xs, self.dpi);
        let ys = grid(ys, self.dpi);
        let x = twips(t.bounds.x, self.dpi);
        let y = twips(t.bounds.y, self.dpi);
        let w = xs[t.columns];
        let mut xml = String::from("<w:tbl><w:tblPr>");
        if floating {
            write!(
                xml,
                r#"<w:tblpPr w:leftFromText="0" w:rightFromText="0" w:topFromText="0" w:bottomFromText="0" w:vertAnchor="page" w:horzAnchor="page" w:tblpX="{x}" w:tblpY="{y}"/><w:tblOverlap w:val="overlap"/>"#
            )?;
        }
        let x = if floating { x } else { 0 };
        write!(
            xml,
            r#"<w:tblW w:w="{w}" w:type="dxa"/><w:tblInd w:w="{x}" w:type="dxa"/><w:tblBorders><w:top w:val="nil"/><w:left w:val="nil"/><w:bottom w:val="nil"/><w:right w:val="nil"/><w:insideH w:val="nil"/><w:insideV w:val="nil"/></w:tblBorders><w:tblLayout w:type="fixed"/><w:tblCellMar>{MARGINS}</w:tblCellMar><w:tblLook w:val="0000"/></w:tblPr><w:tblGrid>"#
        )?;
        for pair in xs.windows(2) {
            write!(xml, r#"<w:gridCol w:w="{}"/>"#, pair[1] - pair[0])?;
        }
        xml.push_str("</w:tblGrid>");
        for (r, row) in rows.iter_mut().enumerate() {
            row.sort_unstable_by_key(|c| c.column);
            let height = (ys[r + 1] - ys[r]).max(1);
            write!(xml, r#"<w:tr><w:trPr><w:cantSplit/><w:trHeight w:val="{height}" w:hRule="exact"/></w:trPr>"#)?;
            let mut cursor = 0;
            for c in row.iter() {
                for _ in cursor..c.column {
                    xml.push_str("<w:tc><w:p/></w:tc>");
                }
                cursor = c.column + c.column_span;
                let width = xs[cursor] - xs[c.column];
                write!(xml, r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/>"#)?;
                if c.column_span > 1 {
                    write!(xml, r#"<w:gridSpan w:val="{}"/>"#, c.column_span)?;
                }
                if c.row_span > 1 {
                    xml.push_str(if c.row == r { r#"<w:vMerge w:val="restart"/>"# } else { "<w:vMerge/>" });
                }
                borders(&mut xml, t, c, r, self.dpi)?;
                let fill = c.fill;
                if fill.a > 0 {
                    write!(
                        xml,
                        r#"<w:shd w:val="clear" w:color="auto" w:fill="{:02X}{:02X}{:02X}"/>"#,
                        fill.r, fill.g, fill.b
                    )?;
                }
                write!(xml, r#"<w:tcMar>{MARGINS}</w:tcMar><w:vAlign w:val="top"/></w:tcPr>"#)?;
                if c.row == r {
                    self.cell(&mut xml, f, c)?;
                } else {
                    super::anchor(&mut xml, 20, "")?;
                    xml.push_str("</w:p>");
                }
                xml.push_str("</w:tc>");
            }
            for _ in cursor..t.columns {
                xml.push_str("<w:tc><w:p/></w:tc>");
            }
            xml.push_str("</w:tr>");
        }
        xml.push_str("</w:tbl>");
        if floating {
            self.tables.push((r, xml));
            self.foreground.push(r);
        } else {
            // An editable table in an anchored text box needs a final
            // paragraph and a single transform for the entire grid.
            super::anchor(&mut xml, 20, "")?;
            xml.push_str("</w:p>");
            self.shape(r, turn, super::Shape::Text { role: "table", xml: &xml, vertical: false })?;
        }
        for img in t.cells.iter().filter_map(|c| c.image.as_deref()) {
            self.placed_image(img, true, f.transform)?;
        }
        Ok(())
    }
}
