//! Figures and tables, with their captions and notes.
use super::{Record, Sheet, block::align, hex, line, rect, styled};
use crate::tree::value::{Map, Value, json};
use crate::utf16::Utf16 as _;
use crate::{
    Alignment, ParagraphStyle, Point, Rect, Snapshot, Transform,
    vdt::{Fragment, Image, LineRole, Object, PlacedLine, PlateArea, ReferenceKind, Table, TableRules},
};

/// A figure stands upright among vertical lines, so it is turned on the axes
/// of the flow.
pub(super) fn upright(sheet: Sheet<'_>, f: &Fragment) -> bool {
    let writing = sheet.frame.map_or(sheet.page.writing, |frame| frame.writing);
    f.transform == Transform::IDENTITY && writing.vertical() && sheet.axes.0[0].abs() < 1e-9
}

/// A turned object is described upright, from the corner of its own frame.
fn local<'a>(sheet: Sheet<'a>, f: &Fragment) -> Sheet<'a> {
    if f.transform == Transform::IDENTITY && !upright(sheet, f) {
        return sheet;
    }
    let origin = f.bounds.origin();
    Sheet { axes: Transform::translation(Point::new(-origin.x, -origin.y)), ..sheet }
}

/// The foot of a figure or a table and of its words, without the room up to
/// the grid. None for a comic, which has no words around it.
pub(super) fn foot(f: &Fragment) -> Option<f64> {
    let body = match f.object.as_deref()? {
        Object::Image(i) => i.bounds,
        Object::Table(t) => t.bounds,
        Object::Vector { bounds, .. } => *bounds,
        Object::Comic(_) => return None,
    };
    let words = |l: &&PlacedLine| matches!(l.role, LineRole::Caption | LineRole::ResourceNote | LineRole::Generated);
    let lines = f.lines.iter().filter(words).map(|l| l.bounds.bottom());
    let bar = f.caption_background.as_deref().map(|b| b.0.bottom());
    Some(lines.chain(bar).fold(body.bottom(), f64::max))
}

pub(super) fn write(sheet: Sheet<'_>, f: &Fragment, outline: Rect) -> Option<Value> {
    let Sheet { book, .. } = sheet;
    let object = f.object.as_deref()?;
    let doc = book.document();
    // A table or a picture written in the text has a record of its own.
    let own = book.block(f.block).and_then(|b| doc.block_resource(b));
    let id = match object {
        Object::Image(i) => i.id.as_ref(),
        _ => f.anchor.as_deref().or_else(|| own.as_ref()?["id"].as_str())?,
    };
    let own = own.as_ref().filter(|r| r["id"] == id);
    // One set where the text cites it can have the words of a later fence.
    let words = book.chapter(f.block.chapter).and_then(|c| c.figure_words(id));
    let cited = doc.resource(id).filter(|_| own.is_none()).map(|r| r.with_figure_words(words));
    let spec = own.map(AsRef::as_ref).or(cited.as_deref())?;
    let outer = sheet;
    let sheet = local(sheet, f);
    let axes = sheet.axes;
    let whole = axes.bounds(outline);
    let inside = |r: Rect| axes.bounds(r).translate(Point::new(-whole.x, -whole.y));
    let mut out = Record::default();
    let mut record = spec.clone();
    if let Some(fields) = record.as_object_mut().filter(|r| r["kind"] == "table" && doc.resource(id).is_none()) {
        // A table that the text writes has no dates, and a resource has both.
        for key in ["createdAt", "updatedAt"] {
            fields.entry(key).or_insert(0.into());
        }
    }
    if let Some(fields) = record.as_object_mut().filter(|_| own.is_some() && doc.resource(id).is_none())
        && let Some(alt) = fields.shift_remove("alt")
    {
        // A picture written in the text has its words under the name of a resource.
        fields.insert("altText".into(), alt);
        fields.shift_remove("decorative");
    }
    // The resolution that the document gives to its bitmaps.
    let policy = &sheet.styles(f).settings["layout"]["bitmapResolution"];
    if let Some(ppi) = record.get("bitmap").and_then(|b| crate::project::resolution::print_resolution(b, policy)) {
        record["bitmap"]["resolution"] = ppi.into();
    }
    out.set("resource", record);
    let kind = match object {
        Object::Table(_) => "table",
        _ => spec["kind"].as_str().unwrap_or("svg"),
    };
    out.set("kind", kind);
    let target = book.reference_target(id).filter(|t| matches!(t.kind, ReferenceKind::Resource(_)));
    let number = target.map_or("", |t| t.number.as_ref());
    let kinds = spec["typeId"].as_str().and_then(|t| doc.type_for_resource(t));
    let placement = kinds.map(|k| &k["defaultPlacement"]);
    let asked =
        ["width", "align"].into_iter().filter_map(|key| Some((key, placement?.get(key).filter(|v| !v.is_null())?)));
    let asked: Map = asked.map(|(k, v)| (k, v.into())).collect();
    out.some("typePlacement", (!asked.is_empty()).then_some(asked));
    out.set("number", number);
    out.set("captionPrefix", kinds.and_then(|k| k["captionPrefix"].as_str()).unwrap_or_default());
    match object {
        Object::Image(image) => {
            out.set("bodyRect", rect(inside(image.bounds)));
            out.some("fileId", image.file.as_deref()).some("bodySource", image.crop.map(rect));
            let still = &spec["video"]["poster"]["format"];
            out.some("format", spec["bitmap"]["format"].as_str().or(still.as_str()));
            let asked = book.block(f.block).filter(|b| matches!(b.kind, crate::BlockKind::Resource(_)));
            let link = asked.and_then(|b| Some(b.attrs.get("link")?.as_str())).or_else(|| spec["link"].as_str());
            let link = link.or_else(|| spec["href"].as_str());
            let link = link.filter(|_| matches!(kind, "bitmap" | "svg"));
            out.some("href", link.and_then(crate::layout::destination).as_deref());
            out.some("video", image.video.as_deref().map(crate::vdt::Video::exchange));
            let styles = sheet.styles(f);
            let on = if upright(outer, f) { outer } else { sheet };
            out.some("labels", super::label::write(on, f, image));
            out.some("score", super::drawing::diagram(image, styles));
            if spec["kind"] == "score" {
                out.set("score", super::drawing::music(sheet, f, image, spec));
            }
            if let Some(plate) = book.plate(sheet.page.index).filter(|p| std::ptr::eq(p.image, image)) {
                out.set("plateScale", plate.scale);
                out.some("plateArea", (plate.area != PlateArea::Content).then(|| plate.area.as_str()));
            }
            // How much smaller the layout made it to fit its slot.
            let here = |d: &&crate::Diagnostic| d.code == "floatShrunk" && d.page == Some(sheet.page.index);
            let scale = book.diagnostics().iter().filter(|_| f.floating).filter(here).find_map(|d| {
                let details = d.details.as_deref()?;
                details.get("resourceId").filter(|v| v.as_str() == Some(id)).and_then(|_| details.get("scale"))
            });
            out.some("shrinkScale", scale);
        }
        Object::Table(t) => {
            out.set("bodyRect", rect(inside(t.bounds))).set("table", table(sheet, f, t, spec)?);
            if let Some(part) = &t.part {
                out.set(
                    "slice",
                    json!({"startRow":part.start.max(t.header_rows),"endRow":part.end,"continued":part.start > 0,"continues":part.continues}),
                );
            }
        }
        Object::Vector { bounds, .. } => {
            out.set("bodyRect", rect(inside(*bounds)));
        }
        Object::Comic(_) => return None,
    }
    let stands = upright(outer, f);
    if stands || f.transform != Transform::IDENTITY {
        let [_, b, ..] = if stands { outer.axes.0 } else { f.transform.0 };
        let origin = outer.axes.apply(f.transform.apply(f.bounds.origin()));
        out.set(
            "rotation",
            json!({"direction":if b < 0. {"ccw"} else {"cw"},"originX":origin.x,"originY":origin.y,
                "width":f.bounds.width,"height":f.drawn_depth()}),
        );
    }
    legend(&mut out, sheet, f, kinds, number)?;
    Some(out.into())
}

pub(super) fn faces(out: &mut Record, book: &Snapshot, prefix: &str, style: &ParagraphStyle) {
    let t = &style.text;
    // Emphasis in a slanted heading row stands upright.
    let slant = prefix != "header" || !t.italic;
    let mut face = |key: &'static str, weight: u16, italic: bool| {
        let key = if prefix.is_empty() {
            format!("{}{}", key[..1].to_lowercase(), &key[1..])
        } else {
            format!("{prefix}{key}")
        };
        out.0.insert(key, Value::from(styled(book, t, weight, italic, t.size)));
    };
    face("FontString", t.weight, t.italic);
    face("BoldFontString", t.bold_weight, t.italic);
    face("ItalicFontString", t.weight, slant);
    face("BoldItalicFontString", t.bold_weight, slant);
}

/// All the words of a caption or of a note have its one colour.
fn inked(mut s: ParagraphStyle) -> ParagraphStyle {
    s.text.bold_color = s.text.color;
    s.text.italic_color = s.text.color;
    s
}

/// The body text around a figure. A box can set its own in another weight.
fn surrounding(sheet: Sheet<'_>, f: &Fragment) -> ParagraphStyle {
    let styles = sheet.styles(f);
    let mut body = ParagraphStyle::clone(&styles.body);
    let held = f.parent.and_then(|at| sheet.page.fragments.get(at)?.callout.as_deref());
    let list = styles.settings["calloutStyles"].as_array();
    let own = held.and_then(|c| list?.iter().find(|s| s["id"] == *c.style));
    if let Some(weight) = own.and_then(|s| s["body"]["fontWeight"].as_u64()) {
        body.text.weight = weight as u16;
    }
    body
}

/// The style of the captions of a type, and the colour of their labels.
pub(super) fn caption(
    sheet: Sheet<'_>,
    f: &Fragment,
    kind: Option<&serde_json::Value>,
) -> Option<(ParagraphStyle, crate::Color)> {
    let styles = sheet.styles(f);
    let settings = styles.caption_style(kind).ok()?;
    let mut caption = inked(surrounding(sheet, f).overlay(&settings, &styles.page).ok()?);
    caption.emphasis = crate::Emphasis::Italic;
    let label = crate::Color::read(&settings["labelColor"], caption.text.color);
    Some((caption, label))
}

fn legend(
    out: &mut Record,
    sheet: Sheet<'_>,
    f: &Fragment,
    kind: Option<&serde_json::Value>,
    number: &str,
) -> Option<()> {
    let styles = sheet.styles(f);
    let settings = styles.caption_style(kind).ok()?;
    let (caption, label_color) = caption(sheet, f, kind)?;
    let mut note = inked(crate::layout::note_style(&settings, &surrounding(sheet, f), &styles.page).ok()?);
    // The slant of a note is that of its words.
    note.text.italic = false;
    note.emphasis = crate::Emphasis::Italic;
    faces(out, sheet.book, "caption", &caption);
    faces(out, sheet.book, "note", &note);
    let ink = caption.text.color;
    out.set("captionColor", hex(ink)).set("noteColor", hex(note.text.color));
    out.set("captionLabelColor", hex(label_color));
    out.set("linkColor", hex(styles.body.text.reference_color));
    let label =
        f.caption.as_deref().map_or(0, |t| label(t, number, settings["labelSeparator"].as_str().unwrap_or(". ")));
    out.set("captionLines", lines(sheet, f, LineRole::Caption, &caption, label));
    out.set("noteLines", lines(sheet, f, LineRole::ResourceNote, &note, 0));
    out.set("continuesLines", lines(sheet, f, LineRole::Generated, &note, 0));
    if let Some((area, color)) = f.caption_background.as_deref() {
        out.set("captionBar", json!({"rect":rect(sheet.axes.bounds(*area)),"background":hex(*color)}));
    }
    Some(())
}

/// How many characters the name, the number and the separator of a caption take.
pub(super) fn label(text: &crate::markup::Text, number: &str, separator: &str) -> usize {
    let made = |i: usize| text.original_range(i..i + 1).is_none_or(|r| r.is_empty());
    let end = (0..text.units()).take_while(|&i| made(i)).count();
    let head: String = text.value.chars().take(end).collect();
    // Without a number, the name goes on to the separator.
    if number.is_empty()
        && let Some(at) = head.find(separator).filter(|_| !separator.is_empty())
    {
        return head[..at + separator.len()].utf16_len();
    }
    let Some(at) = head.find(number).map(|at| at + number.len()) else { return 0 };
    if !separator.is_empty() && head[at..].starts_with(separator) {
        return head[..at + separator.len()].utf16_len();
    }
    let rest = head[at..].find([' ', '\u{2028}']).unwrap_or(head.len() - at);
    let end = at + rest;
    let space = head[end..].starts_with(' ');
    head[..end + usize::from(space)].utf16_len()
}

pub(super) fn lines(
    sheet: Sheet<'_>,
    f: &Fragment,
    role: LineRole,
    style: &ParagraphStyle,
    label: usize,
) -> Vec<Value> {
    let words = line::Words::new(f.resource_text(role));
    f.lines.iter().filter(|l| l.role == role).map(|l| field(sheet, f, l, &words, style, label)).collect()
}

/// A line of a field of the resource, which is no part of the manuscript.
pub(super) fn field(
    sheet: Sheet<'_>,
    f: &Fragment,
    placed: &PlacedLine,
    words: &line::Words<'_>,
    style: &ParagraphStyle,
    label: usize,
) -> Value {
    let mut out = line::write(sheet, f, placed, words, style);
    if let Value::Object(fields) = &mut out {
        for key in ["sourceStart", "sourceEnd", "plainStart", "plainEnd", "markInk"] {
            fields.shift_remove(key);
        }
        if placed.line.space_ratio.is_some() && !placed.line.rtl && !matches!(placed.role, LineRole::Cell(..)) {
            stretch(fields, placed.line.advance);
        }
        if placed.line.letter_spacing != 0. && matches!(placed.role, LineRole::Cell(..)) {
            fields.insert("letterSpacing", (placed.line.letter_spacing + placed.line.tracking).into());
        }
        aligned(fields, placed, sheet.axes);
        // The parts of a resource have no field for the tracking of their style.
        if style.text.tracking != 0. && !fields.contains_key("letterSpacing") {
            fields.insert("letterSpacing", style.text.tracking.into());
        }
        let composed = fields.contains_key("cjkComposed");
        let mut at = placed.line.plain.start;
        let mut bold = None;
        for segment in fields.get_mut("segments").and_then(Value::as_array_mut).into_iter().flatten() {
            if at < label {
                // The room between two scripts is no part of the label.
                let space = segment["kind"] == "space";
                if !space || !composed && segment["text"] != "" {
                    segment["captionLabel"] = true.into();
                }
                // Its colour is that of all the labels.
                if let Some(own) = segment.as_object_mut() {
                    own.shift_remove("color");
                }
                match bold.take() {
                    Some(Value::Bool(true)) if segment["kind"] == "space" => segment["bold"] = true.into(),
                    _ => bold = segment.get("bold").cloned(),
                }
            } else if (label > 0 || matches!(placed.role, LineRole::Cell(..))) && segment["kind"] == "space" {
                // After a label or in a cell, a space has the marks of its passage.
                let mut spans = words.text.iter().flat_map(|t| t.spans.iter());
                let marks = spans.find(|s| s.range.contains(&at)).map(|s| &s.marks);
                if marks.is_some_and(|m| m.bold) {
                    segment["bold"] = true.into();
                }
                if marks.is_some_and(|m| m.italic) {
                    segment["italic"] = true.into();
                }
            }
            at += segment["text"].as_str().map_or(0, |t| t.utf16_len());
        }
        if !composed && let Some(parts) = fields.get_mut("segments").and_then(Value::as_array_mut) {
            let (homes, count) = whole_label(parts);
            if homes.len() > count {
                reorder(fields, &homes);
            }
        }
    }
    out
}

/// A label whose signs come from two faces is one word all the same, but not
/// where its direction turns. Returns where each part went and how many are left.
fn whole_label(parts: &mut Vec<Value>) -> (Vec<usize>, usize) {
    let mut homes = vec![0; parts.len().min(1)];
    parts.dedup_by(|next, first| {
        homes.push(homes.last().map_or(0, |n| n + 1));
        let named = |p: &Value| p["captionLabel"] == true && p["kind"] == "text";
        if !named(first) || !named(next) || first["level"] != next["level"] {
            return false;
        }
        let words = [&*first, &*next].map(|p| p["text"].as_str().unwrap_or_default()).concat();
        let width = first["width"].as_f64().unwrap_or_default() + next["width"].as_f64().unwrap_or_default();
        first["text"] = words.into();
        first["width"] = width.into();
        if let [.., before, last] = &mut homes[..] {
            *last = *before;
        }
        true
    });
    (homes, parts.len())
}

/// The order in which the parts of a line are painted, after some were joined.
fn reorder(line: &mut crate::tree::value::Map, homes: &[usize]) {
    let Some(old) = line.shift_remove("order") else { return };
    let places = old.as_array().into_iter().flatten().filter_map(|n| homes.get(n.as_u64()? as usize).copied());
    let mut order: Vec<usize> = vec![];
    places.for_each(|n| {
        if !order.contains(&n) {
            order.push(n);
        }
    });
    if !order.is_sorted() {
        line.insert("order", order.into());
    }
}

/// The room before an aligned line is no part of it. What goes with its letters
/// keeps its place.
fn aligned(line: &mut crate::tree::value::Map, placed: &PlacedLine, axes: Transform) {
    let room = placed.line.alignment;
    // On a mirrored page a line without room before it can end its cell.
    if room == 0. && !(axes.0[0] < 0. && placed.line.rtl) {
        return;
    }
    let by = if placed.line.writing.vertical() { Point::new(0., room) } else { Point::new(room, 0.) };
    let bounds = axes.bounds(placed.bounds.translate(by));
    let back = line["bbox"]["x"].as_f64().unwrap_or_default() - bounds.x;
    line["bbox"] = rect(bounds);
    for key in ["highlights", "marks", "linkUnderlines"] {
        for item in line.get_mut(key).and_then(Value::as_array_mut).into_iter().flatten() {
            item["x"] = (item["x"].as_f64().unwrap_or_default() + back).into();
        }
    }
}

/// Share the room of a justified line among its spaces. A caption is painted
/// as it is written, unlike a cell or a paragraph.
fn stretch(line: &mut crate::tree::value::Map, measure: f64) {
    let Some(parts) = line.get_mut("segments").and_then(Value::as_array_mut) else { return };
    let (mut words, mut spaces) = (0., 0);
    for part in parts.iter() {
        if part["kind"] == "space" {
            spaces += 1;
        } else {
            words += part["width"].as_f64().unwrap_or_default();
        }
    }
    if spaces == 0 {
        return;
    }
    let width = (measure - words) / f64::from(spaces);
    for part in parts.iter_mut().filter(|p| p["kind"] == "space") {
        part["width"] = width.into();
    }
    line["bbox"]["width"] = measure.into();
}

fn table(sheet: Sheet<'_>, f: &Fragment, t: &Table, spec: &serde_json::Value) -> Option<Value> {
    let styles = sheet.styles(f);
    let axes = sheet.axes;
    let settings = crate::layout::table_settings(styles, spec);
    let body = &styles.settings["bodyText"];
    let style = |header| crate::layout::cell_style(&styles.body, settings, body, header, styles.page.dpi);
    let (plain, head) = (style(false), style(true));
    let mut out = Record::default();
    faces(&mut out, sheet.book, "", &plain);
    faces(&mut out, sheet.book, "header", &head);
    out.set("color", hex(plain.text.color)).set("headerColor", hex(head.text.color));
    out.set("borderColor", hex(t.stroke)).set("borderWidthPx", t.stroke_width);
    for key in ["headerBackground", "bodyBackground", "bodyAlternateBackground"] {
        if settings[format!("{key}Enabled")] == true {
            out.set(key, hex(crate::Color::read(&settings[key], crate::Color::WHITE)));
        }
    }
    // The sides of a table that reads against its page are those of the page.
    let rtl = spec["table"]["direction"].as_str().map_or(styles.body.rtl, |d| d == "rtl");
    let against = !styles.body.writing.vertical() && rtl != styles.page.mirrored_flow;
    let side = |a: Alignment| match (a, against) {
        (Alignment::Right, true) => "left",
        (Alignment::Right, false) => "right",
        (a, true) => match align(a) {
            "left" => "right",
            "center" => "center",
            _ => "left",
        },
        (a, false) => align(a),
    };
    let zebra = settings["bodyAlternateBackgroundEnabled"] == true;
    let rows = spec["table"]["model"]["rows"].as_array();
    let cells = t.cells.iter().map(|c| {
        let mut out = Record::default();
        let source = rows.and_then(|r| r.get(c.row)?.get(c.source_column?)).unwrap_or(&serde_json::Value::Null);
        out.set("row", c.row).set("col", c.column).set("colSpan", c.column_span).set("rowSpan", c.row_span);
        // The text of the book is justified, a cell only when it asks for it.
        let left = c.alignment == Alignment::Justify && source["align"] != "justify";
        out.set("isHeader", c.header).set("align", if left { "left" } else { side(c.alignment) });
        out.set("verticalAlign", source["verticalAlign"].as_str().unwrap_or("top"));
        out.set("rect", rect(axes.bounds(c.bounds)));
        let role = LineRole::Cell(c.row, c.column);
        let words = line::Words::new(c.rich_text.as_deref());
        let style = if c.header { &head } else { &plain };
        let own = f.lines[c.lines.clone()].iter().filter(|l| l.role == role);
        let own = own.map(|l| field(sheet, f, l, &words, style, 0));
        out.set("lines", own.collect::<Vec<_>>());
        out.some("image", c.image.as_deref().map(|i| picture(sheet, i)));
        let fill = &source["background"];
        // Preserve fractional CSS opacity in the exchange tree. For a
        // swatch (or any transformed colour) use the resolved paint key.
        let css = fill["hex"].as_str().filter(|s| !s.starts_with('#') && crate::Color::css(s) == Some(c.fill));
        out.some(
            "background",
            if fill.is_object() {
                Some(css.map_or_else(|| hex(c.fill), str::to_owned))
            } else {
                fill.as_str().map(str::to_owned)
            },
        );
        let body = c.row.checked_sub(t.entire().header_rows).filter(|_| !c.header);
        out.flag("alternate", zebra && body.is_some_and(|n| n % 2 == 1));
        Value::from(out)
    });
    out.set("cells", cells.collect::<Vec<_>>());
    // A vertical table keeps the edges of its own rows and columns.
    let within = |r: Rect| if axes.0[0] == 0. { r } else { axes.bounds(r) };
    let edges = |of: &dyn Fn(Rect) -> [f64; 2], start: f64| {
        let mut edges: Vec<f64> = t.cells.iter().flat_map(|c| of(within(c.bounds))).map(|n| n - start).collect();
        edges.sort_by(f64::total_cmp);
        edges.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        edges
    };
    let whole = within(t.bounds);
    out.set("columnEdges", edges(&|r| [r.x, r.right()], whole.x));
    out.set("rowEdges", edges(&|r| [r.y, r.bottom()], whole.y));
    // They keep their name where the borders are off.
    let named = (settings["borders"] == false).then(|| settings["rules"].as_str().unwrap_or("grid"));
    out.set(
        "rules",
        match &t.rules {
            TableRules::None => named.unwrap_or("none"),
            TableRules::Grid => "grid",
            TableRules::Horizontal => "horizontal",
            TableRules::Outer => "outer",
            TableRules::Booktabs(_) => "booktabs",
        },
    );
    if let TableRules::Booktabs(rules) = &t.rules {
        let at = axes.bounds(t.bounds).origin();
        let stroke = |r: &Rect| {
            let r = axes.bounds(*r).translate(crate::Point { x: -at.x, y: -at.y });
            json!({"x1":r.x,"y1":r.center().y,"x2":r.right(),"y2":r.center().y,"widthPx":r.height})
        };
        out.set("strokes", rules.iter().map(stroke).collect::<Vec<_>>());
    }
    out.some("frameRadii", t.frame.as_ref().map(|f| f.radii.to_vec()));
    Some(out.into())
}

fn picture(sheet: Sheet<'_>, i: &Image) -> Value {
    let mut out = Record::default();
    let spec = sheet.book.document().resource(&i.id).map(|r| r.metadata());
    out.set("resourceId", i.id.as_ref()).set("fileId", i.file.as_deref().unwrap_or_default());
    out.set("kind", if spec.is_some_and(|s| s["kind"] == "bitmap") { "bitmap" } else { "svg" });
    out.some("format", spec.and_then(|s| s["bitmap"]["format"].as_str()));
    out.some("pdfFileId", spec.and_then(|s| s["svg"]["pdfFileId"].as_str()));
    if !i.alt.is_empty() {
        out.set("altText", i.alt.as_ref());
        // A table cell can display a caption as its picture label. Keep
        // the name without inventing an authored alternative for it.
        out.flag("altIsLabel", i.decorative || spec.is_some_and(|s| s["altText"].is_null() || s["decorative"] == true));
    }
    out.some("crop", i.crop.map(rect));
    out.set("rect", rect(sheet.axes.bounds(i.bounds)));
    out.into()
}
