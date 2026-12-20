//! Page-anchored, editable fixed-grid tables. Absolute cell boundaries
//! are rounded once, so adjacent cells cannot accumulate rounding error.
use super::{
    PageWriter, Result,
    text::{Content, paragraph},
    twips,
};
use crate::{
    BlockKind, Fragment,
    markup::Text,
    vdt::{Cell, Table},
};
use serde_json::json;
use std::fmt::Write;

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
    boundaries.into_iter().map(|n| twips(n, dpi)).collect()
}

fn borders(xml: &mut String, t: &Table, dpi: f64) -> Result<()> {
    let c = t.stroke;
    let size = (t.stroke_width * 576. / dpi).round().clamp(2., 96.) as i64;
    xml.push_str("<w:tcBorders>");
    for side in ["top", "left", "bottom", "right"] {
        if c.a == 0 || t.stroke_width <= 0. {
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

impl PageWriter<'_, '_> {
    fn cell(&mut self, xml: &mut String, f: &Fragment, c: &Cell) -> Result<()> {
        let lines = &f.lines[c.lines.clone()];
        let Some(first) = lines.first() else {
            super::anchor(xml, 20, "")?;
            xml.push_str("</w:p>");
            return Ok(());
        };
        let text = Text::plain(&c.content, 0);
        let size = first.line.runs.first().map_or(first.line.height, |r| r.size);
        let ctx = Content { text: Some(&text), offset: 0, note_prefix: 0, size, role: "cell" };
        let (body, log) = self.lines(lines, &ctx)?;
        let (open, close) = if let Some(id) = f.anchor.as_deref().or_else(|| match &self.view.block(f.block)?.kind {
            BlockKind::Resource(key) => Some(key.as_ref()),
            _ => None,
        }) {
            if let Some(res) = self.view.document().resource(id) {
                self.writer.review.resource(res)?;
            }
            let block = format!("r{id}:cell:{}:{}", c.row, c.column);
            let target = json!({"kind":"resource","resourceId":id,"field":"cell","row":c.row,"col":c.column});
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
        // Keep a continuous fill behind adjacent header cells. Individual
        // Word cell shadings alone can expose seams at fractional scales.
        for row in &rows {
            let mut bands = Vec::<(crate::Rect, crate::Color)>::new();
            for c in row.iter().filter(|c| c.fill.a > 0 && c.row_span == 1) {
                if let Some((r, fill)) = bands.last_mut()
                    && *fill == c.fill
                    && (r.right() - c.bounds.x).abs() < 1e-6
                    && (r.height - c.bounds.height).abs() < 1e-6
                {
                    *r = r.union(c.bounds);
                } else {
                    bands.push((c.bounds, c.fill));
                }
            }
            for (r, fill) in bands {
                let inside = r.expand(-t.stroke_width);
                if inside.width > 0. && inside.height > 0. {
                    self.shape(inside, 0., super::Shape::Panel(fill))?;
                }
            }
        }
        let xs = grid(xs, self.dpi);
        let ys = grid(ys, self.dpi);
        let x = xs[0];
        let y = ys[0];
        let w = xs[t.columns] - x;
        let mut xml = format!(
            r#"<w:tbl><w:tblPr><w:tblpPr w:leftFromText="0" w:rightFromText="0" w:topFromText="0" w:bottomFromText="0" w:vertAnchor="page" w:horzAnchor="page" w:tblpX="{x}" w:tblpY="{y}"/><w:tblOverlap w:val="overlap"/><w:tblW w:w="{w}" w:type="dxa"/><w:tblInd w:w="{x}" w:type="dxa"/><w:tblBorders><w:top w:val="nil"/><w:left w:val="nil"/><w:bottom w:val="nil"/><w:right w:val="nil"/><w:insideH w:val="nil"/><w:insideV w:val="nil"/></w:tblBorders><w:tblLayout w:type="fixed"/><w:tblCellMar>{MARGINS}</w:tblCellMar><w:tblLook w:val="0000"/></w:tblPr><w:tblGrid>"#
        );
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
                borders(&mut xml, t, self.dpi)?;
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
        self.tables.push((t.bounds, xml));
        Ok(())
    }
}
