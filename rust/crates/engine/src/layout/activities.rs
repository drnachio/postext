//! Use the same cell geometry for selection, paint and publication.
use super::{Content, Display, Item, Plan, objects::paragraph_lines};
use crate::{
    Alignment, BlockId, CancellationToken, Color, Composer, Error, ParagraphStyle, PathElement as P, Point, Rect,
    Result, WritingMode,
    exercises::{AnswerBox, Exercise, Grid, Kind, Paper, Slot},
    style::dim,
    vdt::{Cell, LineRole, Object, PlacedLine, Role, Table},
};
use std::{collections::BTreeSet, sync::Arc};

const MAX_CELLS: usize = 100_000;
const MAX_RULES: usize = 2_000_000;
struct Sheet {
    block: BlockId,
    area: usize,
    style: ParagraphStyle,
    rows: usize,
    cols: usize,
    width: f64,
    height: f64,
    stroke: Color,
    weight: f64,
    ink: Color,
    cells: Vec<Cell>,
    lines: Vec<PlacedLine>,
    rules: Vec<P>,
    dots: Vec<P>,
}
impl Sheet {
    fn new(
        plan: &Plan<'_>,
        e: &Exercise,
        block: BlockId,
        area: usize,
        width: f64,
        rows: usize,
        cols: usize,
    ) -> Result<Self> {
        if rows.saturating_mul(cols) > MAX_CELLS {
            return Err(Error::Limit("printed exercise cells"));
        }
        let mut style = (*plan.styles.body).clone();
        style.writing = WritingMode::Horizontal;
        style.first_indent = 0.;
        style.indent = 0.;
        style.inset = 0.;
        style.end_inset = None;
        style.hyphenate = false;
        style.align = Alignment::Center;
        style.runt.0 = 0.;
        style.optimal = false;
        style.before = style.text.leading * 0.25;
        style.after = style.text.leading * 0.35;
        style.snap = false;
        let ink = style.text.color;
        let dpi = plan.styles.page.dpi;
        let resolved = plan.exercises.digital.style(Some(&e.style));
        let cfg = &resolved["grid"];
        let stroke = Color::read(&cfg["rule"], Color::rgb(138, 138, 138));
        let weight = dim(&cfg["ruleWidth"], dpi, style.text.size, 0.6 * dpi / 72.).max(0.);
        if let Some(name) = cfg["fontFamily"].as_str() {
            style.text.family = name.into();
        }
        style.text.color = Color::read(&cfg["color"], ink);
        Ok(Self {
            block,
            area,
            style,
            rows,
            cols,
            width,
            height: 0.,
            stroke,
            weight,
            ink: Color::read(&resolved["match"]["color"], ink),
            cells: Vec::with_capacity(rows * cols),
            lines: vec![],
            rules: vec![],
            dots: vec![],
        })
    }
    fn line(&mut self, x: f64, y: f64, x2: f64, y2: f64) {
        self.rules.extend([P::Move(Point::new(x, y)), P::Line(Point::new(x2, y2))])
    }
    fn outline(&mut self, r: Rect) {
        self.rules.extend([
            P::Move(r.origin()),
            P::Line(Point::new(r.right(), r.y)),
            P::Line(Point::new(r.right(), r.bottom())),
            P::Line(Point::new(r.x, r.bottom())),
            P::Close,
        ]);
    }
    fn dot(&mut self, x: f64, y: f64, r: f64) {
        let t = r * 0.5522847498307936;
        let p = |dx, dy| Point::new(x + dx, y + dy);
        self.dots.extend([
            P::Move(p(r, 0.)),
            P::Cubic(p(r, t), p(t, r), p(0., r)),
            P::Cubic(p(-t, r), p(-r, t), p(-r, 0.)),
            P::Cubic(p(-r, -t), p(-t, -r), p(0., -r)),
            P::Cubic(p(t, -r), p(r, -t), p(r, 0.)),
            P::Close,
        ]);
    }
    fn cell(&mut self, worker: &mut Composer, text: &str, rect: Rect, fill: Color, small: bool) -> Result<()> {
        let row = self.cells.len() / self.cols;
        let column = self.cells.len() % self.cols;
        let start = self.lines.len();
        if !text.is_empty() {
            let mut style = self.style.clone();
            let padding = if small { style.text.size * 0.05 } else { 0. };
            if small {
                style.align = Alignment::Left;
                style.text.size *= 0.52;
                style.text.leading = style.text.size * 1.1;
            }
            let p = worker.plain(text, &style, (rect.width - 2. * padding).max(0.1))?;
            let y = if small { padding } else { ((rect.height - p.depth) * 0.5).max(0.) };
            paragraph_lines(&p, rect.x + padding, rect.y + y, LineRole::Cell(row, column), &mut self.lines);
        }
        self.cells.push(Cell {
            content: text.into(),
            rich_text: None,
            image: None,
            alignment: self.style.align,
            row,
            column,
            source_column: None,
            row_span: 1,
            column_span: 1,
            header: false,
            bounds: rect,
            fill,
            lines: start..self.lines.len(),
        });
        Ok(())
    }
    fn finish(self, e: &Exercise) -> Item {
        let answer = AnswerBox {
            id: self.area,
            exercise: e.start,
            kind: e.kind,
            ink: self.ink,
            rules: self.rules.into(),
            dots: self.dots.into(),
        };
        let t = Table {
            answer: Some(Arc::new(answer)),
            bounds: Rect::new(0., 0., self.width, self.height),
            rows: self.rows,
            columns: self.cols,
            header_rows: 0,
            cells: self.cells.into(),
            rules: crate::vdt::TableRules::None,
            stroke: self.stroke,
            stroke_width: self.weight,
        };
        Item {
            id: self.block,
            role: Role::Table,
            anchor: None,
            style: Arc::new(self.style),
            content: Content::Display(Display {
                columns: 1,
                frame: None,
                caption: None,
                caption_background: None,
                resource_note: None,
                picture_fit: None,
                floating: None,
                object: Some(Arc::new(Object::Table(t))),
                lines: self.lines.into(),
                depth: self.height.max(0.1),
            }),
        }
    }
}
pub(super) fn grid(
    plan: &Plan<'_>,
    worker: &mut Composer,
    block: BlockId,
    e: &Exercise,
    g: &Grid,
    width: f64,
    cancel: &CancellationToken,
) -> Result<Item> {
    let scale = (plan.styles.page.dpi / 72.).min(width / g.width_pt.max(0.01));
    let mut sheet = Sheet::new(plan, e, block, g.area, g.width_pt * scale, g.rows, g.columns)?;
    let cfg = plan.exercises.digital.style(Some(&e.style));
    let teacher = plan.exercises.digital.teacher;
    if let Some(dots) = g.dots_pt {
        let radius =
            dim(&cfg["match"]["dotSize"], plan.styles.page.dpi, sheet.style.text.size, sheet.style.text.size * 0.35)
                * 0.5;
        let d = dots.map(|v| v * scale);
        for (i, &center) in g.rows_pt.iter().enumerate() {
            cancel.check()?;
            let cy = center * scale;
            let y = sheet.height;
            let height = 2. * (cy - y);
            sheet.height += height;
            for x in d {
                sheet.dot(x, cy, radius)
            }
            let gap = radius * 2.5;
            sheet.style.align = Alignment::Right;
            sheet.cell(worker, &g.cells[i * 2], Rect::new(0., y, (d[0] - gap).max(1.), height), Color::CLEAR, false)?;
            sheet.style.align = Alignment::Left;
            sheet.cell(
                worker,
                &g.cells[i * 2 + 1],
                Rect::new(d[1] + gap, y, (sheet.width - d[1] - gap).max(1.), height),
                Color::CLEAR,
                false,
            )?;
            if teacher
                && let Some(right) = e
                    .slots
                    .get(i)
                    .and_then(|s| s.correct.first())
                    .and_then(|&n| n.checked_sub(1))
                    .and_then(|j| g.rows_pt.get(j))
            {
                sheet.line(d[0], cy, d[1], right * scale);
            }
        }
        sheet.stroke = sheet.ink;
    } else {
        let cell = g.cell_pt * scale;
        sheet.height = cell * g.rows as f64;
        let requested =
            dim(&cfg["grid"]["fontSize"], plan.styles.page.dpi, sheet.style.text.size, sheet.style.text.size);
        sheet.style.text.size = requested.clamp(cell * 0.15, cell * 0.8);
        sheet.style.text.leading = cell;
        let blocked = Color::read(&cfg["grid"]["blocked"], Color::rgb(42, 42, 42));
        let active: BTreeSet<_> = e.slots.iter().filter_map(|s| s.cell).collect();
        for r in 0..g.rows {
            cancel.check()?;
            for c in 0..g.columns {
                let rect = Rect::new(c as f64 * cell, r as f64 * cell, cell, cell);
                let label = &g.cells[r * g.columns + c];
                let answer = active.contains(&[r, c]);
                let cross = e.kind == Kind::Crossword;
                let fill = if cross && !answer { blocked } else { Color::CLEAR };
                if e.kind != Kind::Arithmetic || answer {
                    sheet.outline(rect)
                }
                sheet.cell(worker, label, rect, fill, cross && !teacher)?;
            }
        }
    }
    Ok(sheet.finish(e))
}
pub(super) fn area(
    plan: &Plan<'_>,
    worker: &mut Composer,
    block: BlockId,
    e: &Exercise,
    slot: &Slot,
    width: f64,
    cancel: &CancellationToken,
) -> Result<Item> {
    let dpi = plan.styles.page.dpi;
    let h = slot.line_pt.unwrap_or(12.) * dpi / 72.;
    let square = matches!(slot.paper, Paper::Grid | Paper::Tianzige);
    let columns = if square { (width / h).floor().max(1.) as usize } else { 1 };
    let width = if square { columns as f64 * h } else { width };
    let mut sheet = Sheet::new(plan, e, block, slot.area.ok_or(Error::InvalidPosition)?, width, slot.rows, columns)?;
    let cfg = &plan.exercises.digital.style(Some(&e.style))["area"];
    sheet.height = h * slot.rows as f64;
    sheet.stroke = Color::read(&cfg["color"], Color::rgb(184, 184, 184));
    sheet.ink = sheet.stroke;
    sheet.weight = dim(&cfg["weight"], dpi, sheet.style.text.size, 0.5 * dpi / 72.).max(0.);
    sheet.style.align = Alignment::Left;
    sheet.style.text.size = sheet.style.text.size.min(h * 0.85);
    sheet.style.text.leading = h;
    if slot.paper == Paper::Box {
        sheet.outline(Rect::new(0., 0., width, sheet.height))
    }
    for row in 0..slot.rows {
        cancel.check()?;
        let y = h * row as f64;
        let answer = if plan.exercises.digital.teacher { slot.accept.get(row).map_or("", String::as_str) } else { "" };
        let mut letters = answer.chars();
        for col in 0..columns {
            let x = h * col as f64;
            let rect = Rect::new(x, y, if square { h } else { width }, h);
            match slot.paper {
                Paper::Grid | Paper::Tianzige => {
                    sheet.outline(rect);
                    if slot.paper == Paper::Tianzige {
                        sheet.line(x, y + h / 2., x + h, y + h / 2.);
                        sheet.line(x + h / 2., y, x + h / 2., y + h);
                    }
                }
                Paper::Lines => sheet.line(0., y + h, width, y + h),
                Paper::Seyes => {
                    for i in 1..=4 {
                        let at = y + h * i as f64 / 4.;
                        sheet.line(0., at, width, at)
                    }
                }
                Paper::Dots => {
                    let n = (width / (h * 0.16)).ceil().max(1.) as usize;
                    if n.saturating_mul(slot.rows) > MAX_RULES / 6 {
                        return Err(Error::Limit("writing guide dots"));
                    }
                    for i in 0..n {
                        sheet.dot(width * (i as f64 + 0.5) / n as f64, y + h, h * 0.018)
                    }
                }
                _ => (),
            }
            let letter;
            let label = if square {
                letter = letters.next().map_or_else(String::new, |c| c.to_string());
                &letter
            } else {
                answer
            };
            sheet.cell(worker, label, rect, Color::CLEAR, false)?;
        }
    }
    Ok(sheet.finish(e))
}
