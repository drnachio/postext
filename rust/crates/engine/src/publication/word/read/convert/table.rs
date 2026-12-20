use super::super::{Block, Grid, Table};
use super::{Converter, Error, Kind, Result, Value, paragraph::Mode};
use serde_json::json;

impl Converter<'_> {
    fn cell(&mut self, blocks: &[Block]) -> Result<String> {
        let mut lines = vec![];
        let mut base = None;
        for b in blocks {
            let Block::Text(p) = b else {
                continue;
            };
            let text = self.lines(p, Mode::Cell, false)?.text.join(" ");
            if text.is_empty() {
                continue;
            }
            if let Some((id, level)) = &p.list {
                let indent = level.saturating_sub(*base.get_or_insert(*level));
                let marker = self.marker(id, *level, true);
                lines.push(format!("{}{marker}{text}", "  ".repeat(indent)));
            } else {
                lines.push(text);
            }
        }
        Ok(lines.join("\n"))
    }
    pub(super) fn table(&mut self, grid: &Grid) -> Result<()> {
        if self.rules.options["tables"] == false {
            for row in &grid.rows {
                for cell in row {
                    self.blocks(&cell.paragraphs)?;
                }
            }
            return Ok(());
        }
        self.close();
        // gridSpan and vMerge are untrusted. Charge the expanded
        // rectangle, including covered and padding cells, before allocation.
        let mut columns = 0;
        for row in &grid.rows {
            let width =
                row.iter().try_fold(0usize, |n, c| n.checked_add(c.width)).ok_or(Error::Limit("Word table width"))?;
            columns = columns.max(width);
        }
        let count =
            columns.checked_mul(grid.rows.len()).filter(|&n| n <= 1_000_000).ok_or(Error::Limit("Word table cells"))?;
        self.charge(count * 128)?;
        let mut rows: Vec<Vec<Value>> = Vec::with_capacity(grid.rows.len());
        let mut above = vec![None; columns];
        for (ri, row) in grid.rows.iter().enumerate() {
            self.cancel.check()?;
            let mut cells = Vec::with_capacity(columns);
            let mut active = vec![None; columns];
            for c in row {
                let col = cells.len();
                let parent: Option<usize> = above[col];
                let end = col + c.width;
                if c.merge == Some(false)
                    && let Some(top) = parent
                {
                    rows[top][col]["rowSpan"] = (ri - top + 1).into();
                    active[col] = Some(top);
                    cells.resize_with(end, || json!({"content":"","hiddenBy":{"row":top,"col":col}}));
                    continue;
                }
                let mut cell = json!({"content":self.cell(&c.paragraphs)?});
                if c.width > 1 {
                    cell["colSpan"] = c.width.into();
                }
                if c.merge == Some(true) {
                    active[col] = Some(ri);
                }
                if let Some(hex) = &c.background {
                    cell["background"] = json!({"hex":hex,"model":"hex"});
                }
                if ri < grid.header {
                    cell["isHeader"] = true.into();
                }
                cells.push(cell);
                cells.resize_with(end, || json!({"content":"","hiddenBy":{"row":ri,"col":col}}));
            }
            cells.resize_with(columns, || json!({"content":""}));
            rows.push(cells);
            above = active;
        }
        let mut model = json!({});
        model["rows"] = Value::Array(rows.into_iter().map(Value::Array).collect());
        if grid.header > 0 {
            model["headerRowCount"] = grid.header.into();
        }
        if grid.widths.len() == columns
            && let Some(&min) = grid.widths.iter().min()
        {
            model["columnWidths"] = grid
                .widths
                .iter()
                .map(|&w| {
                    let scaled = (u64::from(w) * 100 + u64::from(min) / 2) / u64::from(min);
                    if scaled % 100 == 0 { Value::from(scaled / 100) } else { Value::from(scaled as f64 / 100.) }
                })
                .collect();
        }
        let id = self.names.unique(&format!("table-{}", self.out.tables.len() + 1));
        self.push(Kind::Block, &format!("::resource{{id=\"{id}\"}}"));
        self.recent = Some(super::Recent::Table(self.out.tables.len()));
        self.out.tables.push(Table { id, model, caption: self.pending.take() });
        Ok(())
    }
}
