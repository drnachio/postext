//! The bands and the lines that go with the letters, from the start of the
//! line and from its baseline.
use super::{Record, Sheet, hex};
use crate::tree::value::Value;
use crate::{
    Color, Line, LineMark,
    LineMarkKind::HighlightLine,
    Rect, Snapshot,
    markup::Text,
    paragraph::decor::{LineForm, STYLED},
    style::annotations::MARK,
    vdt::PlacedLine,
};

/// The axes in which the drawings of a line are written.
struct Frame<'a> {
    sheet: Sheet<'a>,
    placed: &'a PlacedLine,
    /// Where the line starts in the flow.
    start: f64,
}

impl<'a> Frame<'a> {
    fn new(sheet: Sheet<'a>, placed: &'a PlacedLine) -> Self {
        let own = placed.exchange_bounds(sheet.axes);
        Self { sheet, placed, start: own.x }
    }

    fn mirrored(&self) -> bool {
        self.sheet.axes.0[0] < 0.
    }

    /// A box of the line. Its height grows away from the letters' tops, also
    /// down a vertical page.
    fn local(&self, b: Rect) -> Rect {
        let line: &Line = &self.placed.line;
        let along = self.sheet.axes.bounds(b.translate(self.placed.origin()));
        let (y, height) = if line.writing.vertical() {
            (line.baseline - line.alphabetic_offset - b.right(), b.width)
        } else {
            (b.y - line.baseline, b.height)
        };
        Rect::new(along.x - self.start, y, along.width, height)
    }
}

fn underlined(book: &Snapshot) -> bool {
    let line = book.styles().settings["links"]["style"]["underline"].as_str();
    matches!(line, Some("solid" | "dotted" | "dashed"))
}

pub(super) fn write(out: &mut Record, sheet: Sheet<'_>, placed: &PlacedLine, text: Option<&Text>, ink: Color) {
    let line = &placed.line;
    let (bands, marks) = (line.highlights(), line.marks());
    // 1.x writes them only when the links of the book have a line of their own.
    let links = if underlined(sheet.book) { line.link_underlines() } else { vec![] };
    // The rules over emphasised words, after those that join characters in kanbun.
    let kunten = line.kunten().iter().filter(|k| k.rule.is_some()).count();
    let over: Vec<_> = line.overlines().skip(kunten).collect();
    if bands.is_empty() && marks.is_empty() && links.is_empty() && over.is_empty() {
        return;
    }
    let frame = Frame::new(sheet, placed);
    if !bands.is_empty() {
        let mut list: Vec<_> = bands.iter().map(|m| band(&frame, m, text)).collect();
        // They follow the line from its start.
        if frame.mirrored() {
            list.reverse();
        }
        out.set("highlights", list);
    }
    if !marks.is_empty() || !over.is_empty() {
        let mut list = vec![];
        for kind in marks.chunk_by(|a, b| a.kind == b.kind) {
            let at = list.len();
            list.extend(kind.iter().map(|m| mark(&frame, m, ink)));
            if frame.mirrored() {
                list[at..].reverse();
            }
        }
        let at = list.len();
        list.extend(over.iter().map(|rule| {
            let b = frame.local(rule.bounds(line));
            let mut out = Record::default();
            out.set("kind", "line").set("x", b.x).set("y", b.center().y).set("length", b.width);
            out.set("thickness", rule.thickness);
            out.some("color", (rule.color != ink).then(|| hex(rule.color)));
            Value::from(out)
        }));
        if frame.mirrored() {
            list[at..].reverse();
        }
        out.set("marks", list);
    }
    if !links.is_empty() {
        let link = |u: &crate::LinkUnderline| {
            let b = frame.local(Rect::new(u.start, u.y, u.length, 0.));
            let mut out = Record::default();
            out.set("x", b.x).set("y", b.y).set("length", b.width).set("thickness", u.thickness);
            Value::from(out)
        };
        out.set("linkUnderlines", links.iter().map(link).collect::<Vec<_>>());
    }
}

fn band(frame: &Frame<'_>, m: &LineMark, text: Option<&Text>) -> Value {
    let b = frame.local(m.bounds);
    let mut out = Record::default();
    out.set("x", b.x).set("y", b.y).set("width", b.width).set("height", b.height);
    out.set("color", hex(Color { a: 255, ..m.color }));
    let LineForm::Band { mark, corners: [mut left, mut right], rough } = m.form else { return out.into() };
    if frame.mirrored() {
        std::mem::swap(&mut left, &mut right);
    }
    out.set("radiusLeft", left).set("radiusRight", right);
    if m.color.a < 255 {
        out.set("opacity", (f64::from(m.color.a) / 2.55).round() / 100.);
    }
    if rough > 0. {
        let seed = i64::from(place(text, mark)) * 7919 + (frame.start + b.x).round() as i64;
        out.set("rough", rough).set("seed", seed as u32);
    }
    out.into()
}

/// The place of a marked passage among those of its text. Those of the named
/// styles are counted on their own.
fn place(text: Option<&Text>, mark: u32) -> u32 {
    if let Some(first) = mark.checked_sub(STYLED) {
        let spans = text.map_or(&[][..], |t| &t.spans[..t.spans.len().min(first as usize + 1)]);
        let runs = spans.chunk_by(|a, b| a.marks.character == b.marks.character);
        return STYLED + runs.filter(|r| r[0].marks.character.is_some()).count() as u32;
    }
    let mut last = None;
    let mut n = 0;
    for own in text.iter().flat_map(|t| t.spans.iter()).filter_map(|s| s.attrs.get(MARK)?.parse::<u32>().ok()) {
        if own == mark {
            return n + u32::from(last.is_some());
        }
        if last.is_some_and(|l| l != own) {
            n += 1;
        }
        last = Some(own);
    }
    mark
}

fn mark(frame: &Frame<'_>, m: &LineMark, ink: Color) -> Value {
    let b = frame.local(m.bounds);
    let mut out = Record::default();
    out.set("x", b.x).set("y", b.center().y);
    let pen = m.stroke.unwrap_or(b.height);
    let kind = match m.form {
        LineForm::Bar | LineForm::Band { .. } => {
            out.set("thickness", pen);
            "line"
        }
        LineForm::Double { gap, thickness } => {
            out.set("gap", gap).set("thickness", thickness);
            "double"
        }
        LineForm::Dotted { size, gap } => {
            out.set("size", size).set("gap", gap).set("thickness", size);
            "dotted"
        }
        LineForm::Dashed { thickness } => {
            out.set("size", thickness * 3.).set("gap", thickness * 2.).set("thickness", thickness);
            "dashed"
        }
        LineForm::Wave { height, period } => {
            out.set("thickness", pen).set("amplitude", height).set("wavelength", period);
            "wavy"
        }
        LineForm::Dot { shape, open, size, pen } => {
            out.set("x", b.center().x).set("size", size).set("thickness", pen).flag("open", open);
            shape.name()
        }
    };
    out.set("kind", kind);
    if !matches!(m.form, LineForm::Dot { .. }) {
        out.set("length", b.width);
    }
    out.flag("markLine", m.kind == HighlightLine).flag("underLink", m.linked);
    // Without one it has the colour of the text.
    out.some("color", (m.color != ink).then(|| hex(m.color)));
    out.into()
}
