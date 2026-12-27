//! Writing areas and puzzle grids of the exercises. One set of cells and
//! layers serves selection, paint and publication.
use super::{Content, Display, Item, Plan, design::Label};
use crate::utf16::Utf16 as _;
use crate::{
    Alignment, BlockId, CancellationToken, Color, Composer, Error, ParagraphStyle, ParsedChapter, PathElement as P,
    Point, Rect, Result,
    exercises::{AnswerBox, Exercise, Grid, Inks, Kind, Layer, Paper, Pen, ems},
    paint::circle,
    vdt::{Cell, LineRole, Object, PlacedLine, Role, Table},
};
use serde_json::Value;
use std::{collections::BTreeSet, sync::Arc};
use unicode_segmentation::UnicodeSegmentation;

mod divided;
mod turned;

const MAX_CELLS: usize = 100_000;

impl super::Outline {
    /// The exercises with a name are places that a reference can lead to.
    pub(crate) fn place_exercises(&mut self, exercises: &crate::exercises::Exercises, chapters: &[Arc<ParsedChapter>]) {
        for ex in exercises.all() {
            if let Some(key) = &ex.anchor
                && let Some(index) = (ex.start.index + 1..ex.end).find(|&index| {
                    let id = BlockId { index, ..ex.start };
                    !exercises.blocks.get(&id).is_some_and(|s| s.hidden)
                        && chapters[id.chapter].block(index).is_some_and(|b| !b.text.value.is_empty())
                })
            {
                let block = BlockId { index, ..ex.start };
                Arc::make_mut(&mut self.targets).insert(
                    key.as_str().into(),
                    crate::vdt::ReferenceTarget {
                        block,
                        kind: crate::vdt::ReferenceKind::Anchor,
                        number: ex.number.as_str().into(),
                        title: ex.title.as_deref().unwrap_or("").into(),
                        label: ex.anchor_text.as_deref().unwrap_or(&ex.number).into(),
                    },
                );
            }
        }
    }
}

pub(super) struct Drawing<'a, 'b> {
    pub plan: &'b Plan<'a>,
    pub worker: &'b mut Composer,
    pub block: BlockId,
    pub ex: &'b Exercise,
    /// The style of the exercise and the main colour, where it stands.
    pub dress: (Value, String),
    /// Room across, in pixels.
    pub width: f64,
}

/// Letters of a drawn part. Without a leading they set one row, cut to its
/// box, and with one they wrap.
struct Letters {
    size: f64,
    leading: Option<f64>,
    align: Alignment,
    vertical: Alignment,
    color: Color,
    family: Option<Arc<str>>,
}

struct Sheet {
    area: usize,
    style: ParagraphStyle,
    rows: usize,
    columns: usize,
    left: f64,
    width: f64,
    height: f64,
    /// Pixels in a point.
    point: f64,
    /// A page read from the right mirrors the drawing.
    mirror: bool,
    accent: Color,
    cells: Vec<Cell>,
    lines: Vec<PlacedLine>,
    layers: Vec<Layer>,
}

impl Sheet {
    fn segment(path: &mut Vec<P>, a: [f64; 2], b: [f64; 2]) {
        path.extend([P::Move(Point::new(a[0], a[1])), P::Line(Point::new(b[0], b[1]))]);
    }
    fn square(path: &mut Vec<P>, r: Rect) {
        path.extend([
            P::Move(r.origin()),
            P::Line(Point::new(r.right(), r.y)),
            P::Line(Point::new(r.right(), r.bottom())),
            P::Line(Point::new(r.x, r.bottom())),
            P::Close,
        ]);
    }
    fn layer(&mut self, mut path: Vec<P>, color: Color, pen: Pen) {
        if path.is_empty() || matches!(pen, Pen::Stroke(w) | Pen::Dashed(w, _) if w <= 0.) {
            return;
        }
        if self.mirror {
            let flip = |p: &mut Point| p.x = self.width - p.x;
            for e in &mut path {
                match e {
                    P::Move(p) | P::Line(p) => flip(p),
                    P::Quad(a, b) => [a, b].into_iter().for_each(flip),
                    P::Cubic(a, b, c) => [a, b, c].into_iter().for_each(flip),
                    P::Close => (),
                }
            }
        }
        self.layers.push(Layer { path: path.into(), color, pen });
    }
    fn place(&self, r: Rect) -> Rect {
        let x = if self.mirror { self.width - r.right() } else { r.x };
        Rect { x: self.left + x, ..r }
    }
    fn write(&mut self, worker: &mut Composer, text: &str, area: Rect, ink: &Letters) -> Result<()> {
        if text.trim().is_empty() {
            return Ok(());
        }
        let area = self.place(area);
        let mut style = self.style.clone();
        style.text.size = ink.size.max(0.01);
        style.text.leading = ink.leading.unwrap_or(ink.size * 1.2).max(0.01);
        style.text.color = ink.color;
        // Only a word wider than its room is divided.
        style.hyphenate = false;
        style.rows = Some(crate::style::Rows::Free);
        style.align = ink.align;
        if let Some(family) = &ink.family {
            style.text.set_family(family);
        }
        let width = area.width.max(0.1);
        let (row, column) = (self.cells.len() / self.columns, self.cells.len() % self.columns);
        let role = LineRole::Cell(row, column);
        let first = self.lines.len();
        let depth = if ink.leading.is_some() {
            divided::set(worker, text, &style, width, (area.x, area.y, role), &mut self.lines)?
        } else {
            let mut label = Label::default();
            label.literal(text);
            let (mut line, _) = label.fit(worker, &style, width, "ellipsis-end")?;
            let l = Arc::make_mut(&mut line);
            let space = (width - l.natural).max(0.);
            (l.alignment, l.measure) = (ink.align.offset(l.rtl, space), width);
            let bounds = Rect::new(area.x, area.y, l.natural, l.height);
            self.lines.push(PlacedLine::new(bounds, line, role));
            style.text.leading
        };
        let shift = match ink.vertical {
            Alignment::Start => 0.,
            Alignment::End => area.height - depth,
            _ => (area.height - depth) / 2.,
        };
        for line in &mut self.lines[first..] {
            line.bounds.y += shift;
        }
        Ok(())
    }
    /// Close the cell whose lines start at `first`.
    fn cell(&mut self, content: String, area: Rect, align: Alignment, first: usize) {
        self.cells.push(Cell {
            content: content.into(),
            rich_text: None,
            image: None,
            alignment: align,
            row: self.cells.len() / self.columns,
            column: self.cells.len() % self.columns,
            source_column: None,
            row_span: 1,
            column_span: 1,
            header: false,
            bounds: self.place(area),
            fill: Color::CLEAR,
            lines: first..self.lines.len(),
        });
    }
    fn finish(mut self, block: BlockId, e: &Exercise) -> Item {
        // Drawn parts reserve whole thousandths of a point.
        let depth = if self.height > 0. {
            (((self.height / self.point * 1000. + 0.5).floor() / 1000.) * self.point).max(0.1)
        } else {
            0.
        };
        let mut bounds = Rect::new(self.left, 0., self.width, self.height);
        if self.style.writing.vertical() {
            self.turn(depth);
            let area = Rect::new(0., 0., depth, self.width);
            bounds = self.style.writing.physical(area, 0., 0., self.width, self.height);
        }
        let answer =
            AnswerBox { id: self.area, exercise: e.start, kind: e.kind, ink: self.accent, layers: self.layers.into() };
        let t = Table {
            answer: Some(Arc::new(answer)),
            part: None,
            bounds,
            rows: self.rows,
            columns: self.columns,
            header_rows: 0,
            cells: self.cells.into(),
            rules: crate::vdt::TableRules::None,
            stroke: self.accent,
            stroke_width: 0.,
            frame: None,
        };
        Item {
            skip: 0.,
            id: block,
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
                adjust: Default::default(),
                divided: None,
                margin: None,
                floating: None,
                wrap: None,
                refused: None,
                aside: false,
                object: Some(Arc::new(Object::Table(t))),
                lines: self.lines.into(),
                depth,
            }),
        }
    }
}

/// A group of squares: its first column, first row and number of columns.
struct Squares {
    column: f64,
    row: f64,
    count: usize,
}
/// Squares set in groups a square apart. A group that does not fit the row
/// starts another one under it.
fn groups(cells: &[usize], columns: usize, rows: usize) -> (Vec<Squares>, f64) {
    if cells.is_empty() {
        return (vec![Squares { column: 0., row: 0., count: columns }], rows as f64);
    }
    let mut out = vec![];
    let (mut at, mut top) = (0, 0.);
    for &n in cells {
        let count = n.clamp(1, columns);
        if at > 0 && at + count > columns {
            at = 0;
            top += rows as f64 + 0.5;
        }
        out.push(Squares { column: at as f64, row: top, count });
        at += count + 1;
    }
    (out, top + rows as f64)
}

/// Characters laid on rows of squares with whole words kept together. A
/// character of a script written without spaces is a word of its own.
fn in_words(text: &str, columns: usize) -> Vec<&str> {
    let alone = |g: &str| {
        g.chars().next().is_some_and(|c| {
            matches!(c,'\u{2e80}'..='\u{303f}'|'\u{3040}'..='\u{30ff}'|'\u{3400}'..='\u{4dbf}'|'\u{4e00}'..='\u{9fff}'
                |'\u{f900}'..='\u{faff}'|'\u{fe30}'..='\u{fe4f}'|'\u{ff00}'..='\u{ffef}'|'\u{20000}'..='\u{3134f}')
        })
    };
    let mut words: Vec<Vec<&str>> = vec![];
    let mut open = false;
    for g in text.graphemes(true) {
        let space = matches!(g, " " | "\t" | "\n" | "\r" | "\r\n");
        if space || alone(g) || !open {
            words.push(vec![if space { " " } else { g }]);
            open = !space && !alone(g);
        } else {
            words.last_mut().unwrap().push(g);
        }
    }
    let mut out = vec![];
    for word in words {
        let at = out.len() % columns;
        if word[0] == " " {
            if at > 0 {
                out.push(" ");
            }
            continue;
        }
        if at > 0 && at + word.len() > columns {
            out.resize(out.len() + columns - at, " ");
        }
        out.extend(word);
    }
    out
}

impl Drawing<'_, '_> {
    fn style(&self) -> &Value {
        &self.dress.0
    }
    fn inks(&self) -> Inks {
        Inks::new(self.style(), &self.dress.1)
    }
    fn point(&self) -> f64 {
        self.plan.styles.page.dpi / 72.
    }
    /// A length of the style, or a default in ems, in pixels.
    fn length(&self, v: &Value, default: f64) -> f64 {
        let size = self.plan.styles.body.text.size;
        let pt = self.point();
        ems(v, size / pt, default) * size
    }
    fn sheet(&self, area: usize, width: f64, rows: usize, columns: usize, margins: [f64; 2]) -> Result<Sheet> {
        if rows.saturating_mul(columns) > MAX_CELLS {
            return Err(Error::Limit("printed exercise cells"));
        }
        let mut style = (*self.plan.styles.body).clone();
        let mirror = style.rtl && !style.writing.vertical();
        style.first_indent = 0.;
        style.indent = 0.;
        style.inset = 0.;
        style.end_inset = None;
        style.runt.0 = 0.;
        style.optimal = false;
        style.before = margins[0] * self.point();
        style.after = margins[1] * self.point();
        style.snap = false;
        Ok(Sheet {
            area,
            style,
            rows,
            columns,
            left: if mirror { self.width - width } else { 0. },
            width,
            height: 0.,
            point: self.point(),
            mirror,
            accent: self.inks().accent,
            cells: Vec::with_capacity(rows * columns),
            lines: vec![],
            layers: vec![],
        })
    }
    fn family(&self, section: &str) -> Option<Arc<str>> {
        self.style()[section]["fontFamily"].as_str().map(Into::into)
    }
    /// Size of the letters of a grid: the style's, or a share of the cell.
    fn letter(&self, cell: f64, share: f64) -> f64 {
        let own = &self.style()["grid"]["fontSize"];
        if own.is_null() { cell * share } else { self.length(own, 1.) }
    }
    fn centred(size: f64, color: Color, family: Option<Arc<str>>) -> Letters {
        Letters { size, leading: None, align: Alignment::Center, vertical: Alignment::Center, color, family }
    }

    pub fn grid(&mut self, g: &Grid, cancel: &CancellationToken) -> Result<Item> {
        if g.dots_pt.is_some() {
            return self.pairs(g, cancel);
        }
        let cfg = self.style().clone();
        let inks = self.inks();
        let teacher = self.plan.exercises.digital.teacher;
        let text = inks.text.unwrap_or(self.plan.styles.body.text.color);
        let own = self.length(&cfg["grid"]["cell"], 1.6);
        let arithmetic = self.ex.kind == Kind::Arithmetic;
        let cell = if arithmetic { own * 0.8 } else { own.min(self.width / g.columns.max(1) as f64) };
        let margins = [4., if arithmetic { 4. } else { 6. }];
        let mut sheet = self.sheet(g.area, cell * g.columns as f64, g.rows, g.columns, margins)?;
        sheet.height = cell * g.rows as f64;
        let rule = self.length(&cfg["grid"]["ruleWidth"], 0.).max(0.);
        let rule = if cfg["grid"]["ruleWidth"].is_null() { 0.6 * self.point() } else { rule };
        let at = |r: usize, c: usize| Rect::new(c as f64 * cell, r as f64 * cell, cell, cell);
        let active: BTreeSet<[usize; 2]> = self.ex.slots.iter().filter_map(|s| s.cell).collect();
        let family = self.family("grid");
        let answers = self.family("answers");
        let share = match self.ex.kind {
            Kind::WordSearch => 0.58,
            Kind::Crossword => 0.56,
            _ => 0.7,
        };
        let size = self.letter(cell, share);
        match self.ex.kind {
            Kind::WordSearch => {
                let mut lines = vec![];
                for i in 0..=g.rows {
                    let y = i as f64 * cell;
                    Sheet::segment(&mut lines, [0., y], [sheet.width, y]);
                }
                for i in 0..=g.columns {
                    let x = i as f64 * cell;
                    Sheet::segment(&mut lines, [x, 0.], [x, sheet.height]);
                }
                sheet.layer(lines, inks.rule, Pen::Stroke(rule));
                if teacher {
                    let found = self.found(cell);
                    sheet.layer(found, inks.answer, Pen::Stroke(1.1 * self.point()));
                }
            }
            Kind::Crossword => {
                let mut boxes = vec![];
                let mut rest = vec![];
                for r in 0..g.rows {
                    for c in 0..g.columns {
                        Sheet::square(if active.contains(&[r, c]) { &mut boxes } else { &mut rest }, at(r, c));
                    }
                }
                if let Some(blocked) = inks.blocked {
                    sheet.layer(rest, blocked, Pen::Fill);
                }
                sheet.layer(boxes.clone(), Color::WHITE, Pen::Fill);
                sheet.layer(boxes, inks.rule, Pen::Stroke(rule));
            }
            _ => {
                let mut boxes = vec![];
                for &[r, c] in &active {
                    Sheet::square(&mut boxes, at(r, c));
                }
                let weight = rule * 1.4;
                sheet.layer(boxes, inks.rule, Pen::Dashed(weight * 0.5, [weight, weight * 1.5]));
                let mut lines = vec![];
                for r in &g.rules {
                    Sheet::segment(&mut lines, [r[0] * cell, r[1] * cell], [r[2] * cell, r[3] * cell]);
                }
                for [x, y, bend] in &g.arcs {
                    lines.extend([
                        P::Move(Point::new(x * cell, y * cell)),
                        P::Quad(Point::new((x + bend) * cell, (y + 0.5) * cell), Point::new(x * cell, (y + 1.) * cell)),
                    ]);
                }
                sheet.layer(lines, inks.text.unwrap_or(Color::BLACK), Pen::Stroke(weight));
            }
        }
        for r in 0..g.rows {
            cancel.check()?;
            for c in 0..g.columns {
                let rect = at(r, c);
                let first = sheet.lines.len();
                let label = &g.cells[r * g.columns + c];
                let answer = active.contains(&[r, c]);
                if self.ex.kind == Kind::Crossword {
                    if let Some(clue) = g.clues.iter().find(|n| n.cell == [r, c]) {
                        let corner = Rect::new(rect.x + cell * 0.06, rect.y + cell * 0.02, cell * 0.6, cell * 0.36);
                        let mut ink = Self::centred(cell * 0.28, self.plan.styles.body.text.color, None);
                        (ink.align, ink.vertical) = (Alignment::Start, Alignment::Start);
                        sheet.write(self.worker, &clue.number, corner, &ink)?;
                    }
                    if teacher && answer {
                        let low = Rect::new(rect.x, rect.y + cell * 0.08, cell, cell * 0.92);
                        sheet.write(self.worker, label, low, &Self::centred(size, inks.answer, answers.clone()))?;
                    }
                } else {
                    let ink = if arithmetic && answer {
                        Self::centred(size, inks.answer, answers.clone())
                    } else {
                        Self::centred(size, text, family.clone())
                    };
                    sheet.write(self.worker, label, rect, &ink)?;
                }
                sheet.cell(label.clone(), rect, Alignment::Center, first);
            }
        }
        Ok(sheet.finish(self.block, self.ex))
    }

    /// Loops around the words of a solved word search.
    fn found(&self, cell: f64) -> Vec<P> {
        let mut out = vec![];
        let r = cell * 0.42;
        for slot in &self.ex.slots {
            let Some((a, b)) = slot.accept.first().and_then(|v| v.split_once('-')) else { continue };
            let read = |s: &str| {
                let (r, c) = s.split_once(',')?;
                Some(((c.parse::<f64>().ok()? + 0.5) * cell, (r.parse::<f64>().ok()? + 0.5) * cell))
            };
            let (Some((x0, y0)), Some((x1, y1))) = (read(a), read(b)) else { continue };
            let length = (x1 - x0).hypot(y1 - y0);
            let (ux, uy) = if length > 0. { ((x1 - x0) / length, (y1 - y0) / length) } else { (1., 0.) };
            // Along the word and across it, in units of the radius.
            let p = |x: f64, y: f64, along: f64, across: f64| {
                Point::new(x + r * (ux * along - uy * across), y + r * (uy * along + ux * across))
            };
            let k = 0.5522847498307936;
            out.extend([
                P::Move(p(x0, y0, 0., 1.)),
                P::Line(p(x1, y1, 0., 1.)),
                P::Cubic(p(x1, y1, k, 1.), p(x1, y1, 1., k), p(x1, y1, 1., 0.)),
                P::Cubic(p(x1, y1, 1., -k), p(x1, y1, k, -1.), p(x1, y1, 0., -1.)),
                P::Line(p(x0, y0, 0., -1.)),
                P::Cubic(p(x0, y0, -k, -1.), p(x0, y0, -1., -k), p(x0, y0, -1., 0.)),
                P::Cubic(p(x0, y0, -1., k), p(x0, y0, -k, 1.), p(x0, y0, 0., 1.)),
                P::Close,
            ]);
        }
        out
    }

    /// Two columns with dots to join.
    fn pairs(&mut self, g: &Grid, cancel: &CancellationToken) -> Result<Item> {
        let cfg = self.style()["match"].clone();
        let inks = self.inks();
        let mut sheet = self.sheet(g.area, self.width, g.rows, 2, [3., 3.])?;
        let body = &self.plan.styles.body.text;
        let (size, leading) = (body.size, body.leading);
        let gap = (self.width * 0.3).min(self.length(&cfg["gap"], 4.));
        let column = (self.width - gap) / 2.;
        let dot = self.length(&cfg["dotSize"], 0.35) / 2.;
        let room = (column - dot * 4.).max(0.1);
        let count = (column / (size * 0.5)).floor().max(8.) as usize;
        let mut ink = Letters {
            size,
            leading: Some(leading),
            align: Alignment::End,
            vertical: Alignment::Center,
            color: body.color,
            family: self.family("grid"),
        };
        let mut style = sheet.style.clone();
        if let Some(family) = &ink.family {
            style.text.set_family(family);
        }
        style.hyphenate = false;
        style.rows = Some(crate::style::Rows::Free);
        let mut middles = vec![];
        let mut dots = vec![];
        let x = [column - dot * 1.5, column + gap + dot * 1.5];
        let mut top = 0.;
        for sides in g.cells.chunks(2) {
            cancel.check()?;
            let mut rows = 0;
            for text in sides {
                rows = rows.max(text.utf16_len().div_ceil(count).clamp(1, 3));
                if !text.is_empty() {
                    let mut lines = vec![];
                    divided::set(self.worker, text, &style, room, (0., 0., LineRole::Cell(0, 0)), &mut lines)?;
                    rows = rows.max(lines.len());
                }
            }
            let height = rows as f64 * leading + size * 0.45;
            let middle = top + height / 2.;
            for (side, text) in sides.iter().enumerate() {
                let left = if side == 0 { 0. } else { column + gap + dot * 4. };
                let area = Rect::new(left, top, room, height);
                ink.align = if side == 0 { Alignment::End } else { Alignment::Start };
                let first = sheet.lines.len();
                sheet.write(self.worker, text, area, &ink)?;
                sheet.cell(text.clone(), area, ink.align, first);
                // Every pair has a right side, though it may have no words.
                if side == 1 || !text.is_empty() {
                    circle(&mut dots, Point::new(x[side], middle), dot);
                }
            }
            middles.push(middle);
            top += height;
        }
        sheet.height = top;
        sheet.layer(dots, inks.accent, Pen::Fill);
        let shown = if self.plan.exercises.digital.teacher {
            self.ex.slots.len()
        } else {
            let start = self.plan.chapters[self.ex.start.chapter].block(self.ex.start.index);
            usize::from(start.and_then(|b| b.attrs.get("example")).is_some_and(|v| v != "false"))
        };
        let mut links = vec![];
        for (i, slot) in self.ex.slots.iter().take(shown).enumerate() {
            let right = slot.correct.first().and_then(|n| middles.get(n.checked_sub(1)?));
            if let (Some(&from), Some(&to)) = (middles.get(i), right) {
                Sheet::segment(&mut links, [x[0], from], [x[1], to]);
            }
        }
        sheet.layer(links, inks.answer, Pen::Stroke(1.1 * self.point()));
        Ok(sheet.finish(self.block, self.ex))
    }

    /// The room to write one answer in, with the answer itself in a
    /// teacher's edition or in a worked example. A question answered on no
    /// paper keeps its margins alone.
    pub fn area(&mut self, slot: usize, shown: bool, cancel: &CancellationToken) -> Result<Item> {
        let slot = &self.ex.slots[slot];
        let answers = if self.plan.exercises.digital.teacher || shown { &slot.accept[..] } else { &[] };
        let inks = self.inks();
        let pt = self.point();
        let h = slot.line_pt.unwrap_or(12.) * pt;
        let paper =
            if self.ex.kind == Kind::Scramble && slot.paper == Paper::Plain { Paper::Lines } else { slot.paper };
        let square = matches!(paper, Paper::Grid | Paper::Tianzige);
        let columns = if square { (self.width / h).floor().max(1.) as usize } else { 1 };
        let start = self.plan.chapters[self.ex.start.chapter].block(self.ex.start.index);
        let cells: Vec<usize> = start
            .filter(|_| self.ex.kind == Kind::Open)
            .and_then(|b| b.attrs.get("cells"))
            .map(|v| v.split([' ', ',', '\t']).filter_map(|n| n.parse().ok()).filter(|n| *n > 0).collect())
            .unwrap_or_default();
        let rows = slot.rows.max(1);
        let (groups, depth) = groups(&cells, columns, rows);
        let squares: usize = groups.iter().map(|g| g.count * rows).sum();
        let across = groups.iter().map(|g| g.column + g.count as f64).fold(0., f64::max);
        let width = if square { across * h } else { self.width };
        let grouped = square && !cells.is_empty();
        let shape = match (square, grouped) {
            (true, false) => (rows, columns),
            // Groups can differ in length. They count as one row.
            (true, true) => (1, squares),
            _ => (rows, 1),
        };
        let area = slot.area.ok_or(Error::InvalidPosition)?;
        let mut sheet = self.sheet(area, width, shape.0, shape.1, [3., 3.])?;
        let cfg = &self.style()["area"];
        let weight = if cfg["weight"].is_null() { 0.5 * pt } else { self.length(&cfg["weight"], 0.).max(0.) };
        sheet.height = if square {
            depth * h
        } else if paper == Paper::Plain && answers.is_empty() {
            0.
        } else {
            rows as f64 * h
        };
        let height = sheet.height;
        let mut lines = vec![];
        let mut light = vec![];
        let row = |path: &mut Vec<P>, y: f64| Sheet::segment(path, [0., y], [width, y]);
        match paper {
            Paper::Lines | Paper::Dots => (0..rows).for_each(|i| row(&mut lines, (i as f64 + 0.85) * h)),
            Paper::Box => Sheet::square(&mut lines, Rect::new(0., 0., width, height)),
            Paper::Seyes => {
                for i in 0..rows {
                    row(&mut lines, (i + 1) as f64 * h);
                    (1..4).for_each(|k| row(&mut light, (i as f64 + f64::from(k) / 4.) * h));
                }
                for j in 1..=(width / h).floor().max(1.) as usize {
                    let x = j as f64 * h;
                    Sheet::segment(&mut light, [x, 0.], [x, height]);
                }
                sheet.height += weight;
            }
            Paper::Grid | Paper::Tianzige => {
                for g in &groups {
                    cancel.check()?;
                    let (x0, y0) = (g.column * h, g.row * h);
                    let (x1, y1) = (x0 + g.count as f64 * h, y0 + rows as f64 * h);
                    for i in 0..=rows {
                        let y = y0 + i as f64 * h;
                        Sheet::segment(&mut lines, [x0, y], [x1, y]);
                    }
                    for i in 0..=g.count {
                        let x = x0 + i as f64 * h;
                        Sheet::segment(&mut lines, [x, y0], [x, y1]);
                    }
                    for i in 0..rows {
                        let y = y0 + (i as f64 + 0.5) * h;
                        Sheet::segment(&mut light, [x0, y], [x1, y]);
                    }
                    for i in 0..g.count {
                        let x = x0 + (i as f64 + 0.5) * h;
                        Sheet::segment(&mut light, [x, y0], [x, y1]);
                    }
                }
                if paper == Paper::Grid {
                    light.clear();
                }
            }
            Paper::Plain => (),
        }
        if paper == Paper::Seyes {
            sheet.layer(std::mem::take(&mut light), inks.area, Pen::Stroke(weight * 0.5));
        }
        let pen =
            if paper == Paper::Dots { Pen::Dashed(weight, [weight * 1.2, weight * 3.]) } else { Pen::Stroke(weight) };
        sheet.layer(lines, inks.area, pen);
        sheet.layer(light, inks.area, Pen::Dashed(weight * 0.6, [weight * 3.; 2]));
        let family = self.family("answers");
        if square {
            let joined = if paper == Paper::Grid && !grouped { answers.join(" ") } else { answers.concat() };
            let letters: Vec<&str> = if paper == Paper::Grid && !grouped {
                in_words(&joined, columns)
            } else {
                joined.graphemes(true).filter(|g| !grouped || !g.trim().is_empty()).collect()
            };
            let ink = Self::centred(h * 0.62, inks.answer, family);
            let places = groups.iter().flat_map(|g| (0..rows * g.count).map(move |k| (g, k)));
            for (n, (g, k)) in places.enumerate() {
                let x = (g.column + (k % g.count) as f64) * h;
                let rect = Rect::new(x, (g.row + (k / g.count) as f64) * h, h, h);
                let letter = letters.get(n).copied().unwrap_or("").trim();
                let first = sheet.lines.len();
                sheet.write(self.worker, letter, rect, &ink)?;
                sheet.cell(letter.into(), rect, Alignment::Center, first);
            }
        } else {
            let size = self.plan.styles.body.text.size * 0.95;
            let mut ink = Self::centred(size, inks.answer, family);
            (ink.align, ink.vertical) = (Alignment::Start, Alignment::End);
            for i in 0..rows {
                let answer = answers.get(i).map_or("", String::as_str);
                let y = i as f64 * h;
                let first = sheet.lines.len();
                sheet.write(self.worker, answer, Rect::new(h * 0.15, y, width - h * 0.3, h * 0.85), &ink)?;
                sheet.cell(answer.into(), Rect::new(0., y, width, h), Alignment::Start, first);
            }
        }
        Ok(sheet.finish(self.block, self.ex))
    }
}
