//! Page-anchored, editable fixed-grid tables. Round the page anchor and
//! cumulative offsets inside the table separately, as Word does.
use super::{
    PageWriter, Result,
    text::{Content, paragraph},
    twips,
};
use crate::{
    Color, Fragment, PlacedLine, Rect, Transform,
    exercises::AnswerBox,
    markup::Text,
    paint::{Ink, Shape, Winding, boxes::Outline},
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

/// The cells of a table with a round frame keep only the inner rules: the
/// frame is a drawing.
fn borders(xml: &mut String, t: &Table, cell: &Cell, row: usize, round: bool, dpi: f64) -> Result<()> {
    let c = t.stroke;
    let size = (t.stroke_width * 576. / dpi).round().clamp(2., 96.) as i64;
    xml.push_str("<w:tcBorders>");
    let outer = [row == 0, cell.column == 0, row + 1 == t.rows, cell.column + cell.column_span == t.columns];
    let frame = round && t.rules != TableRules::Horizontal;
    let edges = match t.rules {
        TableRules::Grid => [true; 4],
        TableRules::Horizontal => [true, false, true, false],
        TableRules::Outer => outer,
        TableRules::None | TableRules::Booktabs(_) => [false; 4],
    };
    for (side, (stroke, end)) in ["top", "left", "bottom", "right"].into_iter().zip(edges.into_iter().zip(outer)) {
        if !stroke || (frame && end) || c.a == 0 || t.stroke_width <= 0. {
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
        // Fills of a round table are cut by its corners, so all are drawings.
        if cells.len() < 2 && table.frame.is_none() {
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

// Word permits a distinct first-line indent, followed by one indent
// shared by all later lines. A new pitch or another change of start
// position requires a new paragraph, not a third forced line break.
// Derive pitch from rounded baseline positions to avoid cumulative drift.
fn groups(lines: &[PlacedLine], dpi: f64, mut emit: impl FnMut(usize, usize, i64) -> Result<()>) -> Result<()> {
    let first = &lines[0];
    let mut height = lines
        .get(1)
        .map(|l| twips(l.baseline() - first.baseline(), dpi))
        .filter(|n| (20..=31680).contains(n))
        .unwrap_or_else(|| twips(first.line.height, dpi).clamp(20, 31680));
    let mut base = first.baseline();
    let mut top = -0.8 * height as f64;
    let mut from = 0;
    for (i, line) in lines.iter().enumerate().skip(1) {
        top += height as f64;
        let mut h = ((twips(line.baseline() - base, dpi) as f64 - top) * 1.25).round() as i64;
        let reset = !(20..=31680).contains(&h) || line.baseline() <= lines[i - 1].baseline();
        if reset {
            h = h.clamp(20, 31680);
            base = line.baseline();
            top = -0.8 * h as f64;
        }
        let edge = |l: &PlacedLine| if l.line.rtl { l.advance_bounds().right() } else { l.origin().x };
        if reset
            || h != height
            || line.line.rtl != lines[from].line.rtl
            || (i > from + 1 && (edge(line) - edge(&lines[from + 1])).abs() >= 0.05)
        {
            emit(from, i, height)?;
            from = i;
        }
        height = h;
    }
    emit(from, lines.len(), height)
}

impl PageWriter<'_, '_> {
    /// `row` is the one in the book, unless the cell repeats a header.
    fn cell(&mut self, xml: &mut String, f: &Fragment, (row, c): (Option<usize>, &Cell)) -> Result<()> {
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
        let ctx = Content {
            text: Some(text),
            offset: 0,
            note_prefix: 0,
            size,
            role: "cell",
            justify_last: false,
            style: None,
        };
        let mut log = super::super::map::Fragment::default();
        let mut open_at = 0;
        groups(lines, self.dpi, |from, to, pitch| {
            let head = &lines[from];
            let rtl = head.line.rtl;
            let indent = |l: &PlacedLine| {
                if rtl { c.bounds.right() - l.advance_bounds().right() } else { l.origin().x - c.bounds.x }
            };
            let start = indent(head);
            let rest = indent(&lines[(from + 1).min(to - 1)]);
            let gap = if from == 0 {
                twips(head.baseline() - c.bounds.y - 0.8 * pitch as f64 * self.dpi / 1440., self.dpi).max(0)
            } else {
                xml.push_str("</w:p>");
                0
            };
            let offsets = [twips(rest, self.dpi), 0, twips(start - rest, self.dpi)];
            let tabs = self.tabs(&lines[from..to], c.bounds.x, offsets[0])?;
            xml.push_str(&paragraph("Cell", pitch, rtl, "left", offsets, gap, tabs.xml())?);
            if from == 0 {
                open_at = xml.len();
            }
            for (i, l) in lines[from..to].iter().enumerate() {
                if i != 0 {
                    xml.push_str("<w:r><w:br/></w:r>");
                }
                if from + i != 0 {
                    log.unit(None);
                    log.text.push('\n');
                }
                self.line(xml, &mut log, l, &ctx, tabs.line(i))?;
            }
            Ok(())
        })?;
        let chapter = self.chapter_base + f.block.chapter;
        let (open, close) = if let Some(column) = c.source_column
            && let Some(id) = self.review_resource(f)?
        {
            if let Some(row) = row {
                let block = format!("r{id}:cell:{row}:{column}");
                let target = json!({"kind":"resource","resourceId":id.as_ref(),"field":"cell","row":row,"col":column});
                self.bookmark(log, block, chapter, "cell", Some(target))?
            } else {
                // The head of the table once more. A reader must not take it for a new row.
                log.project(vec![None; log.units]);
                self.bookmark(log, format!("r{id}:head:{column}"), chapter, "cell", Some(json!({"kind":"generated"})))?
            }
        } else {
            Default::default()
        };
        // All paragraphs are one field in the review map.
        xml.insert_str(open_at, &open);
        write!(xml, "{close}</w:p>")?;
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

    /// The drawn part of an exercise, such as a word search or a column of
    /// figures: its paths, and each of its words at its place.
    fn answer_sheet(&mut self, f: &Fragment, t: &Table, sheet: &AnswerBox) -> Result<()> {
        let axes = Transform::translation(t.bounds.origin()).then(f.transform);
        let shapes: Vec<_> = sheet.shapes().map(|s| s.transformed(axes)).collect();
        self.drawing(&shapes)?;
        for line in t.cells.iter().flat_map(|c| &f.lines[c.lines.clone()]) {
            self.authored = self.drawn_words(f, line.text());
            let written = self.text_box(None, std::slice::from_ref(line), "label", line.bounds, None, f.transform);
            self.authored = None;
            written?;
        }
        Ok(())
    }

    pub(super) fn table(&mut self, f: &Fragment, t: &Table) -> Result<()> {
        if t.columns == 0 || t.rows == 0 {
            return Ok(());
        }
        if let Some(sheet) = &t.answer {
            return self.answer_sheet(f, t, sheet);
        }
        let placed = t;
        let t = &*placed.compact();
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
        let round = turn == 0. && t.frame.is_some();
        if turn == 0. {
            let inset = if matches!(t.rules, TableRules::Booktabs(_)) { 1. } else { t.stroke_width.max(1.) };
            for (fill, r) in shading(t) {
                if round {
                    let path = Outline::new(r, t.corner_radii(r), None).path([0.; 4]);
                    self.drawing(&[Shape::filled(path, Ink::Solid(fill), Winding::NonZero)])?;
                    continue;
                }
                let inner = if r.width <= 2. * inset || r.height <= 2. * inset { r } else { r.expand(-inset) };
                self.shape(inner, 0., super::Shape::Panel(fill))?;
            }
        }
        if round && let Some(line) = t.frame_line() {
            self.drawing(&[line])?;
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
                borders(&mut xml, t, c, r, round, self.dpi)?;
                let fill = c.fill;
                if fill.a > 0 && !round {
                    write!(
                        xml,
                        r#"<w:shd w:val="clear" w:color="auto" w:fill="{:02X}{:02X}{:02X}"/>"#,
                        fill.r, fill.g, fill.b
                    )?;
                }
                write!(xml, r#"<w:tcMar>{MARGINS}</w:tcMar><w:vAlign w:val="top"/></w:tcPr>"#)?;
                if c.row == r {
                    let row = Some(placed.whole_row(r)).filter(|&row| !placed.is_repeated(row));
                    self.cell(&mut xml, f, (row, c))?;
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
        for cell in t.cells.iter() {
            self.equations(&f.lines[cell.lines.clone()], f.transform)?;
        }
        for img in t.cells.iter().filter_map(|c| c.image.as_deref()) {
            self.placed_image(img, true, f.transform)?;
        }
        Ok(())
    }
}
