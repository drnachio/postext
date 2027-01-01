//! Fit cells and their local content before placing the table in a frame.
use super::{Plan, image, paragraph_lines, text, value};
use crate::utf16::Utf16 as _;
use crate::{
    Alignment, Color, Composer, Error, Line, Paragraph, ParagraphStyle, Point, Rect, Result,
    markup::{Inline, Marks, Text},
    style::dim,
    vdt::{Cell, Image, LineRole, PlacedLine, Table, TableFrame, TableRules},
};
use serde_json::Value;
use std::sync::Arc;

pub(crate) fn cell_style(
    base: &ParagraphStyle,
    settings: &Value,
    body: &Value,
    header: bool,
    dpi: f64,
) -> ParagraphStyle {
    let mut p = base.clone();
    p.emphasis = crate::Emphasis::Italic;
    let prefix = if header { "header" } else { "body" };
    let field = |k: &str| &settings[format!("{prefix}{k}")];
    if let Some(f) = field("FontFamily").as_str() {
        p.text.set_family(f)
    }
    p.text.size = dim(field("FontSize"), dpi, p.text.size, p.text.size).max(crate::style::UNSEEN);
    p.text.leading = dim(&settings["lineHeight"], dpi, p.text.size, p.text.size * base.text.leading / base.text.size)
        .max(crate::style::UNSEEN);
    let weight = |key: &str, default| crate::style::weight(&body[key], default);
    p.text.weight = if field("Bold") == true { weight("boldFontWeight", 700) } else { weight("fontWeight", 400) };
    p.text.italic = field("Italic") == true;
    p.text.color = Color::read(field("Color"), base.text.color);
    p.text.bold_color = p.text.color;
    p.text.italic_color = p.text.color;
    p.text.tracking = if header { dim(&settings["headerLetterSpacing"], dpi, p.text.size, 0.) } else { 0. };
    p.align = Alignment::Start;
    p.snippet_breaks(body, Alignment::Start, settings["hyphenation"] == true);
    p
}

/// A line wider than its cell starts at the edge of the cell and passes the
/// other one, whatever the alignment.
fn hold(p: &mut Paragraph) {
    let place = |l: &Line| Alignment::Start.offset(l.rtl, l.measure - l.advance);
    let wide = |l: &Line| l.advance > l.measure + 1e-8 && l.alignment != place(l);
    if p.lines.iter().any(|l| wide(l)) {
        let mut lines = p.lines.to_vec();
        for line in lines.iter_mut().filter(|l| wide(l)) {
            let line = Arc::make_mut(line);
            line.alignment = place(line);
        }
        p.lines = lines.into();
    }
}

#[derive(Clone)]
struct PreparedCell {
    content: Arc<str>,
    rich_text: Option<Arc<Text>>,
    alignment: Alignment,
    row: usize,
    col: usize,
    source_column: Option<usize>,
    colspan: usize,
    rowspan: usize,
    header: bool,
    fill: Color,
    picture: Option<Image>,
    text_y: f64,
    required: f64,
    vertical: f64,
    paragraph: Paragraph,
}

/// The rows of a table that stand together. Those of the header stand
/// over every part of a table that is cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::layout) struct Part {
    pub start: usize,
    pub end: usize,
    pub continues: bool,
}

/// Every cell of a table set at one width. Any run of its rows can be laid
/// out from it without setting the text again.
pub(super) struct Grid {
    cells: Vec<PreparedCell>,
    rows: usize,
    columns: usize,
    /// Rows that open the table and stand over each of its parts.
    pub headers: usize,
    xs: Vec<f64>,
    /// The first column stands on the right.
    rtl: bool,
    width: f64,
    padding: f64,
    leading: f64,
    rules: Rules,
    stroke: Color,
    radius: f64,
}

/// Where a table can be cut.
pub(super) struct Rows {
    pub heights: Vec<f64>,
    /// No cell reaches over the end of the row.
    pub free: Vec<bool>,
    /// The row names those under it.
    pub heads: Vec<bool>,
}

/// The rows that open the table: those the author declares, or the first
/// ones with header cells alone. One row is always left.
pub(crate) fn header_rows(model: &Value, rows: &[Value]) -> usize {
    let visible = |row: &'_ Value| -> Option<bool> {
        let mut cells = row.as_array()?.iter().filter(|c| c["hiddenBy"].is_null()).peekable();
        cells.peek()?;
        Some(cells.all(|c| c["isHeader"] == true))
    };
    let count = match model["headerRowCount"].as_u64().unwrap_or(0) {
        0 => rows.iter().take_while(|row| visible(row) == Some(true)).count(),
        n => n.min(rows.len() as u64) as usize,
    };
    count.min(rows.len().saturating_sub(1))
}

pub(super) fn measure(
    plan: &Plan<'_>,
    worker: &mut Composer,
    id: crate::BlockId,
    base: &ParagraphStyle,
    spec: &Value,
    width: f64,
) -> Result<Grid> {
    let mut questions = match plan.chapters.get(id.chapter) {
        Some(chapter) => crate::exercises::print::Questions::table(plan.exercises, id, chapter, plan.main, false)?,
        None => None,
    };
    let model = questions.as_ref().map_or(spec, |q| q.model);
    let m = &model["table"]["model"];
    let rows = m["rows"].as_array().ok_or_else(|| Error::Layout("table has no rows".into()))?;
    let declared = m["headerRowCount"].as_u64().unwrap_or(0).min(rows.len() as u64) as usize;
    let headers = header_rows(m, rows);
    let settings = settings(plan.styles, spec);
    let cols = rows
        .iter()
        .filter_map(Value::as_array)
        .map(|row| {
            row.iter()
                .filter(|cell| cell["hiddenBy"].is_null())
                .map(|cell| cell["colSpan"].as_u64().unwrap_or(1).clamp(1, 1024) as usize)
                .sum::<usize>()
                .max(row.len())
        })
        .max()
        .unwrap_or(0);
    if cols == 0 || cols > 1024 || rows.len().saturating_mul(cols) > 1_000_000 {
        return Err(Error::Limit("table cells"));
    }
    let fractions: Vec<_> = (0..cols).map(|i| value(&m["columnWidths"][i], 1.0)).collect();
    let mut xs = vec![0.0];
    let sum: f64 = fractions.iter().sum();
    for x in fractions {
        xs.push(xs.last().unwrap() + x * width / sum)
    }
    let rtl = match spec["table"]["direction"].as_str() {
        Some("ltr") => false,
        Some("rtl") => true,
        _ => plan.styles.body.rtl && !plan.styles.page.writing.vertical(),
    };
    let dpi = plan.styles.page.dpi;
    let body = &plan.styles.settings["bodyText"];
    let normal = cell_style(base, settings, body, false, dpi);
    let bold = cell_style(base, settings, body, true, dpi);
    let padding = dim(&settings["cellPadding"], dpi, normal.text.size, normal.text.size * 0.3).max(0.0);
    let gap =
        dim(&plan.styles.settings["unorderedLists"]["gap"], dpi, normal.text.size, normal.text.size * 0.5).max(0.);
    let mut occupied = vec![0; cols];
    let mut prepared = Vec::new();
    for (r, row) in rows.iter().enumerate() {
        let mut col = 0;
        // Dense source rows include a hiddenBy placeholder for every
        // covered position. Occupied grid slots already account for them.
        let row = row.as_array().map(Vec::as_slice).unwrap_or_default();
        let mut visible = row.iter().enumerate().filter(|(_, cell)| cell["hiddenBy"].is_null());
        while col < cols {
            let (source_column, cell) = visible.next().map_or((None, &Value::Null), |(i, v)| (Some(i), v));
            while col < cols && occupied[col] > r {
                col += 1
            }
            if col >= cols {
                break;
            }
            let colspan = cell["colSpan"].as_u64().unwrap_or(1).clamp(1, (cols - col) as u64) as usize;
            let rowspan = cell["rowSpan"].as_u64().unwrap_or(1).clamp(1, (rows.len() - r) as u64) as usize;
            occupied[col..col + colspan].fill(r + rowspan);
            let header = cell["isHeader"].as_bool().unwrap_or(r < declared);
            let mut style = if header { bold.clone() } else { normal.clone() };
            style.rtl = rtl;
            // The sides are those of the direction that the table reads in.
            style.align = match cell["align"].as_str() {
                Some("center") => Alignment::Center,
                Some("right" | "end") if rtl => Alignment::End,
                Some("right" | "end") => Alignment::Right,
                Some("justify") => Alignment::Justify,
                _ => Alignment::Start,
            };
            let content = if cell.is_string() { text(cell) } else { text(&cell["content"]) };
            let measure = (xs[col + colspan] - xs[col] - padding * 2.0).max(1.0);
            let mut source = if let Some(q) = questions.as_mut().filter(|_| content.contains("[[")) {
                super::super::printed::cell(q, plan, worker, &mut style, content)?
            } else {
                crate::Parser::cell(content, plan.doc.config())
            };
            crate::layout::symbols::attach(&mut source, plan.doc);
            let source = plan.outline.described(source, plan.labels);
            let capitals = (header && settings["headerTextTransform"] == "uppercase").then(|| source.in_capitals());
            let printed = capitals.as_ref().unwrap_or(&source);
            let mut p = worker.cell(printed, content.utf16_len(), &style, measure, gap)?;
            hold(&mut p);
            let attributed = source.value.as_ref() != content
                || source.spans.iter().any(|s| {
                    s.marks != Marks::default()
                        || !matches!(s.role, Inline::Text)
                        || s.replacement.is_some()
                        || !s.attrs.is_empty()
                });
            let picture = fit_image(plan, &cell["image"], measure, (style.align, rtl));
            let text_y = picture.as_ref().map_or(0., |img| img.bounds.height + if p.depth > 0. { padding } else { 0. });
            let required = (text_y + p.depth).max(style.text.leading) + padding * 2.;
            let fill = if header && settings["headerBackgroundEnabled"] != false {
                Color::read(&settings["headerBackground"], Color::rgb(240, 240, 240))
            } else if !header
                && settings["bodyAlternateBackgroundEnabled"] == true
                && r >= headers
                && (r - headers) % 2 == 1
            {
                Color::read(&settings["bodyAlternateBackground"], Color::CLEAR)
            } else if !header && settings["bodyBackgroundEnabled"] == true {
                Color::read(&settings["bodyBackground"], Color::CLEAR)
            } else {
                Color::CLEAR
            };
            prepared.push(PreparedCell {
                content: source.value.clone(),
                rich_text: attributed.then(|| Arc::new(source)),
                alignment: style.align,
                row: r,
                col,
                source_column,
                colspan,
                rowspan,
                header,
                fill: Color::read(
                    cell.get("background").filter(|v| v.is_object()).unwrap_or(&cell["backgroundColor"]),
                    fill,
                ),
                picture,
                text_y,
                required,
                vertical: match cell["verticalAlign"].as_str() {
                    Some("bottom") => 1.,
                    Some("middle") => 0.5,
                    _ => 0.,
                },
                paragraph: p,
            });
            col += colspan;
        }
    }
    Ok(Grid {
        cells: prepared,
        rows: rows.len(),
        columns: cols,
        headers,
        xs,
        rtl,
        width,
        padding,
        leading: normal.text.leading,
        rules: Rules::read(settings, dpi, normal.text.size),
        stroke: Color::read(&settings["borderColor"], Color::BLACK),
        radius: dim(&settings["borderRadius"], dpi, normal.text.size, 0.),
    })
}

/// The named style of a table, or the one of the document.
pub(crate) fn settings<'a>(styles: &'a crate::Styles, spec: &Value) -> &'a Value {
    spec["table"]["styleId"]
        .as_str()
        .and_then(|id| styles.settings["tableStyles"].as_array()?.iter().find(|s| s["id"] == id))
        .unwrap_or(&styles.settings["tableStyle"])
}

impl Grid {
    /// How many rows of a cell that covers `span` of them from row `row`
    /// stand one under the other from place `at` of `rows`.
    fn reach(rows: &[usize], at: usize, row: usize, span: usize) -> usize {
        (1..span).take_while(|n| rows.get(at + n) == Some(&(row + n))).count() + 1
    }

    fn heights(&self, rows: &[usize], cells: &[(usize, usize, &PreparedCell)]) -> Vec<f64> {
        let mut heights = vec![self.leading; rows.len()];
        for (at, _, cell) in cells.iter().filter(|(_, span, _)| *span == 1) {
            heights[*at] = heights[*at].max(cell.required);
        }
        // Row-spanning content does not inflate neighbours that already fit.
        for (at, span, cell) in cells.iter().filter(|(_, span, _)| *span > 1) {
            let under = &mut heights[*at..at + span];
            let need = cell.required - under.iter().sum::<f64>();
            if need > 0. {
                under[span - 1] += need;
            }
        }
        heights
    }

    /// The cells that stand in `rows`, with their places and the rows they
    /// cover there.
    fn standing<'a>(&'a self, rows: &'a [usize]) -> impl Iterator<Item = (usize, usize, &'a PreparedCell)> {
        self.cells.iter().filter_map(|cell| {
            let at = rows.binary_search(&cell.row).ok()?;
            Some((at, Self::reach(rows, at, cell.row, cell.rowspan), cell))
        })
    }

    /// Empty cells under one that starts in a row left out.
    fn orphans(&self, rows: &[usize]) -> Vec<PreparedCell> {
        let mut out = vec![];
        for cell in self.cells.iter().filter(|c| c.rowspan > 1) {
            let reach =
                rows.binary_search(&cell.row).map_or(0, |at| Self::reach(rows, at, cell.row, cell.rowspan) + at);
            for &row in rows[reach..].iter().filter(|r| (cell.row + 1..cell.row + cell.rowspan).contains(r)) {
                out.extend((cell.col..cell.col + cell.colspan).map(|col| PreparedCell {
                    content: Arc::from(""),
                    rich_text: None,
                    row,
                    col,
                    source_column: None,
                    colspan: 1,
                    rowspan: 1,
                    picture: None,
                    text_y: 0.,
                    required: self.leading + 2. * self.padding,
                    paragraph: Paragraph { lines: [].into(), depth: 0., ..cell.paragraph.clone() },
                    ..cell.clone()
                }));
            }
        }
        out
    }

    pub fn rows(&self) -> Rows {
        let all = (0..self.rows).collect::<Vec<_>>();
        let cells = self.standing(&all).collect::<Vec<_>>();
        let mut free = vec![true; self.rows];
        for cell in &self.cells {
            free[cell.row..cell.row + cell.rowspan - 1].fill(false);
        }
        let mut heads = vec![false; self.rows];
        for row in self.cells.chunk_by(|a, b| a.row == b.row) {
            let single = row.len() == 1 && row[0].colspan >= self.columns && self.columns > 1;
            heads[row[0].row] = row[0].row >= self.headers && (single || row.iter().all(|c| c.header));
        }
        Rows { heights: self.heights(&all, &cells), free, heads }
    }

    /// Lay out a part of the table, or all of it.
    pub fn set(&self, part: Option<Part>, lines: &mut Vec<PlacedLine>) -> (Table, f64) {
        let rows: Vec<usize> = match part {
            None => (0..self.rows).collect(),
            Some(p) if p.start == 0 => (0..p.end).collect(),
            Some(p) => (0..self.headers).chain(p.start.max(self.headers)..p.end).collect(),
        };
        let orphans = if part.is_some() { self.orphans(&rows) } else { vec![] };
        let mut set = self.standing(&rows).collect::<Vec<_>>();
        if !orphans.is_empty() {
            set.extend(orphans.iter().map(|c| (rows.binary_search(&c.row).unwrap_or(0), 1, c)));
            set.sort_by_key(|(_, _, c)| (c.row, c.col));
        }
        let mut ys = vec![0.0];
        for h in self.heights(&rows, &set) {
            ys.push(ys.last().unwrap() + h)
        }
        let (xs, padding) = (&self.xs, self.padding);
        let mut cells = Vec::with_capacity(set.len());
        for (at, span, cell) in set {
            let c = cell.col;
            let left = if self.rtl { self.width - xs[c + cell.colspan] } else { xs[c] };
            let bounds = Rect::new(left, ys[at], xs[c + cell.colspan] - xs[c], ys[at + span] - ys[at]);
            let start = lines.len();
            let occupied = cell.text_y + cell.paragraph.depth;
            let y = ys[at] + padding + (bounds.height - 2. * padding - occupied).max(0.) * cell.vertical;
            let x = left + padding;
            let image = cell.picture.clone().map(|mut i| {
                i.bounds = i.bounds.translate(Point::new(x, y));
                Arc::new(i)
            });
            paragraph_lines(&cell.paragraph, x, y + cell.text_y, LineRole::Cell(cell.row, c), lines);
            cells.push(Cell {
                content: cell.content.clone(),
                image,
                rich_text: cell.rich_text.clone(),
                alignment: cell.alignment,
                row: cell.row,
                column: c,
                source_column: cell.source_column,
                row_span: span,
                column_span: cell.colspan,
                header: cell.header,
                bounds,
                fill: cell.fill,
                lines: start..lines.len(),
            });
        }
        let depth = *ys.last().unwrap();
        let continues = part.is_some_and(|p| p.continues);
        let (rules, stroke_width) = self.rules.draw(&cells, &ys, self.headers, self.columns, continues);
        let bounds = Rect::new(0.0, 0.0, self.width, depth);
        // A part of a cut table is square at the ends where it goes on.
        let radius = self.radius.min(self.width / 2.).min(depth / 2.).max(0.);
        let top = if part.is_some_and(|p| p.start > 0) { 0. } else { radius };
        let foot = if continues { 0. } else { radius };
        let table = Table {
            rules,
            answer: None,
            part: None,
            bounds,
            rows: self.rows,
            columns: self.columns,
            header_rows: self.headers,
            cells: cells.into(),
            stroke: self.stroke,
            stroke_width,
            frame: TableFrame::new(bounds, [top, top, foot, foot], stroke_width).map(Arc::new),
        };
        (table, depth)
    }
}

fn fit_image(plan: &Plan<'_>, value: &Value, width: f64, (align, rtl): (Alignment, bool)) -> Option<Image> {
    let key = value["resourceId"].as_str()?;
    let entry = plan.doc.resource(key)?.editorial(plan.doc);
    let spec = entry.as_ref();
    if !matches!(spec["kind"].as_str(), Some("bitmap" | "svg")) {
        return None;
    }
    let fraction = value["width"].as_f64().filter(|n| n.is_finite() && *n > 0.).unwrap_or(1.).min(1.);
    let (mut img, _) =
        image(key, spec, (width * fraction).max(1.), f64::MAX, plan.styles, Some("left"), super::ImageSlot::Container);
    img.file.as_deref().filter(|f| !f.is_empty())?;
    if img.alt.is_empty() && spec["altText"].is_null() {
        img.alt = text(&spec["caption"]).into();
    }
    let slack = (width - img.bounds.width).max(0.);
    img.bounds.x = match align {
        Alignment::Center => slack / 2.,
        Alignment::Right => slack,
        Alignment::End => {
            if rtl {
                0.
            } else {
                slack
            }
        }
        _ => {
            if rtl {
                slack
            } else {
                0.
            }
        }
    };
    Some(img)
}

/// The rules of a table, with their widths.
pub(crate) struct Rules {
    /// The pattern, or none for the rules of a booktabs table.
    pub kind: Option<TableRules>,
    pub grid: f64,
    pub heavy: f64,
    pub light: f64,
    pub span: f64,
    /// How much a rule under a wide header cell loses at each end.
    pub trim: Option<f64>,
    pub groups: bool,
    /// The rule that closes a part which goes on overleaf.
    foot: f64,
}

impl Rules {
    pub(crate) fn read(settings: &Value, dpi: f64, em: f64) -> Self {
        let kind = match settings["rules"].as_str() {
            _ if settings["borders"] == false => Some(TableRules::None),
            Some("none") => Some(TableRules::None),
            Some("horizontal") => Some(TableRules::Horizontal),
            Some("outer") => Some(TableRules::Outer),
            Some("booktabs") => None,
            _ => Some(TableRules::Grid),
        };
        let weight = |name: &str, default: f64| {
            let n = dim(&settings[name], dpi, em, em * default);
            if n > 0. { n.max(0.25) } else { 0. }
        };
        let (heavy, light) = (weight("heavyRuleWidth", 0.08), weight("lightRuleWidth", 0.05));
        Self {
            kind,
            grid: dim(&settings["borderWidth"], dpi, em, 0.75 * dpi / 72.).max(0.25),
            heavy,
            light,
            span: weight("spanRuleWidth", 0.03),
            trim: match settings["spanRules"].as_str() {
                Some("none") => None,
                Some("trimmed") => Some(dim(&settings["spanRuleTrim"], dpi, em, em * 0.5).max(0.)),
                _ => Some(0.),
            },
            groups: settings["groupRules"] == true,
            foot: match settings["continuedFootRule"].as_str() {
                Some("bottom") => heavy,
                Some("none") => 0.,
                _ => light,
            },
        }
    }

    fn draw(
        &self,
        cells: &[Cell],
        edges: &[f64],
        headers: usize,
        columns: usize,
        continues: bool,
    ) -> (TableRules, f64) {
        if let Some(kind) = &self.kind {
            return (kind.clone(), if *kind == TableRules::None { 0. } else { self.grid });
        }
        let Self { heavy, light, span, .. } = *self;
        let mut strokes = vec![];
        let mut add = |left: f64, right: f64, y: f64, w: f64| {
            if w > 0. && right - left > 1e-6 {
                strokes.push(Rect::new(left, y - w / 2., right - left, w));
            }
        };
        let width = cells.iter().map(|c| c.bounds.right()).fold(0., f64::max);
        let bottom = *edges.last().unwrap();
        add(0., width, 0., heavy);
        let header = edges[headers.min(edges.len() - 1)];
        if let Some(trim) = self.trim {
            for c in cells.iter().take_while(|c| c.row < headers) {
                if c.column_span > 1 && c.bounds.bottom() < header - 1e-6 {
                    add(c.bounds.x + trim, c.bounds.right() - trim, c.bounds.bottom(), span);
                }
            }
        }
        if headers > 0 && header < bottom - 1e-6 {
            add(0., width, header, light);
        }
        if self.groups {
            for row in cells.chunk_by(|a, b| a.row == b.row) {
                let first = &row[0];
                if first.row >= headers
                    && first.bounds.y > header + 0.01
                    && (row.iter().all(|c| c.header) || (row.len() == 1 && columns > 1 && first.column_span == columns))
                {
                    add(0., width, first.bounds.y, light);
                }
            }
        }
        add(0., width, bottom, if continues { self.foot } else { heavy });
        (TableRules::Booktabs(strokes.into()), heavy.max(light).max(span))
    }
}
