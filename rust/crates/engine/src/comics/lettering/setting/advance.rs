//! Text advances in logical (reading) order. Split at word separators
//! before adding tracking. Each substring is shaped on its own.
use super::{Format, LetterMeasure, LetterOptions, Orientation};
use crate::utf16::Utf16 as _;
use crate::{Error, Result, Typesetter};
use postext_bidi::{WorkBuf, line_levels, resolve_paragraph};
use postext_measure::{
    FontSpec,
    cjk::classes::{is_cjk_code_point, measure_vertical_western_run},
};
use postext_shaping::Direction;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub(super) struct Scratch {
    work: WorkBuf,
    classes: Vec<u8>,
    paragraph: Vec<u8>,
    levels: Vec<u8>,
    stripped: Vec<u16>,
    projected: Vec<u16>,
    cells: crate::paragraph::vertical::Cells,
    clusters: Vec<u32>,
}

fn word(worker: &mut Typesetter, font: &FontSpec<'_>, text: &[u16], rtl: bool) -> f64 {
    if let Some(m) = worker.words.measure(&mut worker.registry, font, text, rtl, false) {
        return m.advance;
    }
    // Outside the simple word domain use the full OpenType shaper.
    let mut f = font.stack()[0];
    if font.stack().len() > 1 {
        let source = String::from_utf16_lossy(text);
        let file = |s: &str| font.cluster_face(&worker.registry, s.chars().map(u32::from));
        let mut signs = source.graphemes(true);
        let first = signs.next().map_or(0, file);
        // A stretch in another file is measured by itself.
        let mut at = source.graphemes(true).next().map_or(0, |g| g.utf16_len());
        for g in signs {
            if file(g) != first {
                return word(worker, font, &text[..at], rtl) + word(worker, font, &text[at..], rtl);
            }
            at += g.utf16_len();
        }
        f = font.stack()[first];
    }
    let dir = if rtl { Direction::RightToLeft } else { Direction::LeftToRight };
    let width = worker
        .registry
        .measure_utf16(f.font_id, text, 0, text.len(), dir, None, font.lang_id, f.feat_id, 0., 0., None, false)
        .advance;
    (width * font.px) / f64::from(f.upem)
}

pub(in crate::comics::lettering) fn run_width(
    worker: &mut Typesetter,
    font: &FontSpec<'_>,
    text: &[u16],
    rtl: bool,
    levels: &[u8],
) -> f64 {
    let mut width = 0.;
    let mut at = 0;
    for (i, &c) in text.iter().enumerate() {
        let skip = matches!(c,0x00ad|0x200b|0x200e|0x200f|0x202a..=0x202e|0x2066..=0x2069|0xfeff);
        let single = matches!(c, 32 | 9) || (c >= 0x1100 && is_cjk_code_point(u32::from(c), false));
        let turn = !levels.is_empty() && i > at && levels[i] != levels[at];
        if single || skip || turn {
            if i > at {
                let reverse = levels.get(at).map_or(rtl, |v| v & 1 != 0);
                width += word(worker, font, &text[at..i], reverse);
            }
            at = i;
            if single || skip {
                if !skip {
                    width += word(worker, font, &text[i..=i], rtl)
                }
                at = i + 1;
            }
        }
    }
    if at < text.len() {
        let reverse = levels.get(at).map_or(rtl, |v| v & 1 != 0);
        width += word(worker, font, &text[at..], reverse);
    }
    width
}

impl Scratch {
    // Bidi boundaries must be resolved on the whole candidate before
    // splitting at spaces. A terminal neutral can change level after
    // the same word in a longer candidate.
    fn horizontal(
        &mut self,
        worker: &mut Typesetter,
        font: &FontSpec<'_>,
        text: &[u16],
        directed: bool,
        rtl: bool,
    ) -> f64 {
        if !rtl && !postext_measure::rich::tokenize::needs_bidi_u16(text) {
            return run_width(worker, font, text, false, &[]);
        }
        // The initial whole-utterance measurement shapes a hard
        // newline with a space glyph, without starting a paragraph or
        // splitting the measured word. Keep the actual input for shaping.
        let bidi = if !directed && text.contains(&10) {
            self.projected.clear();
            self.projected.extend(text.iter().map(|&u| if u == 10 { 32 } else { u }));
            &self.projected
        } else {
            text
        };
        let base =
            resolve_paragraph(bidi, i8::from(rtl), &[], false, &mut self.work, &mut self.classes, &mut self.paragraph);
        line_levels(base, &self.paragraph, &self.classes, 0, text.len(), &mut self.levels);
        if !directed {
            return run_width(worker, font, text, rtl, &self.levels);
        }
        let mut width = 0.;
        let mut at = 0;
        for i in 1..=text.len() {
            if i == text.len() || self.levels[i] != self.levels[at] {
                width += run_width(worker, font, &text[at..i], self.levels[at] & 1 != 0, &[]);
                at = i;
            }
        }
        width
    }
    pub fn plain(&mut self, worker: &mut Typesetter, font: &FontSpec<'_>, text: &[u16], rtl: bool) -> Result<f64> {
        let width = self.horizontal(worker, font, text, false, rtl);
        if width.is_finite() { Ok(width) } else { Err(Error::Layout("invalid font advance".into())) }
    }

    fn vertical(
        &mut self,
        worker: &mut Typesetter,
        font: &FontSpec<'_>,
        src: &str,
        text: &[u16],
        opts: LetterOptions<'_>,
    ) -> f64 {
        if let Some(m) = measure_vertical_western_run(
            &mut worker.registry,
            &mut worker.words,
            font,
            font.px,
            text,
            opts.region,
            opts.upright_digits,
            opts.breaks.enclosed_as_cjk,
        ) {
            return m.width;
        }
        // Mixed sideways words and cells can include spaces, combining
        // marks or supplementary characters outside the word fast path.
        self.clusters.clear();
        let mut end = 0;
        for g in src.graphemes(true) {
            end += g.utf16_len() as u32;
            self.clusters.push(end);
        }
        let mut width = 0.;
        let mut start = 0;
        for cell in
            self.cells.design(text, &self.clusters, opts.region, opts.upright_digits, opts.breaks.enclosed_as_cjk)
        {
            if cell.start > start {
                width += run_width(worker, font, &text[start..cell.start], false, &[]);
            }
            width += font.px * cell.ems;
            start = cell.end;
        }
        if start < text.len() {
            width += run_width(worker, font, &text[start..], false, &[])
        }
        width
    }
}

#[derive(Clone, Copy)]
struct Context<'a> {
    format: Format,
    options: LetterOptions<'a>,
    tracking: f64,
    rich: bool,
    rtl: bool,
}

impl Scratch {
    fn piece(
        &mut self,
        worker: &mut Typesetter,
        font: &FontSpec<'_>,
        src: &str,
        units: &[u16],
        ctx: Context<'_>,
    ) -> Result<f64> {
        let n = if ctx.tracking == 0. && ctx.format.orient != Some(Orientation::Upright) {
            0.
        } else {
            src.graphemes(true)
                .filter(|s| ctx.rich || !matches!(*s, "\u{2066}" | "\u{2067}" | "\u{2068}" | "\u{2069}"))
                .count() as f64
        };
        let opts = ctx.options;
        let directed = opts.language.is_some() && !opts.vertical;
        let width = match ctx.format.orient {
            Some(Orientation::Combined(_)) => return Ok(font.px + ctx.tracking),
            Some(Orientation::Upright) => return Ok(n * (font.px + ctx.tracking)),
            Some(Orientation::Sideways) => self.horizontal(worker, font, units, false, false),
            None if directed => self.horizontal(worker, font, units, true, ctx.rtl),
            None => {
                if !ctx.rich && units.iter().any(|u| matches!(u, 0x2066..=0x2069)) {
                    let mut stripped = std::mem::take(&mut self.stripped);
                    stripped.clear();
                    stripped.extend(units.iter().copied().filter(|u| !matches!(u, 0x2066..=0x2069)));
                    let w = if opts.vertical {
                        let source = src.replace(['\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'], "");
                        self.vertical(worker, font, &source, &stripped, opts)
                    } else {
                        self.horizontal(worker, font, &stripped, false, false)
                    };
                    self.stripped = stripped;
                    w
                } else if opts.vertical {
                    self.vertical(worker, font, src, units, opts)
                } else {
                    self.horizontal(worker, font, units, false, false)
                }
            }
        };
        Ok((width + ctx.tracking * n).max(0.))
    }
}
impl LetterMeasure<'_> {
    pub(super) fn flow(&mut self, range: Range<usize>) -> Result<f64> {
        let rich = self.rich();
        let b = &mut *self.buffer;
        let first = b.spans.partition_point(|s| s.range.end <= range.start);
        let mut width = 0.;
        let mut previous = None;
        for span in b.spans[first..].iter().take_while(|r| r.range.start < range.end) {
            let i = span.range.start.max(range.start);
            let j = span.range.end.min(range.end);
            let format = span.format;
            let source = &self.input.text()[b.bytes[i] as usize..b.bytes[j] as usize];
            let ctx = Context { options: self.options, tracking: self.tracking, format, rtl: self.rtl, rich };
            let w = b.scratch.piece(self.worker, &self.faces.fonts[format.slot], source, &b.text[i..j], ctx)?;
            if let Some((script, last)) = previous.take() {
                if format.script.is_some() && format.script != script {
                    width += w.max(last);
                    continue;
                }
                width += last;
            }
            if format.script.is_some() { previous = Some((format.script, w)) } else { width += w }
        }
        if let Some((_, w)) = previous {
            width += w
        }
        Ok(width)
    }
}

impl LetterMeasure<'_> {
    pub(super) fn display_width(&mut self, range: Range<usize>, format: Format, painted: Option<bool>) -> Result<f64> {
        let b = &mut *self.buffer;
        let font = &self.faces.fonts[format.slot];
        let source = self
            .input
            .text()
            .get(b.bytes[range.start] as usize..b.bytes[range.end] as usize)
            .ok_or(Error::InvalidPosition)?;
        let units = &b.text[range];
        if let Some(reverse) = painted
            && self.options.language.is_some()
        {
            let width = b.scratch.plain(self.worker, font, units, reverse)?;
            return Ok((width + self.tracking * source.graphemes(true).count() as f64).max(0.));
        }
        // Preserve the isolates until directional runs have been identified.
        let ctx = Context { options: self.options, tracking: self.tracking, format, rtl: self.rtl, rich: true };
        b.scratch.piece(self.worker, font, source, units, ctx)
    }
}
