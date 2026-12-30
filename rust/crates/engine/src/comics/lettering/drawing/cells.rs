//! Expand a resolved text run into drawing requests, using the
//! paragraph composer's vertical cells and punctuation forms.
use super::super::{CjkRegion, Orientation};
use super::{LetterFace, Point, Result, Span, Transform, Typesetter};
use crate::FontId;
use crate::paragraph::{
    orientation::{Mark, mark, narrow_pair},
    vertical::Cells,
};
use crate::utf16::Utf16 as _;
use postext_measure::{
    FontSpec,
    cjk::classes::{CjkClass, char_class_mapped, is_cjk_code_point},
};
use postext_shaping::Direction;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

pub(super) struct Piece {
    pub bytes: Range<usize>,
    pub offset: usize,
    pub substitute: Option<String>,
    pub transform: Transform,
    pub tracking: f64,
    pub combined: bool,
    /// The file of the face that has its characters.
    pub font: FontId,
}

#[derive(Default)]
pub(super) struct Plan {
    pub pieces: Vec<Piece>,
    cells: Cells,
    clusters: Vec<u32>,
    bytes: Vec<usize>,
    units: Vec<u16>,
    measured: Vec<u16>,
}

fn translate(x: f64, y: f64) -> Transform {
    Transform::translation(Point::new(x, y))
}
fn trimmable(c: char) -> bool {
    use CjkClass::*;
    c as u32 >= 0xab
        && matches!(char_class_mapped(c as u32), Some(Opening | Closing | Pause | Stop | Interpunct | IdeoSpace))
}

struct Context<'a> {
    worker: &'a mut Typesetter,
    font: FontSpec<'a>,
    files: &'a [FontId],
    span: Span<'a>,
    text: &'a str,
    scratch: &'a mut Vec<u16>,
    pieces: &'a mut Vec<Piece>,
    x: f64,
}
impl Context<'_> {
    fn file(&self, text: &str) -> usize {
        self.font.cluster_face(&self.worker.registry, text.chars().map(u32::from))
    }

    fn measure(&mut self, text: &str, ink: bool) -> (f64, Option<f64>) {
        self.scratch.clear();
        self.scratch.extend(text.encode_utf16());
        let w = &mut *self.worker;
        let s = &self.scratch[..];
        let f = &self.font;
        if let Some(m) = w.words.measure(&mut w.registry, f, s, false, ink) {
            let centre = (ink && m.has_ink && m.ascent + m.descent > 0.).then_some((m.ascent - m.descent) / 2.);
            return (m.advance, centre);
        }
        let face = f.stack()[f.cluster_face(&w.registry, text.chars().map(u32::from))];
        let m = w.registry.measure_utf16(
            face.font_id,
            s,
            0,
            s.len(),
            Direction::LeftToRight,
            None,
            f.lang_id,
            face.feat_id,
            0.,
            0.,
            None,
            ink,
        );
        let unit = f.px / f64::from(face.upem);
        let centre = (ink && m.ink_top > m.ink_bottom).then_some((m.ink_top * unit + m.ink_bottom * unit) / 2.);
        (m.advance * f.px / f64::from(face.upem), centre)
    }

    /// The stretches of a text that are in one file each.
    fn flat(&mut self, bytes: Range<usize>, offset: usize, more: bool) {
        let mut parts: Vec<(Range<usize>, usize)> = vec![];
        if self.files.len() > 1 {
            for (i, g) in self.text[bytes.clone()].grapheme_indices(true) {
                let (at, file) = (bytes.start + i, self.file(g));
                match parts.last_mut() {
                    Some((range, last)) if *last == file => range.end = at + g.len(),
                    _ => parts.push((at..at + g.len(), file)),
                }
            }
        }
        if parts.len() < 2 {
            let file = parts.first().map_or(0, |p| p.1);
            return self.stretch(bytes, offset, file, more);
        }
        // They stand from left to right, so those of the other direction
        // come from the last to the first.
        if self.span.run.level & 1 != 0 {
            parts.reverse();
        }
        let last = parts.len() - 1;
        for (n, (range, file)) in parts.into_iter().enumerate() {
            let before = self.text[bytes.start..range.start].utf16_len();
            self.stretch(range, offset + before, file, more || n < last);
        }
    }

    fn stretch(&mut self, bytes: Range<usize>, offset: usize, file: usize, more: bool) {
        let s = &self.text[bytes.clone()];
        let tracking = self.span.block.value.tracking;
        let transform = translate(self.x, self.span.origin.y).then(self.span.transform);
        let font = self.files[file];
        self.pieces.push(Piece { bytes, offset, substitute: None, transform, tracking, combined: false, font });
        if more {
            // The text submitted to the painter can still be one shaping
            // request. Its neighbour starts at the measured run boundary,
            // which follows the word and CJK splits used by the line solver.
            self.scratch.clear();
            self.scratch.extend(s.encode_utf16());
            let rtl = self.files.len() > 1 && self.span.run.level & 1 != 0;
            let width = super::super::setting::run_width(self.worker, &self.font, self.scratch, rtl, &[]);
            self.x += width + if tracking == 0. { 0. } else { tracking * s.graphemes(true).count() as f64 };
        }
    }

    fn horizontal(&mut self) {
        let text = self.text;
        let mut from = 0;
        let mut offset = 0;
        if text.chars().any(|c| is_cjk_code_point(c as u32, self.span.block.value.enclosed)) {
            let mut last = false;
            let mut pos = 0;
            for (byte, c) in text.char_indices() {
                let current = trimmable(c);
                if current && last {
                    self.flat(from..byte, offset, true);
                    from = byte;
                    offset = pos;
                }
                last = current;
                pos += c.len_utf16();
            }
        }
        self.flat(from..text.len(), offset, false)
    }

    fn cell(&mut self, bytes: Range<usize>, offset: usize, ems: f64, combined: bool, region: CjkRegion, forced: bool) {
        let text = &self.text[bytes.clone()];
        let Some(first) = text.chars().next() else { return };
        let em = self.font.px;
        let cell = em * ems;
        let central = self.span.block.value.central * em;
        let axis = self.span.origin.y - central;
        let mut matrix = translate(self.x + cell / 2., axis).then(self.span.transform);
        let form = if combined || forced { None } else { mark(first, region) };
        let substitute = match form {
            Some(Mark::Bracket(_, c)) if c != first => Some(c.to_string()),
            _ if combined && region == CjkRegion::Japan => narrow_pair(text).map(str::to_owned),
            _ => None,
        };
        let turned = matches!(form, Some(Mark::Turn { .. }));
        let (w, centre) = self.measure(substitute.as_deref().unwrap_or(text), turned);
        if turned || matches!(form, Some(Mark::Bracket(_, _))) {
            if matches!(form, Some(Mark::Turn { stretch: true })) && w > 0. && w < cell {
                matrix = Transform::scale(cell / w, 1.).then(matrix);
            }
            matrix = translate(-w / 2., centre.unwrap_or(central)).then(matrix);
        } else {
            matrix = Transform([0., -1., 1., 0., 0., 0.]).then(matrix);
            if combined && w > em {
                matrix = Transform::scale(em / w, 1.).then(matrix)
            }
            let (dx, dy) = if let Some(Mark::Offset(x, y)) = form { (x * em, y * em) } else { (0., 0.) };
            matrix = translate(-w / 2. + dx, central + dy).then(matrix);
        }
        let font = self.files[self.file(substitute.as_deref().unwrap_or(text))];
        self.pieces.push(Piece { bytes, offset, substitute, transform: matrix, tracking: 0., combined, font });
        self.x += cell + self.span.block.value.tracking;
    }
}

impl Plan {
    pub(super) fn parts(&mut self, worker: &mut Typesetter, span: Span<'_>) -> Result<()> {
        self.pieces.clear();
        let value = span.block.value;
        let LetterFace { id, size, weight, italic } = span.run.face;
        let files = worker.fonts.siblings(id, weight, italic, size);
        let slots = files.iter().map(|&id| worker.slot(id)).collect::<Result<Vec<_>>>()?;
        let language = value.language.as_deref().map_or(0, |s| worker.registry.intern_language(s));
        let font = FontSpec::borrowed(&slots, size, language);
        let text = span.text();
        let mut c = Context {
            worker,
            font,
            files: &files,
            span,
            text,
            scratch: &mut self.measured,
            pieces: &mut self.pieces,
            x: span.origin.x,
        };
        let Some(region) = value.vertical else {
            c.horizontal();
            return Ok(());
        };
        if text.is_empty() {
            return Ok(());
        }
        match span.run.orientation {
            _ if span.run.scale.is_some() => c.flat(0..text.len(), 0, false),
            Some(Orientation::Sideways) => c.flat(0..text.len(), 0, false),
            Some(Orientation::Combined(_)) => c.cell(0..text.len(), 0, 1., true, region, true),
            Some(Orientation::Upright) => {
                let mut offset = 0;
                for (i, g) in text.grapheme_indices(true) {
                    c.cell(i..i + g.len(), offset, 1., false, region, true);
                    offset += g.utf16_len();
                }
            }
            None => {
                self.units.clear();
                self.bytes.clear();
                self.clusters.clear();
                for (i, g) in text.grapheme_indices(true) {
                    self.units.extend(g.encode_utf16());
                    self.bytes.resize(self.units.len(), i);
                    self.clusters.push(self.units.len() as u32);
                }
                self.bytes.push(text.len());
                let mut from = 0;
                for cell in self.cells.design(&self.units, &self.clusters, region, value.upright_digits, value.enclosed)
                {
                    if from < cell.start {
                        c.flat(self.bytes[from]..self.bytes[cell.start], from, true)
                    }
                    c.cell(
                        self.bytes[cell.start]..self.bytes[cell.end],
                        cell.start,
                        cell.ems,
                        cell.combined,
                        region,
                        false,
                    );
                    from = cell.end;
                }
                if from < self.units.len() {
                    c.flat(self.bytes[from]..text.len(), from, false)
                }
            }
        }
        Ok(())
    }
}
