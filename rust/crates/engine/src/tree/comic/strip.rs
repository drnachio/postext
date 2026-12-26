//! Comic strips in the text: their caption, their room in the column and the
//! box of what crosses the page.
use crate::tree::value::{Value, json};
use crate::{
    BlockKind, Rect, Snapshot,
    comics::StripPosition,
    tree::{Record, Sheet, block, hex, rect, resource, styled},
    vdt::{Comic, Fragment, LineRole},
};

/// The first number of the boxes around what crosses the columns.
const SPANS: usize = 2_000_000_000;

/// Whether what a block sets in its own place crosses the columns of the
/// page. 1.x puts it in a box of its own.
pub(in crate::tree) fn spans(book: &Snapshot, f: &Fragment) -> bool {
    let own = |id: &str| {
        let doc = book.document();
        let place = doc.resource(id).map(|r| r.placement_in(doc));
        place.is_some_and(|p| p.inline() && p.get("span") == "page")
    };
    let strip = || book.chapter(f.block.chapter)?.comic(f.block.index)?.strip();
    f.object.is_some()
        && !f.floating
        && f.parent.is_none()
        && match book.block(f.block).map(|b| &b.kind) {
            Some(BlockKind::Resource(id)) => own(id),
            Some(BlockKind::Directive(_)) => strip().is_some_and(|s| s.page && s.position == StripPosition::Here),
            _ => false,
        }
}

/// The box around a block that crosses the columns, which gets its number.
pub(in crate::tree) fn spanned(inner: &mut Value, id: String, n: usize) -> Value {
    let number = SPANS + n;
    let mut out = Record::default();
    out.set("id", id).set("type", "callout").set("bbox", inner["bbox"].clone()).set("lines", json!([]));
    for key in ["pageIndex", "columnIndex", "sourceStart", "sourceEnd"] {
        out.some(key, inner.get(key).cloned());
    }
    out.set("containerId", number);
    out.some("contentIndex", inner["contentIndex"].as_u64().map(|n| n.saturating_sub(1)));
    out.set("callout", json!({"styleId":"__postext-span-embed"}));
    out.set("designOverlay", json!({"bbox":&inner["bbox"],"blocks":[]}));
    inner["containerId"] = number.into();
    if inner.get("comic").is_none() {
        inner["sourceMap"] = json!([]);
        inner["plainPrefixLen"] = 0.into();
    }
    out.into()
}

/// The comic of a strip, and its lines: the room of the art, unless it
/// floats, and those of its caption.
pub(in crate::tree) fn caption(
    out: &mut Record,
    sheet: Sheet<'_>,
    f: &Fragment,
    comic: &Comic,
    outer: Rect,
    floats: bool,
) {
    let Some(strip) = comic.strip() else { return };
    let mut lines = legend(out, sheet, f, comic).unwrap_or_default();
    let above = strip.caption_above;
    if !lines.is_empty() {
        let mut own = Record::default();
        own.set("firstLine", usize::from(!floats && !above)).set("lineCount", lines.len());
        own.set("position", if above { "above" } else { "below" });
        if let Some(label) = &strip.label {
            own.set("typeId", label.kind.as_ref()).set("number", label.number.as_ref());
            own.some("id", label.id.as_deref());
        }
        let bar = strip.background.as_deref();
        own.some("bar", bar.map(|(area, color)| json!({"rect":rect(*area),"background":hex(*color)})));
        out.set("stripCaption", own);
    }
    if !floats {
        let block = sheet.place(f.transform.bounds(outer));
        let room = strip.slot.translate(block.origin());
        let line =
            json!({"text":"","bbox":rect(room),"baseline":room.y,"hyphenated":false,"segments":[],"isLastLine":true});
        lines.insert(if above { lines.len() } else { 0 }, line);
    }
    out.set("lines", lines).some("comic", super::write(sheet, f, comic));
}

/// The lines of the caption, each part with its font and its colour, and the
/// faces that the block takes from it.
fn legend(out: &mut Record, sheet: Sheet<'_>, f: &Fragment, comic: &Comic) -> Option<Vec<Value>> {
    if !f.lines.iter().any(|l| l.role == LineRole::Caption) {
        return None;
    }
    let label = comic.strip()?.label.as_ref();
    let kind = label.and_then(|l| sheet.book.document().type_for_resource(&l.kind));
    let (style, label_ink) = resource::caption(sheet, f, kind)?;
    let settings = sheet.styles(f).caption_style(kind).ok()?;
    let separator = settings["labelSeparator"].as_str().unwrap_or(". ").to_owned();
    let named = label.zip(f.caption.as_deref()).map_or(0, |(l, text)| resource::label(text, &l.number, &separator));
    let mut lines = resource::lines(sheet, f, LineRole::Caption, &style, named);
    let t = &style.text;
    let face = |bold: bool, italic: bool| {
        styled(sheet.book, t, if bold { t.bold_weight } else { t.weight }, italic || t.italic, t.size)
    };
    let (ink, label_ink) = (hex(t.color), hex(label_ink));
    for line in &mut lines {
        for part in line["segments"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
            let on = |key: &str| part.get(key).is_some_and(|v| v == true);
            let (font, named) = (face(on("bold"), on("italic")), on("captionLabel"));
            if part.get("kind").is_some_and(|k| k == "text" || k == "space") {
                part.missing("fontString", || font.into());
            }
            if !part.contains_key("refResourceId") {
                part.missing("color", || if named { label_ink.as_str() } else { ink.as_str() }.into());
            }
        }
    }
    resource::faces(out, sheet.book, "", &style);
    out.set("color", ink).set("textAlign", block::align(style.align));
    out.set("refColor", hex(sheet.styles(f).body.text.reference_color));
    Some(lines)
}
