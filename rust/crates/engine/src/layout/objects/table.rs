//! Fit cells and their local content before placing the table in a frame.
use super::{Plan, image, paragraph_lines, text, value};
use crate::{
    Alignment, Color, Composer, Error, Measures, Paragraph, ParagraphStyle, Point, Rect, Result,
    markup::{Inline, Marks, Text},
    style::dim,
    vdt::{Cell, Image, LineRole, Object, PlacedLine, Table, TableRules},
};
use serde_json::Value;
use std::sync::Arc;

fn cell_style(base: &ParagraphStyle, settings: &Value, body: &Value, header: bool, dpi: f64) -> ParagraphStyle {
    let mut p = base.clone();
    p.emphasis = crate::Emphasis::Italic;
    let prefix = if header { "header" } else { "body" };
    let field = |k: &str| &settings[format!("{prefix}{k}")];
    if let Some(f) = field("FontFamily").as_str() {
        p.text.set_family(f)
    }
    p.text.size = dim(field("FontSize"), dpi, p.text.size, p.text.size).max(0.1);
    p.text.leading =
        dim(&settings["lineHeight"], dpi, p.text.size, p.text.size * base.text.leading / base.text.size).max(0.1);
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

pub(super) fn table(
    plan: &Plan<'_>,
    worker: &mut Composer,
    base: &ParagraphStyle,
    spec: &Value,
    width: f64,
    lines: &mut Vec<PlacedLine>,
) -> Result<(Object, f64)> {
    let m = &spec["table"]["model"];
    let rows = m["rows"].as_array().ok_or_else(|| Error::Layout("table has no rows".into()))?;
    let header_rows = m["headerRowCount"].as_u64().unwrap_or(0).min(rows.len() as u64) as usize;
    let settings = spec["table"]["styleId"]
        .as_str()
        .and_then(|id| plan.styles.settings["tableStyles"].as_array()?.iter().find(|s| s["id"] == id))
        .unwrap_or(&plan.styles.settings["tableStyle"]);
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
    let dpi = plan.styles.page.dpi;
    let body = &plan.styles.settings["bodyText"];
    let normal = cell_style(base, settings, body, false, dpi);
    let bold = cell_style(base, settings, body, true, dpi);
    let padding = dim(&settings["cellPadding"], dpi, normal.text.size, normal.text.size * 0.3).max(0.0);
    let mut sizes = vec![0.0_f64; rows.len()];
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
            let header = cell["isHeader"].as_bool().unwrap_or(r < header_rows);
            let mut style = if header { bold.clone() } else { normal.clone() };
            style.align = match cell["align"].as_str() {
                Some("center") => Alignment::Center,
                Some("right" | "end") => Alignment::Right,
                Some("justify") => Alignment::Justify,
                _ => Alignment::Start,
            };
            let content = if cell.is_string() { text(cell) } else { text(&cell["content"]) };
            let measure = (xs[col + colspan] - xs[col] - padding * 2.0).max(1.0);
            let mut source = crate::Parser::cell(content, plan.doc.config());
            crate::layout::symbols::attach(&mut source, plan.doc);
            let source = plan.outline.described(source, plan.labels);
            let capitals = (header && settings["headerTextTransform"] == "uppercase").then(|| source.in_capitals());
            let printed = capitals.as_ref().unwrap_or(&source);
            let p = worker.text(printed, content.encode_utf16().count(), &style, &Measures::uniform(&measure))?;
            let attributed = source.value.as_ref() != content
                || source.spans.iter().any(|s| {
                    s.marks != Marks::default()
                        || !matches!(s.role, Inline::Text)
                        || s.replacement.is_some()
                        || !s.attrs.is_empty()
                });
            let picture = fit_image(plan, &cell["image"], measure, style.align);
            let text_y = picture.as_ref().map_or(0., |img| img.bounds.height + if p.depth > 0. { padding } else { 0. });
            let required = (text_y + p.depth).max(style.text.leading) + padding * 2.;
            if rowspan == 1 {
                sizes[r] = sizes[r].max(required)
            }
            let fill = if header && settings["headerBackgroundEnabled"] != false {
                Color::read(&settings["headerBackground"], Color::rgb(240, 240, 240))
            } else if !header
                && settings["bodyAlternateBackgroundEnabled"] == true
                && r >= header_rows
                && (r - header_rows) % 2 == 1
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
    // Row-spanning content does not inflate neighbours that already fit.
    for cell in prepared.iter().filter(|c| c.rowspan > 1) {
        let span = &mut sizes[cell.row..cell.row + cell.rowspan];
        let need = cell.required - span.iter().sum::<f64>();
        if need > 0. {
            span[cell.rowspan - 1] += need;
        }
    }
    let mut ys = vec![0.0];
    for h in sizes {
        ys.push(ys.last().unwrap() + h)
    }
    let mut cells = Vec::with_capacity(prepared.len());
    for cell in prepared {
        let r = cell.row;
        let c = cell.col;
        let bounds = Rect::new(xs[c], ys[r], xs[c + cell.colspan] - xs[c], ys[r + cell.rowspan] - ys[r]);
        let start = lines.len();
        let occupied = cell.text_y + cell.paragraph.depth;
        let y = ys[r] + padding + (bounds.height - 2. * padding - occupied).max(0.) * cell.vertical;
        let x = xs[c] + padding;
        let image = cell.picture.map(|mut i| {
            i.bounds = i.bounds.translate(Point::new(x, y));
            Arc::new(i)
        });
        paragraph_lines(&cell.paragraph, x, y + cell.text_y, LineRole::Cell(r, c), lines);
        cells.push(Cell {
            content: cell.content,
            image,
            rich_text: cell.rich_text,
            alignment: cell.alignment,
            row: r,
            column: c,
            source_column: cell.source_column,
            row_span: cell.rowspan,
            column_span: cell.colspan,
            header: cell.header,
            bounds,
            fill: cell.fill,
            lines: start..lines.len(),
        });
    }
    let depth = *ys.last().unwrap();
    let (rules, stroke_width) = rules(settings, dpi, normal.text.size, &cells, &ys, header_rows, cols);
    let table = Table {
        rules,
        answer: None,
        bounds: Rect::new(0.0, 0.0, width, depth),
        rows: rows.len(),
        columns: cols,
        header_rows,
        cells: cells.into(),
        stroke: Color::read(&settings["borderColor"], Color::BLACK),
        stroke_width,
    };
    Ok((Object::Table(table), depth))
}

fn fit_image(plan: &Plan<'_>, value: &Value, width: f64, align: Alignment) -> Option<Image> {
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
        Alignment::Right | Alignment::End => slack,
        Alignment::Center => slack / 2.,
        _ => 0.,
    };
    Some(img)
}

fn rules(
    settings: &Value,
    dpi: f64,
    em: f64,
    cells: &[Cell],
    edges: &[f64],
    headers: usize,
    columns: usize,
) -> (TableRules, f64) {
    if settings["borders"] == false || settings["rules"] == "none" {
        return (TableRules::None, 0.);
    }
    let grid = dim(&settings["borderWidth"], dpi, em, 0.75 * dpi / 72.).max(0.25);
    match settings["rules"].as_str() {
        Some("horizontal") => return (TableRules::Horizontal, grid),
        Some("outer") => return (TableRules::Outer, grid),
        Some("booktabs") => {}
        _ => return (TableRules::Grid, grid),
    }
    let weight = |name: &str, default: f64| {
        let n = dim(&settings[name], dpi, em, em * default);
        if n > 0. { n.max(0.25) } else { 0. }
    };
    let heavy = weight("heavyRuleWidth", 0.08);
    let light = weight("lightRuleWidth", 0.05);
    let span = weight("spanRuleWidth", 0.03);
    let mut strokes = vec![];
    let mut add = |left: f64, right: f64, y: f64, w: f64| {
        if w > 0. && right - left > 1e-6 {
            strokes.push(Rect::new(left, y - w / 2., right - left, w));
        }
    };
    let width = cells.iter().map(|c| c.bounds.right()).fold(0., f64::max);
    let bottom = *edges.last().unwrap();
    add(0., width, 0., heavy);
    let header = edges[headers];
    if settings["spanRules"] != "none" {
        let trim = if settings["spanRules"] == "trimmed" {
            dim(&settings["spanRuleTrim"], dpi, em, em * 0.5).max(0.)
        } else {
            0.
        };
        for c in cells.iter().take_while(|c| c.row < headers) {
            if c.column_span > 1 && c.bounds.bottom() < header - 1e-6 {
                add(c.bounds.x + trim, c.bounds.right() - trim, c.bounds.bottom(), span);
            }
        }
    }
    if headers > 0 && header < bottom - 1e-6 {
        add(0., width, header, light);
    }
    if settings["groupRules"] == true {
        for row in cells.chunk_by(|a, b| a.row == b.row) {
            let first = &row[0];
            if first.row > headers
                && (row.iter().all(|c| c.header) || (row.len() == 1 && columns > 1 && first.column_span == columns))
            {
                add(0., width, first.bounds.y, light);
            }
        }
    }
    add(0., width, bottom, heavy);
    (TableRules::Booktabs(strokes.into()), heavy.max(light).max(span))
}
