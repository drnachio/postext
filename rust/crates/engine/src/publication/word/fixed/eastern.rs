//! East Asian setting: readings over their base, short numbers upright in a
//! vertical line, notes in two rows, and the marks that stand beside the
//! characters, each in a small box at its place.
use super::{PageWriter, Result, Shape, fit, runs::Face, sheet_rect, text::paragraph, twips};
use crate::{
    Diagnostic, FontFace, GlyphRun, PlacedLine, Rect, Transform,
    paragraph::{Reading, RubyPosition},
    xml::Xml,
};
use std::fmt::Write;

/// Characters one em wide: ideographs, kana, hangul, bopomofo, full forms.
fn wide(c: char) -> bool {
    matches!(c as u32, 0x1100..=0x115f | 0x2e80..=0x303e | 0x3041..=0x4dbf | 0x4e00..=0x9fff | 0xa960..=0xa97f
        | 0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xfe30..=0xfe4f | 0xff00..=0xff60 | 0xffe0..=0xffe6 | 0x20000..=0x3fffd)
}

/// Width of a reading as Word sets it, in ems.
fn ems(text: &str) -> f64 {
    let one = |c: char| match c {
        _ if fit::ignorable(c) || super::fit::mark(c) => 0.,
        _ if c.is_whitespace() => 0.25,
        _ if wide(c) => 1.,
        _ => 0.5,
    };
    text.chars().map(one).sum()
}

/// A part of the two rows of a note, or of an upright group.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Layout {
    Upright,
    Rows,
}

impl PageWriter<'_, '_> {
    fn note(&mut self, code: &'static str, message: &str) {
        let known = &mut self.writer.warnings;
        if !known.iter().any(|d| d.code == code) {
            known.push(Diagnostic::warning(code, message));
        }
    }

    /// The tag of an East Asian layout. Word joins runs with the same number.
    pub(super) fn layout_tag(&mut self, layout: Layout, next: bool) -> String {
        self.writer.eastern += usize::from(next);
        let id = self.writer.eastern;
        match layout {
            Layout::Upright => format!(r#"<w:eastAsianLayout w:id="{id}" w:vert="1" w:vertCompress="1"/>"#),
            Layout::Rows => format!(r#"<w:eastAsianLayout w:id="{id}" w:combine="1"/>"#),
        }
    }

    /// A base with its reading, on a line that runs across.
    pub(super) fn ruby(
        &mut self,
        xml: &mut String,
        placed: &PlacedLine,
        reading: &Reading,
        base: (&str, &str, f64),
    ) -> Result<()> {
        let (words, props, size) = base;
        let Some(first) = reading.runs.first() else { return Ok(()) };
        let Some(own) = first.line.runs.first() else { return Ok(()) };
        match reading.position {
            RubyPosition::Under => {
                self.note("docx.ruby-under", "a reading under its base is set over it, Word has no other place for it")
            }
            RubyPosition::Right => {
                self.note("docx.ruby-right", "a reading beside the characters is set over them, as Word does")
            }
            RubyPosition::Over => (),
        }
        let (half, scale) = fit::size(own.size, self.dpi);
        // Word widens a base to its reading, so a longer one is set smaller,
        // and the readings of one word all have the size of the smallest.
        let word = placed.line.readings().iter().filter(|r| r.jukugo && r.id == reading.id || r.span == reading.span);
        let full = |r: &Reading| ems(&r.text) * half as f64 * self.dpi / 144. * scale as f64 / 100.;
        let sizes = word.filter(|r| r.width > 0. && full(r) > r.width + 0.01);
        let small = sizes.map(|r| ((half as f64 * r.width / full(r)).floor() as i64).max(2)).min();
        if small.is_some() {
            self.note(
                "docx.ruby-overhang",
                "a reading longer than its base is set smaller, Word does not let it hang over",
            );
        }
        let set = small.unwrap_or(half);
        let (mut rt, ..) = self.properties(Face::plain(own, own.size))?;
        if small.is_some() {
            rt = rt.replace(&super::super::styles::size(half), &super::super::styles::size(set));
        }
        let align = if reading.group { "distributeSpace" } else { "center" };
        let (raise, _) = fit::size(first.dy.abs(), self.dpi);
        let (whole, _) = fit::size(size, self.dpi);
        let lang = match &*self.writer.meta.language {
            "" => "ja-JP",
            lang => lang,
        };
        write!(
            xml,
            concat!(
                r#"<w:r><w:rPr>{0}</w:rPr><w:ruby><w:rubyPr><w:rubyAlign w:val="{1}"/><w:hps w:val="{2}"/>"#,
                r#"<w:hpsRaise w:val="{3}"/><w:hpsBaseText w:val="{4}"/><w:lid w:val="{5}"/></w:rubyPr>"#,
                r#"<w:rt><w:r><w:rPr>{6}</w:rPr><w:t xml:space="preserve">{7}</w:t></w:r></w:rt>"#,
                r#"<w:rubyBase><w:r><w:rPr>{0}</w:rPr><w:t xml:space="preserve">{8}</w:t></w:r></w:rubyBase></w:ruby></w:r>"#
            ),
            props,
            align,
            set,
            raise,
            whole,
            Xml(lang),
            rt,
            Xml(&reading.text),
            Xml(words)
        )?;
        Ok(())
    }

    /// The marks beside the characters. Those of a vertical line hold its
    /// readings too: a renderer moves the base of a reading off the column.
    pub(super) fn beside(&mut self, lines: &[PlacedLine], size: f64, axes: Transform) -> Result<()> {
        for placed in lines {
            let vertical = placed.line.writing.vertical();
            let readings = placed.line.readings().iter().filter(|_| vertical);
            let marks = placed.line.kunten().iter();
            for reading in readings.chain(marks.clone().map(|k| &k.marks)) {
                for part in reading.runs.iter() {
                    let mut at = reading.start + part.dx;
                    for run in part.line.runs.iter().filter(|r| !r.text.is_empty()) {
                        let text = part.line.run_text(run).unwrap_or_default();
                        self.mark(placed, run, text, (at, part.dy, size), axes)?;
                        at += run.advance;
                    }
                }
            }
            for rule in marks.filter_map(|k| k.rule.as_ref()) {
                let dy = -FontFace::DEFAULT_CENTRAL_BASELINE * size - rule.thickness / 2.;
                let r = place(placed, Rect::new(rule.start, dy, rule.length, rule.thickness), size);
                self.block(r, rule.color, axes)?;
            }
        }
        Ok(())
    }

    fn mark(
        &mut self,
        placed: &PlacedLine,
        run: &GlyphRun,
        text: &str,
        (at, dy, size): (f64, f64, f64),
        axes: Transform,
    ) -> Result<()> {
        let vertical = placed.line.writing.vertical();
        let count = text.chars().filter(|c| !fit::mark(*c)).count().max(1);
        let over = if vertical { 0.6 } else { 0.88 };
        let r = Rect::new(at, dy - over * run.size, run.size * count as f64, 1.2 * run.size);
        let pitch = twips(1.2 * run.size, self.dpi).max(20);
        let (props, ..) = self.properties(Face::plain(run, run.size))?;
        let mut xml = paragraph("Label", pitch, false, "left", [0; 3], 0, "")?;
        super::super::inline::text_run(&mut xml, text, &props)?;
        xml.push_str("</w:p>");
        let (r, turn) = sheet_rect(place(placed, r, size), axes);
        self.shape(r, turn, Shape::Text { role: "mark", xml: &xml, vertical })
    }
}

/// A box told from the start of the line and its baseline, on the page. A
/// vertical line runs down it, and what is over the line is on its right.
fn place(placed: &PlacedLine, r: Rect, size: f64) -> Rect {
    let origin = placed.origin();
    if placed.line.writing.vertical() {
        let baseline = placed.line.height / 2. + FontFace::DEFAULT_CENTRAL_BASELINE * size;
        let right = placed.bounds.right() - baseline - r.y;
        Rect::new(right - r.height, origin.y + r.x, r.height, r.width)
    } else {
        Rect::new(origin.x + r.x, placed.baseline() + r.y, r.width, r.height)
    }
}
