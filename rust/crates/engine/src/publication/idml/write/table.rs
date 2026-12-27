//! Native InDesign table in an anchored text frame. Expand only missing
//! cells, never duplicate the text of a covered grid location.
use super::{
    Writer,
    colors::Paint,
    input::{Cell, Table},
    markup::{Attr, N, attr},
    story::{Entry, story},
};
use crate::{Error, Rect, Result};
use std::fmt::Write;

impl Writer<'_> {
    fn borders(&mut self, out: &mut String, t: &Table, c: &Cell) {
        let rules = t.rules.as_deref().unwrap_or("grid");
        let stroke = t
            .border_color
            .as_deref()
            .filter(|_| t.border_width_px > 0. && rules != "none")
            .and_then(|v| self.colors.paint(v));
        let ends = [c.col == 0, c.col + c.col_span >= t.column_edges.len() - 1];
        let [left, right] = if t.rtl { [ends[1], ends[0]] } else { ends };
        for (edge, outer) in [
            ("Top", c.row == 0),
            ("Left", left),
            ("Bottom", c.row + c.row_span >= t.row_edges.len() - 1),
            ("Right", right),
        ] {
            let on = rules == "grid"
                || (rules == "horizontal" && matches!(edge, "Top" | "Bottom"))
                || (rules == "outer" && outer);
            let ink = stroke.as_ref().filter(|_| on);
            let weight = if ink.is_some() { t.border_width_px * self.k } else { 0. };
            write!(out,r#" {edge}EdgeStrokeWeight="{}" {edge}EdgeStrokeColor="{}" {edge}EdgeStrokeType="StrokeStyle/$ID/Solid" {edge}EdgeStrokeTint="100""#,N(weight),Attr(Paint::id(ink))).expect("String writer");
            if ink.is_some_and(|p| p.overprint) {
                write!(out, r#" {edge}EdgeStrokeOverprint="true""#).expect("String writer")
            }
        }
    }
    fn cell(&mut self, out: &mut String, t: &Table, id: &str, c: &Cell) {
        let fill = c.background.as_deref().and_then(|css| self.colors.paint(css));
        let (col, row) = (c.col, c.row);
        let mut left = 0.;
        let mut right = 0.;
        let mut baseline = None;
        let mut body = String::new();
        if let Some(text) = c.item.as_ref().filter(|s| !s.lines.is_empty()) {
            left = ((text.bbox.x - c.rect.x) * self.k).max(0.);
            right = ((c.rect.right() - text.bbox.right()) * self.k).max(0.);
            baseline = Some(((text.lines[0].baseline - c.rect.y) * self.k).max(0.));
            let mut item = Entry::new(text);
            if text.vertical() {
                for line in &mut item.text.to_mut().lines {
                    line.vertical = false
                }
            }
            body = self.paragraphs(&[item], false);
        }
        let (l, r) = (N(left), N(right));
        write!(out,r#"<Cell Self="{id}i{col}_{row}" Name="{col}:{row}" RowSpan="{}" ColumnSpan="{}" AppliedCellStyle="CellStyle/$ID/[None]" AppliedCellStylePriority="0" TextTopInset="0" TextLeftInset="{l}" TextBottomInset="0" TextRightInset="{r}" TopInset="0" LeftInset="{l}" BottomInset="0" RightInset="{r}" VerticalJustification="TopAlign""#,c.row_span,c.col_span).expect("String writer");
        if let Some(v) = baseline {
            attr(out, "FirstBaselineOffset", "FixedHeight");
            attr(out, "MinimumFirstBaselineOffset", N(v))
        }
        attr(out, "ClipContentToTextCell", false);
        attr(out, "FillColor", Attr(Paint::id(fill.as_ref())));
        if let Some(p) = &fill
            && p.opacity < 1.
        {
            attr(out, "FillTint", N(p.opacity * 100.))
        }
        Paint::overprint(out, fill.as_ref(), None);
        self.borders(out, t, c);
        out.push('>');
        if body.is_empty() {
            out.push_str(r#"<ParagraphStyleRange AppliedParagraphStyle="ParagraphStyle/$ID/NormalParagraphStyle"><CharacterStyleRange AppliedCharacterStyle="CharacterStyle/$ID/[No character style]"/></ParagraphStyleRange>"#)
        } else {
            out.push_str(&body)
        }
        out.push_str("</Cell>");
    }
    pub(super) fn table(&mut self, t: &Table, index: usize) -> Result<String> {
        let cols = t.column_edges.len().saturating_sub(1);
        let rows = t.row_edges.len().saturating_sub(1);
        if rows == 0 || cols == 0 {
            return Ok(String::new());
        }
        let slots = rows.checked_mul(cols).filter(|n| *n <= 1_000_000).ok_or(Error::Limit("IDML table cells"))?;
        let mut grid = vec![None; slots];
        for c in &t.cells {
            if c.row >= rows
                || c.col >= cols
                || c.row_span == 0
                || c.col_span == 0
                || c.row_span > rows - c.row
                || c.col_span > cols - c.col
            {
                return Err(Error::Export("IDML cell lies outside the table".into()));
            }
            for r in c.row..c.row + c.row_span {
                for k in c.col..c.col + c.col_span {
                    if grid[r * cols + k].replace(c).is_some() {
                        return Err(Error::Export("overlapping IDML cells".into()));
                    }
                }
            }
        }
        let page = index + 1;
        if t.cells.iter().any(|c| c.item.as_ref().is_some_and(|t| t.vertical())) {
            self.warn(
                "text.vertical.table",
                format!("Page {page}: a table set vertically is written turned, its cells horizontal stories"),
            );
        }
        if t.frame_radii.iter().any(|&v| v > 0.) {
            self.warn(
                "table.radius",
                format!(
                    "Page {page}: a table's rounded frame is written square (InDesign tables have no corner radius)"
                ),
            );
        }
        let id = self.ids.next();
        let story_id = self.ids.next();
        let direction = if t.rtl { "RightToLeft" } else { "LeftToRight" };
        let mut xml = format!(
            r#"<ParagraphStyleRange AppliedParagraphStyle="ParagraphStyle/$ID/NormalParagraphStyle" SpaceBefore="0" SpaceAfter="0" LeftIndent="0" FirstLineIndent="0"><CharacterStyleRange AppliedCharacterStyle="CharacterStyle/$ID/[No character style]"><Table Self="{id}" HeaderRowCount="0" FooterRowCount="0" BodyRowCount="{rows}" ColumnCount="{cols}" AppliedTableStyle="TableStyle/$ID/[No table style]" TableDirection="{direction}Direction" SpaceBefore="0" SpaceAfter="0" TopBorderStrokeWeight="0" LeftBorderStrokeWeight="0" BottomBorderStrokeWeight="0" RightBorderStrokeWeight="0">"#
        );
        for (i, pair) in t.row_edges.windows(2).enumerate() {
            let h = N(((pair[1] - pair[0]) * self.k).max(0.5));
            write!(
                xml,
                r#"<Row Self="{id}Row{i}" Name="{i}" SingleRowHeight="{h}" MinimumHeight="{h}" MaximumHeight="{h}" AutoGrow="false"/>"#
            )?;
        }
        for (i, pair) in t.column_edges.windows(2).enumerate() {
            let w = N(((pair[1] - pair[0]) * self.k).max(0.5));
            write!(xml, r#"<Column Self="{id}Column{i}" Name="{i}" SingleColumnWidth="{w}"/>"#)?;
        }
        for (i, slot) in grid.into_iter().enumerate() {
            let (row, col) = (i / cols, i % cols);
            if i.is_multiple_of(256) {
                self.cancel.check()?
            }
            if let Some(c) = slot {
                if c.row == row && c.col == col {
                    self.cell(&mut xml, t, &id, c)
                }
            } else {
                self.cell(&mut xml, t, &id, &Cell { row, col, row_span: 1, col_span: 1, ..Default::default() })
            }
        }
        xml.push_str("</Table></CharacterStyleRange></ParagraphStyleRange>");
        if self.styles.ready {
            self.book.stories.push(story(&story_id, &xml, false, false))
        }
        let b = if t.rotate != 0. {
            t.rect
        } else {
            Rect { height: t.rect.height + 14. / self.k, width: t.rect.width + 1. / self.k, ..t.rect }
        };
        let (matrix, path) = self.space.geometry(b, t.rotate);
        let mut out = format!(
            r#"<TextFrame Self="{}" ParentStory="{story_id}" PreviousTextFrame="n" NextTextFrame="n" ContentType="TextType" ItemLayer="ulayer" ItemTransform="{matrix}" AppliedObjectStyle="ObjectStyle/$ID/[None]" FillColor="Swatch/None" StrokeColor="Swatch/None" StrokeWeight="0" Name="Table">{path}<TextFramePreference TextColumnCount="1" FirstBaselineOffset="AscentOffset" VerticalJustification="TopAlign" InsetSpacing="0 0 0 0" AutoSizingType="Off" IgnoreWrap="true"/></TextFrame>"#,
            self.ids.next()
        );
        for c in &t.cells {
            if let Some(image) = &c.image {
                self.image(&mut out, image, index)?
            }
        }
        Ok(out)
    }
}
