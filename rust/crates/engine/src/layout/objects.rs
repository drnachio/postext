use super::{Content, Display, FloatPosition, Item, Plan};
use crate::{
    Alignment, BlockId, Color, Composer, Error, Measures, Paragraph, ParagraphStyle, Point, Rect, Result, WritingMode,
    markup::Marks,
    style::dim,
    vdt::{Cell, Image, LineRole, Object, PlacedLine, Role, Table},
};
use serde_json::Value;
use std::sync::Arc;

pub(super) fn text(v: &Value) -> &str {
    v.as_str().or_else(|| v["text"].as_str()).unwrap_or_default()
}
pub(super) fn paragraph_lines(p: &Paragraph, left: f64, top: f64, role: LineRole, out: &mut Vec<PlacedLine>) {
    let mut y = top;
    for line in p.lines.iter() {
        let bounds = Rect::new(left + line.offset, y, line.natural, line.height);
        out.push(PlacedLine { bounds, line: line.clone(), role });
        y += line.height;
    }
}
fn value(v: &Value, default: f64) -> f64 {
    v.as_f64().filter(|n| n.is_finite() && *n > 0.0 && *n <= 1e7).unwrap_or(default)
}

fn crop_rect(spec: &Value) -> Option<Rect> {
    let x = spec["x"].as_f64()?;
    let y = spec["y"].as_f64()?;
    let right = (x + spec["width"].as_f64()?).clamp(0., 1.);
    let bottom = (y + spec["height"].as_f64()?).clamp(0., 1.);
    let x = x.clamp(0., 1.);
    let y = y.clamp(0., 1.);
    let w = right - x;
    let h = bottom - y;
    (w >= 0.02 && h >= 0.02 && (w < 1. - 1e-6 || h < 1. - 1e-6)).then(|| Rect::new(x, y, w, h))
}
fn image(id: &str, spec: &Value, width: f64, height: f64, dpi: f64, align: Option<&str>) -> (Object, f64) {
    let bitmap = spec["bitmap"].is_object();
    let media = if bitmap {
        &spec["bitmap"]
    } else if spec["svg"].is_object() {
        &spec["svg"]
    } else {
        spec
    };
    let crop = crop_rect(&spec["crop"]);
    let w = value(&media["width"], width);
    let h = value(&media["height"], w * if spec["svg"].is_object() { 0.75 } else { 0.65 });
    let sw = w * crop.map_or(1., |r| r.width);
    let sh = h * crop.map_or(1., |r| r.height);
    let normal = if bitmap { sw * dpi / value(&media["resolution"], dpi) } else { width };
    let mut dw = value(&spec["displayWidth"], normal).min(width);
    let mut dh = dw * sh / sw;
    if dh > height && dh > 0.0 {
        dw *= height / dh;
        dh = height
    }
    let factor = match align {
        Some("right" | "end") => 1.,
        Some("center") => 0.5,
        None if !bitmap => 0.5,
        _ => 0.,
    };
    let bounds = Rect::new((width - dw) * factor, 0.0, dw, dh);
    let img = Image {
        id: id.into(),
        file: spec["file"].as_str().or_else(|| media["fileId"].as_str()).map(Arc::from),
        svg: spec["svg"].as_str().map(Arc::from),
        bounds,
        alt: text(spec.get("alt").unwrap_or(&spec["altText"])).into(),
        decorative: spec["decorative"] == true,
        crop,
        intrinsic: if media["width"].is_number() && media["height"].is_number() {
            Some((w.round() as u32, h.round() as u32))
        } else {
            None
        },
    };
    (Object::Image(img), dh)
}

fn cell_style(base: &ParagraphStyle, settings: &Value, header: bool, dpi: f64) -> ParagraphStyle {
    let mut p = base.clone();
    let prefix = if header { "header" } else { "body" };
    let field = |k: &str| &settings[format!("{prefix}{k}")];
    if let Some(f) = field("FontFamily").as_str() {
        p.text.family = f.into()
    }
    p.text.size = dim(field("FontSize"), dpi, p.text.size, p.text.size).max(0.1);
    p.text.leading =
        dim(&settings["lineHeight"], dpi, p.text.size, p.text.size * base.text.leading / base.text.size).max(0.1);
    p.text.weight = if field("Bold") == true { 700 } else { 400 };
    p.text.italic = field("Italic") == true;
    p.text.color = Color::read(field("Color"), base.text.color);
    p.align = Alignment::Start;
    p
}

struct PreparedCell {
    content: Arc<str>,
    alignment: Alignment,
    row: usize,
    col: usize,
    colspan: usize,
    rowspan: usize,
    header: bool,
    fill: Color,
    paragraph: Paragraph,
}

fn table(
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
    let settings = &plan.styles.settings["tableStyle"];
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
    let normal = cell_style(base, settings, false, dpi);
    let bold = cell_style(base, settings, true, dpi);
    let padding = dim(&settings["cellPadding"], dpi, normal.text.size, normal.text.size * 0.3).max(0.0);
    let mut sizes = vec![0.0_f64; rows.len()];
    let mut occupied = vec![0; cols];
    let mut prepared = Vec::new();
    for (r, row) in rows.iter().enumerate() {
        let mut col = 0;
        // Dense source rows include a hiddenBy placeholder for every
        // covered position. Occupied grid slots already account for them.
        let row = row.as_array().map(Vec::as_slice).unwrap_or_default();
        let mut visible = row.iter().filter(|cell| cell["hiddenBy"].is_null());
        while col < cols {
            let cell = visible.next().unwrap_or(&Value::Null);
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
                Some("right") => Alignment::Right,
                Some("justify") => Alignment::Justify,
                _ => Alignment::Start,
            };
            let content = if cell.is_string() { text(cell) } else { text(&cell["content"]) };
            let measure = (xs[col + colspan] - xs[col] - padding * 2.0).max(1.0);
            let p = worker.plain(content, &style, measure)?;
            let depth = (p.depth.max(style.text.leading) + padding * 2.0) / rowspan as f64;
            for h in &mut sizes[r..r + rowspan] {
                *h = h.max(depth)
            }
            let fill = if header && settings["headerBackgroundEnabled"] != false {
                Color::read(&settings["headerBackground"], Color::rgb(240, 240, 240))
            } else if settings["bodyBackgroundEnabled"] == true {
                Color::read(&settings["bodyBackground"], Color::CLEAR)
            } else {
                Color::CLEAR
            };
            prepared.push(PreparedCell {
                content: content.into(),
                alignment: style.align,
                row: r,
                col,
                colspan,
                rowspan,
                header,
                fill: Color::read(&cell["backgroundColor"], fill),
                paragraph: p,
            });
            col += colspan;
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
        paragraph_lines(&cell.paragraph, xs[c] + padding, ys[r] + padding, LineRole::Cell(r, c), lines);
        cells.push(Cell {
            content: cell.content,
            alignment: cell.alignment,
            row: r,
            column: c,
            row_span: cell.rowspan,
            column_span: cell.colspan,
            header: cell.header,
            bounds,
            fill: cell.fill,
            lines: start..lines.len(),
        });
    }
    let depth = *ys.last().unwrap();
    let table = Table {
        answer: None,
        bounds: Rect::new(0.0, 0.0, width, depth),
        rows: rows.len(),
        columns: cols,
        header_rows,
        cells: cells.into(),
        stroke: Color::read(&settings["borderColor"], Color::BLACK),
        stroke_width: dim(&settings["borderWidth"], dpi, normal.text.size, 0.5 * dpi / 72.0),
    };
    Ok((Object::Table(table), depth))
}

pub(super) fn inline(plan: &Plan<'_>, key: &str, spec: &Value) -> bool {
    let Some(resource) = plan.doc.resource(key) else { return true };
    let position = spec["placement"].get("position").unwrap_or_else(|| resource.placement(plan.doc, "position"));
    matches!(position.as_str(), Some("here" | "paragraph"))
}

pub(super) fn build(
    plan: &Plan<'_>,
    worker: &mut Composer,
    id: BlockId,
    key: &Arc<str>,
    spec: &Value,
    width: f64,
) -> Result<Vec<Item>> {
    let page = &plan.styles.page;
    let mut style = plan.styles.body.as_ref().clone();
    style.first_indent = 0.0;
    style.indent = 0.0;
    style.runt.0 = 0.0;
    style.writing = WritingMode::Horizontal;
    style.before = style.text.leading * 0.5;
    style.after = style.before;
    style.snap = true;
    let kind = if plan.doc.resource(key).is_some() || plan.doc.config().get("resourceTypes").is_some() {
        spec["typeId"].as_str().and_then(|id| plan.doc.resource_type(id))
    } else {
        None
    };
    let defaults = kind.map_or(&Value::Null, |t| &t["defaultPlacement"]);
    let placement = |key: &str| spec["placement"].get(key).unwrap_or(&defaults[key]);
    style.span = placement("span") == "page" || spec["span"] == "page";
    let floating = if page.writing.vertical() {
        None
    } else {
        match placement("position").as_str() {
            Some("here" | "paragraph") => None,
            Some("top") => Some(FloatPosition::Top),
            Some("bottom") => Some(FloatPosition::Bottom),
            _ => Some(FloatPosition::Auto),
        }
    };
    let width = if style.span { page.content_area(0).width } else { width };
    let mut lines = vec![];
    let is_table = spec["table"]["model"]["rows"].is_array();
    let (object, mut depth) = if is_table {
        table(plan, worker, &style, spec, width, &mut lines)?
    } else {
        image(
            key,
            spec,
            width,
            (page.content_area(0).height - style.text.leading * 2.0).max(1.0),
            page.dpi,
            placement("align").as_str(),
        )
    };
    if floating.is_none() {
        style.before = style.text.leading;
        style.after = 0.;
    }
    let mut resolved = None;
    let caption = text(&spec["caption"]);
    let label = plan.outline.resources.get(key).map_or("", |s| s.caption.as_str());
    if !caption.is_empty() || kind.is_some_and(|k| k["captionPrefix"].as_str().is_some_and(|s| !s.is_empty())) {
        let settings = &plan.styles.settings["captionStyle"];
        let mut c = style.overlay(settings, page)?;
        c.align = match settings["align"].as_str() {
            Some("center") => Alignment::Center,
            Some("right") => Alignment::Right,
            _ => Alignment::Start,
        };
        c.hyphenate = settings["hyphenation"] == true;
        c.text.bold_color = Color::read(&settings["labelColor"], c.text.color);
        c.text.italic_color = c.text.color;
        let separator = settings["labelSeparator"].as_str().unwrap_or(". ");
        let prefix = if label.is_empty() { String::new() } else { format!("{label}{separator}") };
        let plain = crate::Parser::snippet(caption, plan.doc.config());
        #[cfg(feature = "csl")]
        let source = plan.outline.citation_pages.as_ref().and_then(|v| v.captions.get(key)).unwrap_or(&plain);
        #[cfg(not(feature = "csl"))]
        let source = &plain;
        let full = source.captioned(
            if caption.is_empty() { prefix.trim_end() } else { &prefix },
            Marks { bold: settings["labelBold"] != false, italic: settings["labelItalic"] == true, ..Marks::default() },
            settings["descriptionItalic"] == true,
        );
        let paragraph = worker.text(&full, full.units(), &c, &Measures::uniform(&width))?;
        depth += dim(&settings["gap"], page.dpi, c.text.size, 0.0);
        paragraph_lines(&paragraph, 0.0, depth, LineRole::Caption, &mut lines);
        depth += paragraph.depth;
        resolved = Some(Arc::new(full));
    }
    let display = Display {
        caption: resolved,
        floating,
        object: Some(Arc::new(object)),
        lines: lines.into(),
        depth: depth.max(0.01),
    };
    Ok(vec![Item {
        id,
        role: if is_table { Role::Table } else { Role::Figure },
        anchor: Some(key.clone()),
        style: Arc::new(style),
        content: Content::Display(display),
    }])
}

pub(super) fn translated(object: &Object, delta: Point) -> Object {
    match object {
        Object::Image(image) => Object::Image(Image { bounds: image.bounds.translate(delta), ..image.clone() }),
        Object::Vector { bounds, svg, alt } => {
            Object::Vector { bounds: bounds.translate(delta), svg: svg.clone(), alt: alt.clone() }
        }
        Object::Table(table) => {
            let cells = table.cells.iter().map(|c| Cell { bounds: c.bounds.translate(delta), ..c.clone() }).collect();
            Object::Table(Table { bounds: table.bounds.translate(delta), cells, ..table.clone() })
        }
    }
}
