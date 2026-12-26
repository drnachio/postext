//! Balloons, captions, notes and sounds: their outlines and their words.
use super::point;
use crate::tree::value::{Map, Value, json};
use crate::{
    Point, Snapshot,
    comics::{
        PanelBox, Role,
        lettering::{
            CjkRegion, LetterBlock, LetterFace, LetterLine, LetterRun, Orientation, panel::BalloonShape, path_data,
            sheet::PlacedBalloon,
        },
    },
    tree::{Record, font, rect},
};

/// A balloon on its page. `start` is where the comic starts in the chapter.
pub(super) fn balloon(book: &Snapshot, placed: PlacedBalloon<'_>, start: usize, panel: Option<&PanelBox>) -> Value {
    let (b, by) = (placed.balloon, placed.offset);
    let from = start + placed.panel.base();
    let span = (from + b.source.start, from + b.source.end);
    let mut out = Record::default();
    out.set("id", b.id.as_ref()).set("panelIndex", placed.panel.index()).set("order", b.order);
    out.set(
        "kind",
        match b.role {
            Role::Speech => "balloon",
            Role::Caption => "caption",
            Role::Sound => "sfx",
            Role::Note => "note",
        },
    );
    out.set("style", b.style.id.as_ref()).some("speaker", b.speaker.as_deref());
    out.set("sourceStart", span.0).set("sourceEnd", span.1).set("group", b.group);
    if let Some(s) = &b.shape {
        let mut shape = outline(s, by);
        shape.set("fill", b.style.fill.as_ref()).set("stroke", b.style.stroke.as_ref());
        shape.set("strokeWidth", b.style.stroke_width);
        out.set("shape", shape);
    }
    let mut words = block(book, &b.text.block, by);
    words.set("sourceStart", span.0).set("sourceEnd", span.1);
    if let Some(printed) = &b.printed {
        words.set("sourceText", printed.text.as_str());
        words.set("sourceMap", printed.offsets.iter().map(|n| from + n).collect::<Vec<_>>());
    }
    let mut text = vec![Value::from(words)];
    text.extend(b.text.readings.iter().map(|r| {
        let mut out = block(book, &r.block, by);
        out.set("artifact", true);
        out.into()
    }));
    out.set("text", text).set("bbox", rect(b.bounds.translate(by)));
    out.some("tailTip", b.tail_tip.map(|p| point(p + by)));
    out.some("rotate", (b.rotate != 0.).then_some(b.rotate)).some("skew", (b.skew != 0.).then_some(b.skew));
    let halo = b.style.outline.halo;
    if halo != 0. {
        out.set("halo", json!({"width":halo,"color":b.style.halo_color.as_deref().unwrap_or("#ffffff")}));
    }
    out.some("elementId", panel.map(|p| p.balloon_id(b.order)));
    out.into()
}

fn outline(shape: &BalloonShape, by: Point) -> Record {
    let mut out = Record::default();
    let path = path_data(&shape.path);
    out.set("d", if by == Point::ZERO { path } else { moved(&path, by) });
    out.some("dash", shape.dash.as_deref().map(|d| d.to_vec()));
    out.some("double", shape.double_gap.map(|gap| json!({"gap":gap})));
    out
}

/// The path of a balloon on the second page of a spread. 1.x moves the path
/// that it wrote for both pages, with its rounded numbers.
fn moved(path: &str, by: Point) -> String {
    let mut out = String::with_capacity(path.len() + path.len() / 2);
    let mut rest = path;
    let mut across = true;
    while let Some(first) = rest.chars().next() {
        let mut end = first.len_utf8();
        if first == ' ' {
            rest = &rest[end..];
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        if first.is_ascii_alphabetic() {
            out.push(first);
            across = true;
        } else {
            end = rest.find(|c: char| c == ' ' || c.is_ascii_alphabetic()).unwrap_or(rest.len());
            let n = rest[..end].parse::<f64>().unwrap_or_default() + if across { by.x } else { by.y };
            let n = (n * 1000. + 0.5).floor() / 1000.;
            out += &(if n == 0. { 0. } else { n }).to_string();
            across = !across;
        }
        rest = &rest[end..];
    }
    out
}

fn face(book: &Snapshot, family: &str, f: &LetterFace) -> String {
    font(book, family, f.weight, f.italic, f.size)
}

fn block(book: &Snapshot, b: &LetterBlock, by: Point) -> Record {
    let mut out = Record::default();
    out.set("kind", "text").set("bbox", rect(b.bounds.translate(by)));
    out.set("fontString", face(book, &b.family, &b.face)).set("color", b.color.as_ref());
    out.some("letterSpacingPx", (b.tracking != 0.).then_some(b.tracking));
    // Those of a vertical text are counted from its own box.
    let down = if b.vertical.is_some() { 0. } else { by.y };
    out.set("lines", b.lines.iter().map(|l| line(book, b, l, down)).collect::<Vec<_>>()).set("clip", false);
    out.some("direction", b.rtl.then_some("rtl"));
    if let Some(region) = b.vertical {
        let region = match region {
            CjkRegion::Mainland => "mainland",
            CjkRegion::Taiwan => "taiwan",
            CjkRegion::HongKong => "hongkong",
            CjkRegion::Japan => "japan",
        };
        let centres: Map = [(b.family.to_string(), Value::from(b.central))].into_iter().collect();
        out.set("vertical", json!({"region":region,"uprightDigits":b.upright_digits,"centralBaselines":centres}));
    }
    out
}

fn line(book: &Snapshot, b: &LetterBlock, l: &LetterLine, down: f64) -> Value {
    let mut out = Record::default();
    out.set("text", l.text.as_ref()).set("xOffset", l.offset).set("baselineY", l.baseline + down);
    out.set("width", l.width);
    if l.explicit {
        out.set("runs", l.runs.iter().map(|r| run(book, b, l, r)).collect::<Vec<_>>());
    }
    if !l.order.is_empty() {
        out.set("order", l.order.to_vec());
    }
    out.into()
}

fn run(book: &Snapshot, b: &LetterBlock, l: &LetterLine, r: &LetterRun) -> Value {
    let mut out = Record::default();
    out.set("text", &l.text[r.bytes.clone()]).set("fontString", face(book, &b.family, &r.face)).set("width", r.width);
    out.some("baselineShift", (r.shift != 0.).then_some(r.shift)).flag("stacked", r.stacked);
    match r.orientation {
        Some(Orientation::Combined(_)) => out.set("tcy", true),
        Some(Orientation::Upright) => out.set("orientation", "upright"),
        Some(Orientation::Sideways) => out.set("orientation", "sideways"),
        None => &mut out,
    };
    out.flag("rtl", r.level % 2 == 1).some("inkOffset", r.inset).some("inkScale", r.scale);
    out.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moved_path_keeps_its_rounded_numbers() {
        let by = Point::new(-100.12345, 0.);
        assert_eq!(moved("M1.25 2C3 4 5 6 100.12 8Z", by), "M -98.873 2 C -97.123 4 -95.123 6 -0.003 8 Z");
    }
}
