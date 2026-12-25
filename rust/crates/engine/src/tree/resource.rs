//! Figures and tables, with their captions and notes.
use super::{Record, Sheet, block::align, font, hex, line, rect};
use crate::{
    Alignment, ParagraphStyle, Point, Rect, Transform,
    vdt::{Fragment, Image, LineRole, Object, PlacedLine, ReferenceKind, Table, TableRules},
};
use serde_json::{Value, json};

/// A turned object is described upright, from the corner of its own frame.
fn local<'a>(sheet: Sheet<'a>, f: &Fragment) -> Sheet<'a> {
    if f.transform == Transform::IDENTITY {
        return sheet;
    }
    let origin = f.bounds.origin();
    Sheet { axes: Transform::translation(Point::new(-origin.x, -origin.y)), ..sheet }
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
    let spec = own.map(AsRef::as_ref).or_else(|| Some(doc.resource(id)?.metadata()))?;
    let outer = sheet;
    let sheet = local(sheet, f);
    let axes = sheet.axes;
    let whole = axes.bounds(outline);
    let inside = |r: Rect| axes.bounds(r).translate(Point::new(-whole.x, -whole.y));
    let mut out = Record::default();
    out.set("resource", spec.clone());
    let kind = match object {
        Object::Table(_) => "table",
        _ => spec["kind"].as_str().unwrap_or("svg"),
    };
    out.set("kind", kind);
    let target = book.reference_target(id).filter(|t| matches!(t.kind, ReferenceKind::Resource(_)));
    let number = target.map_or("", |t| t.number.as_ref());
    let kinds = spec["typeId"].as_str().and_then(|t| doc.type_for_resource(t));
    out.set("number", number);
    out.set("captionPrefix", kinds.and_then(|k| k["captionPrefix"].as_str()).unwrap_or_default());
    match object {
        Object::Image(image) => {
            out.set("bodyRect", rect(inside(image.bounds)));
            out.some("fileId", image.file.as_deref()).some("bodySource", image.crop.map(rect));
            out.some("format", spec["bitmap"]["format"].as_str()).some("href", spec["href"].as_str());
            let body = &book.styles().body.text;
            out.some("labels", super::label::write(sheet, f, image));
            out.some("score", super::drawing::diagram(image, &body.family, body.color));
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
    if f.transform != Transform::IDENTITY {
        let [_, b, ..] = f.transform.0;
        let origin = outer.axes.apply(f.transform.apply(f.bounds.origin()));
        out.set(
            "rotation",
            json!({"direction":if b < 0. {"ccw"} else {"cw"},"originX":origin.x,"originY":origin.y,
                "width":f.bounds.width,"height":f.bounds.height}),
        );
    }
    legend(&mut out, sheet, f, kinds, number)?;
    Some(out.into())
}

pub(super) fn faces(out: &mut Record, prefix: &str, style: &ParagraphStyle) {
    let t = &style.text;
    let mut face = |key: &str, weight: u16, italic: bool| {
        let key = if prefix.is_empty() {
            format!("{}{}", key[..1].to_lowercase(), &key[1..])
        } else {
            format!("{prefix}{key}")
        };
        out.set(&key, font(&t.family, weight, italic, t.size));
    };
    face("FontString", t.weight, t.italic);
    face("BoldFontString", t.bold_weight, t.italic);
    face("ItalicFontString", t.weight, true);
    face("BoldItalicFontString", t.bold_weight, true);
}

fn legend(out: &mut Record, sheet: Sheet<'_>, f: &Fragment, kind: Option<&Value>, number: &str) -> Option<()> {
    let styles = sheet.book.styles();
    let settings = styles.caption_style(kind).ok()?;
    let inks = |mut s: ParagraphStyle| {
        s.text.bold_color = s.text.color;
        s.text.italic_color = s.text.color;
        s
    };
    let caption = inks(styles.body.overlay(&settings, &styles.page).ok()?);
    let note = inks(crate::layout::note_style(&settings, &styles.body, &styles.page).ok()?);
    faces(out, "caption", &caption);
    faces(out, "note", &note);
    let ink = caption.text.color;
    out.set("captionColor", hex(ink)).set("noteColor", hex(note.text.color));
    out.set("captionLabelColor", hex(crate::Color::read(&settings["labelColor"], ink)));
    out.set("linkColor", hex(styles.body.text.reference_color));
    let label = f.caption.as_deref().map_or(0, |t| label(t, number));
    out.set("captionLines", lines(sheet, f, LineRole::Caption, &caption, label));
    out.set("noteLines", lines(sheet, f, LineRole::ResourceNote, &note, 0));
    out.set("continuesLines", lines(sheet, f, LineRole::Generated, &note, 0));
    if let Some((area, color)) = f.caption_background.as_deref() {
        out.set("captionBar", json!({"rect":rect(sheet.axes.bounds(*area)),"background":hex(*color)}));
    }
    Some(())
}

/// How many characters the name and the number of a caption take.
fn label(text: &crate::markup::Text, number: &str) -> usize {
    let made = |i: usize| text.original_range(i..i + 1).is_none_or(|r| r.is_empty());
    let end = (0..text.units()).take_while(|&i| made(i)).count();
    let head: String = text.value.chars().take(end).collect();
    let Some(at) = head.find(number).map(|at| at + number.len()) else { return 0 };
    let rest = head[at..].find([' ', '\u{2028}']).unwrap_or(head.len() - at);
    let end = at + rest;
    let space = head[end..].starts_with(' ');
    head[..end + usize::from(space)].encode_utf16().count()
}

fn lines(sheet: Sheet<'_>, f: &Fragment, role: LineRole, style: &ParagraphStyle, label: usize) -> Vec<Value> {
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
        for key in ["sourceStart", "sourceEnd", "plainStart", "plainEnd"] {
            fields.remove(key);
        }
        let mut at = placed.line.plain.start;
        let mut bold = None;
        for segment in fields.get_mut("segments").and_then(Value::as_array_mut).into_iter().flatten() {
            if at < label {
                segment["captionLabel"] = true.into();
                match bold.take() {
                    Some(Value::Bool(true)) if segment["kind"] == "space" => segment["bold"] = true.into(),
                    _ => bold = segment.get("bold").cloned(),
                }
            }
            at += segment["text"].as_str().map_or(0, |t| t.encode_utf16().count());
        }
    }
    out
}

fn table(sheet: Sheet<'_>, f: &Fragment, t: &Table, spec: &Value) -> Option<Value> {
    let styles = sheet.book.styles();
    let axes = sheet.axes;
    let settings = crate::layout::table_settings(styles, spec);
    let body = &styles.settings["bodyText"];
    let style = |header| crate::layout::cell_style(&styles.body, settings, body, header, styles.page.dpi);
    let (plain, head) = (style(false), style(true));
    let mut out = Record::default();
    faces(&mut out, "", &plain);
    faces(&mut out, "header", &head);
    out.set("color", hex(plain.text.color)).set("headerColor", hex(head.text.color));
    out.set("borderColor", hex(t.stroke)).set("borderWidthPx", t.stroke_width);
    for key in ["headerBackground", "bodyBackground", "bodyAlternateBackground"] {
        if settings[format!("{key}Enabled")] == true {
            out.set(key, hex(crate::Color::read(&settings[key], crate::Color::WHITE)));
        }
    }
    let zebra = settings["bodyAlternateBackgroundEnabled"] == true;
    let rows = spec["table"]["model"]["rows"].as_array();
    let cells = t.cells.iter().map(|c| {
        let mut out = Record::default();
        let source = rows.and_then(|r| r.get(c.row)?.get(c.source_column?)).unwrap_or(&Value::Null);
        out.set("row", c.row).set("col", c.column).set("colSpan", c.column_span).set("rowSpan", c.row_span);
        out.set("isHeader", c.header)
            .set("align", if c.alignment == Alignment::Justify { "left" } else { align(c.alignment) });
        out.set("verticalAlign", source["verticalAlign"].as_str().unwrap_or("top"));
        out.set("rect", rect(axes.bounds(c.bounds)));
        let role = LineRole::Cell(c.row, c.column);
        let words = line::Words::new(c.rich_text.as_deref());
        let style = if c.header { &head } else { &plain };
        let own = f.lines[c.lines.clone()].iter().filter(|l| l.role == role);
        out.set("lines", own.map(|l| field(sheet, f, l, &words, style, 0)).collect::<Vec<_>>());
        out.some("image", c.image.as_deref().map(|i| picture(sheet, i)));
        out.some("background", source["background"].as_str());
        let body = c.row.checked_sub(t.entire().header_rows).filter(|_| !c.header);
        out.flag("alternate", zebra && body.is_some_and(|n| n % 2 == 1));
        Value::from(out)
    });
    out.set("cells", cells.collect::<Vec<_>>());
    let edges = |of: &dyn Fn(Rect) -> [f64; 2], start: f64| {
        let mut edges: Vec<f64> = t.cells.iter().flat_map(|c| of(c.bounds)).map(|n| n - start).collect();
        edges.sort_by(f64::total_cmp);
        edges.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        edges
    };
    out.set("columnEdges", edges(&|r| [r.x, r.right()], t.bounds.x));
    out.set("rowEdges", edges(&|r| [r.y, r.bottom()], t.bounds.y));
    out.set(
        "rules",
        match &t.rules {
            TableRules::None => "none",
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
    if !i.alt.is_empty() {
        out.set("altText", i.alt.as_ref());
    }
    out.some("crop", i.crop.map(rect));
    out.set("rect", rect(sheet.axes.bounds(i.bounds)));
    out.into()
}
