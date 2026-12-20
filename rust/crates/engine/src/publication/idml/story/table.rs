use super::{Cell, CellKind, Column, Element, Item, ItemKind, Properties, Row, RowBand, Table};
fn count(el: &Element, name: &str) -> usize {
    el.number(name).unwrap_or_default().round().max(0.) as usize
}
fn placement(name: &str) -> Option<(usize, usize)> {
    let (a, b) = name.split_once(':')?;
    if !a.bytes().chain(b.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((a.parse().ok()?, b.parse().ok()?))
}
impl Table {
    pub(super) fn begin(el: &mut Element) -> Self {
        let mut table = Self {
            id: el.string("Self"),
            table_style: el.reference("AppliedTableStyle"),
            header_rows: count(el, "HeaderRowCount"),
            footer_rows: count(el, "FooterRowCount"),
            body_rows: count(el, "BodyRowCount"),
            ..Self::default()
        };
        if el.number("BodyRowCount").is_none() {
            table.body_rows =
                el.named("Row").count().saturating_sub(table.header_rows).saturating_sub(table.footer_rows);
        }
        table.props = Properties::take_range(el);
        table
    }
    // Return the text cell to be read by the story walker. Nested tables
    // and notes use that same explicit stack.
    pub(super) fn add(&mut self, mut el: Element) -> Option<Element> {
        match el.local() {
            "Column" => self.columns.push(Column {
                width: el.number("SingleColumnWidth").unwrap_or_default(),
                props: Properties::from_owned(el, false),
            }),
            "Row" => self.rows.push(Row {
                height: el.number("SingleRowHeight").unwrap_or_default(),
                min_height: el.number("MinimumHeight"),
                auto_grow: el.boolean("AutoGrow") != Some(false),
                props: Properties::from_owned(el, false),
            }),
            "Cell" => {
                let (col, row) = el.attr("Name").and_then(placement).unwrap_or((self.cells.len(), 0));
                let graphic = el.attr("CellType") == Some("GraphicTypeCell");
                let mut cell = Cell {
                    id: el.string("Self"),
                    col,
                    row,
                    col_span: count(&el, "ColumnSpan").max(1),
                    row_span: count(&el, "RowSpan").max(1),
                    kind: if graphic { CellKind::Graphic } else { CellKind::Text },
                    cell_style: el.reference("AppliedCellStyle"),
                    props: Properties::take_range(&mut el),
                    paragraphs: Vec::new(),
                    items: Vec::new(),
                };
                if !graphic {
                    self.cells.push(cell);
                    return Some(el);
                }
                for c in el.into_elements() {
                    if let Some(kind) = ItemKind::parse(c.local()) {
                        cell.items.push(Item::read(c, kind, 0))
                    }
                }
                self.cells.push(cell)
            }
            _ => {}
        }
        None
    }
    /// Return the cell covering a coordinate, including a merged cell
    /// that originates in an earlier row or column.
    pub fn cell_at(&self, col: usize, row: usize) -> Option<&Cell> {
        self.cells.iter().find(|c| col >= c.col && col - c.col < c.col_span && row >= c.row && row - c.row < c.row_span)
    }
    /// Classify a row by the header and footer counts.
    pub fn row_band(&self, row: usize) -> RowBand {
        if row < self.header_rows {
            RowBand::Header
        } else if self.footer_rows > 0 && row >= self.rows.len().saturating_sub(self.footer_rows) {
            RowBand::Footer
        } else {
            RowBand::Body
        }
    }
}
