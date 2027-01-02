mod edges;
mod joined;
mod known;
mod marks;
pub(crate) mod orientation;
mod painted;
use super::annotations::Place;
use super::faces::Faces;
use super::input::Input;
use super::{Glyph, GlyphRun, Line, model::Cell};
use crate::utf16::Utf16 as _;
use crate::{
    Alignment, Error, FontId, ParagraphStyle, Point, Result, RunDirection, ShapeOptions, ShapedGlyph, Typesetter,
    markup::{Inline, Text},
};
use known::Table;
use postext_measure::rich::tokenize::{NATIVE_FONT_SLOTS, joining_script_in};
use std::ops::Range;
use std::sync::Arc;
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

/// Words kept for the lines to come, as many as the measurer keeps. A long
/// book in vocalised Arabic has more than a hundred thousand.
const WORDS: usize = 262_144;

#[derive(Clone, Debug)]
pub(super) struct Piece {
    pub units: Range<usize>,
    pub slot: usize,
    pub level: u8,
    pub context_script: u32,
    pub space: bool,
    pub width: f64,
    pub hyphen: bool,
    /// Whether it opens with the hyphen repeated from the line before.
    pub lead: bool,
    pub kashida: Vec<u32>,
    pub rotation: u8,
    form: Form,
    paint_as: Option<char>,
    cell_tail: bool,
    pub combined: bool,
    pub continuation: bool,
    pub shift: f64,
    /// Distance of the middle of a row of its own from the middle of the
    /// line, towards the side where the line above stands.
    pub row: f64,
    pub ink: f64,
    pub scale: f64,
    pub extra_tracking: f64,
    pub cell: Cell,
    /// Whether a chip opens or ends the line, without its margin there.
    trim: [bool; 2],
    // Shaping boundaries in ordinary text. A framed CJK example
    // uses these slots for the offsets and widths of word spaces.
    pub cuts: Vec<(usize, f64)>,
}
impl Piece {
    pub fn new(units: Range<usize>, slot: usize, level: u8, space: bool, width: f64) -> Self {
        Self {
            units,
            slot,
            level,
            context_script: 0,
            space,
            width,
            hyphen: false,
            lead: false,
            kashida: vec![],
            rotation: 0,
            form: Form::Ordinary,
            paint_as: None,
            cell_tail: false,
            combined: false,
            continuation: false,
            shift: 0.0,
            row: 0.0,
            ink: 0.0,
            scale: 1.0,
            extra_tracking: 0.0,
            cell: Cell::default(),
            trim: [false; 2],
            cuts: vec![],
        }
    }
    pub(super) fn joins(&self, piece: &Self, input: &Input) -> bool {
        !self.space
            && !self.lead
            && !piece.space
            && self.slot == piece.slot
            && self.level == piece.level
            && self.context_script == piece.context_script
            && self.rotation == piece.rotation
            && self.form == piece.form
            && self.paint_as.is_none()
            && piece.paint_as.is_none()
            && self.units.end == piece.units.start
            && self.kashida.is_empty()
            && piece.kashida.is_empty()
            && input.link_edges.binary_search(&(piece.units.start as u32)).is_err()
            && input.spans.binary_search_by_key(&(piece.units.start as u32), |s| s.start).is_err()
    }

    /// Potential discretionary breaks divide a measured word into boxes.
    /// Rejoin those boxes for OpenType substitution on both solver paths.
    /// Keep the measured cuts so selection retains each segment's extent.
    pub(super) fn append(pieces: &mut Vec<Self>, piece: Self, input: &Input) {
        if let Some(last) = pieces.last_mut()
            && last.joins(&piece, input)
        {
            if !input.character_space(piece.units.start) {
                last.cuts.push((last.units.len(), last.width));
            }
            last.units.end = piece.units.end;
            last.width += piece.width;
            last.hyphen = piece.hyphen;
        } else {
            pieces.push(piece);
        }
    }
    /// Whether the hyphen at its end takes the place of the dot of `l·l`.
    fn replaces_dot(&self, input: &Input) -> bool {
        use postext_measure::rich::tokenize::ends_in_geminate;
        self.hyphen && ends_in_geminate(&input.units[self.units.clone()])
    }
    fn cap_hyphen(&self) -> Option<Self> {
        let small = usize::from(super::capitals::SMALL);
        if !self.hyphen || self.slot & small == 0 {
            return None;
        }
        let mut mark = Self::new(self.units.end..self.units.end, self.slot & !small, self.level, false, 0.);
        mark.hyphen = true;
        mark.rotation = self.rotation;
        Some(mark)
    }
    fn direction(&self, vertical: bool) -> RunDirection {
        if vertical && self.rotation == 0 && !self.combined {
            RunDirection::TopToBottom
        } else if self.level & 1 != 0 {
            RunDirection::RightToLeft
        } else {
            RunDirection::LeftToRight
        }
    }
}

/// One call describes the output of either the rich, CJK or general solver.
pub(super) struct LineSpec<'a> {
    pub pieces: &'a [Piece],
    pub width: f64,
    pub indent: f64,
    pub natural: f64,
    pub ratio: Option<f64>,
    pub tracking: f64,
    pub hyphenated: bool,
    pub hard: bool,
    pub last: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
struct Key {
    font: FontId,
    lang: u32,
    feature: u32,
    direction: u8,
    script: u32,
    form: Form,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Form {
    Ordinary,
    Upright,
    FullWidth,
    Vertical,
}

#[derive(Default)]
pub(super) struct Ink {
    // Limit both count and word length. Repeated words share immutable
    // design-unit glyphs across different sizes and revisions.
    words: Table<Key, Table<Box<str>, Arc<[ShapedGlyph]>>>,
    /// Widths of the beginnings of a word and of each of its characters.
    letters: Table<(Key, u64), Table<Box<str>, edges::Widths>>,
    count: usize,
    scratch: Vec<ShapedGlyph>,
    /// Width asked of the next line, a single line of verse.
    pub(super) fill: Option<super::verse::Fill>,
    /// Set to the measure the line that ends the piece being set.
    pub(super) close: Option<super::forced::Close>,
}

struct Part {
    text: Range<usize>,
    unit: usize,
    font: FontId,
    script: u32,
}

impl Part {
    // One measured interval may include the runs before, in and after
    // a full-em space. Keep the cut coordinates relative to that group.
    fn continues_space(&self, word: &str) -> bool {
        word[self.text.clone()].starts_with('\u{3000}') || word[..self.text.start].ends_with('\u{3000}')
    }
}

/// Whether the numbers and signs of a line are shaped as Latin text.
pub(super) fn latin_line(style: &ParagraphStyle, line: &str) -> bool {
    !style.writing.vertical()
        && style.script_context
        && !style.text.host_shaping
        && !style.rtl
        && (line.is_ascii() || line.chars().all(|c| u32::from(c) <= 0xff))
}

pub(super) fn script(s: &str) -> u32 {
    if s.is_ascii() {
        return if s.bytes().any(|b| b.is_ascii_alphabetic()) { u32::from_be_bytes(*b"Latn") } else { 0 };
    }
    s.chars()
        .map(|c| if super::canvas::ideograph(c) { Script::Han } else { c.script() })
        .find(|s| !matches!(s, Script::Common | Script::Inherited | Script::Unknown))
        .map_or(0, |s| s.as_iso15924_tag())
}

fn parts(worker: &Typesetter, faces: &Faces, slot: usize, text: &str) -> Vec<Part> {
    let mut result: Vec<Part> = vec![];
    if text.is_ascii()
        && (faces.specs[slot].face_count == 1
            || text.chars().all(|c| worker.registry.has_glyph(faces.specs[slot].faces[0].font_id, c as u32)))
    {
        return vec![Part { text: 0..text.len(), unit: 0, font: faces.stack(slot)[0], script: script(text) }];
    }
    let mut unit = 0;
    for (i, g) in crate::graphemes::graphemes(text) {
        if g.chars().all(super::direction::control) {
            unit += g.utf16_len();
            continue;
        }
        let font = faces.choose(worker, slot, g);
        let tag = script(g);
        // After a CJK cell the shared quote can begin a Latin shaping
        // run. Preserve its kerning with the next letter even when
        // line breaking keeps the quote with the preceding character.
        let starts_latin = matches!(g, "“" | "”" | "‘" | "’")
            && text[..i].chars().next_back().is_some_and(super::canvas::cjk)
            && text[i + g.len()..].chars().next().is_some_and(|c| c.script() == Script::Latin);
        if let Some(last) = result.last_mut()
            && last.text.end == i
            && last.font == font
            && (!starts_latin || last.script == 0 || last.script == u32::from_be_bytes(*b"Latn"))
            && (tag == 0 || last.script == 0 || last.script == tag)
        {
            last.text.end = i + g.len();
            if tag != 0 {
                last.script = tag
            }
        } else {
            result.push(Part { text: i..i + g.len(), unit, font, script: tag });
        }
        unit += g.utf16_len();
    }
    // A word's file boundaries do not reset its script. A leading
    // guillemet may live in the Latin slice of an Arabic font.
    if result.len() > 1
        && worker.fonts.sliced()
        && !text.contains(char::is_whitespace)
        && let Some(mut before) = result.iter().map(|p| p.script).find(|s| *s != 0)
    {
        for part in &mut result {
            if part.script == 0 {
                part.script = before;
            } else {
                before = part.script;
            }
        }
    }
    result
}

fn options(ctx: &Context<'_>, slot: usize, (key, direction): (Key, RunDirection)) -> ShapeOptions {
    let specs = &ctx.faces.specs;
    let mut options = ShapeOptions {
        direction,
        language: ctx.faces.language(&ctx.style.text, slot).to_string(),
        features: if specs[slot].faces[0].feat_id == specs[0].faces[0].feat_id {
            ctx.style.text.features.to_vec()
        } else {
            crate::style::figures::others(&ctx.style.text.features)
        },
        script: (key.script != 0).then(|| key.script.to_be_bytes()),
    };
    if key.form == Form::Vertical {
        options.features.push((*b"vert", 1));
    }
    if matches!(key.form, Form::FullWidth | Form::Vertical) {
        options.features.push((*b"fwid", 1));
    }
    options
}

impl Ink {
    /// The words it shaped, without the state of the last line.
    pub(super) fn words_only(self) -> Self {
        Self { words: self.words, letters: self.letters, count: self.count, ..Self::default() }
    }

    fn shape(
        &mut self,
        worker: &mut Typesetter,
        ctx: &Context<'_>,
        piece: &Piece,
        part: &Part,
        s: &str,
    ) -> Result<Arc<[ShapedGlyph]>> {
        let mut buf = [0; 4];
        let paint = match piece.paint_as {
            Some(c) => c.encode_utf8(&mut buf) as &str,
            None if piece.combined && super::cjk::region(ctx.style) == postext_measure::CjkRegion::Japan => {
                orientation::narrow_pair(s)
                    .filter(|pair| {
                        worker.fonts().get(part.font).is_some_and(|face| pair.chars().all(|c| face.covers(c)))
                    })
                    .unwrap_or(s)
            }
            None => s,
        };
        self.form(worker, ctx, piece, part, paint, piece.form)
    }

    fn key(ctx: &Context<'_>, piece: &Piece, part: &Part, form: Form) -> (Key, RunDirection) {
        let spec = &ctx.faces.specs[piece.slot];
        let direction = if form == Form::Ordinary {
            piece.direction(ctx.style.writing.vertical())
        } else {
            RunDirection::LeftToRight
        };
        let key = Key {
            font: part.font,
            lang: spec.lang_id,
            feature: spec.faces[0].feat_id,
            direction: direction as u8,
            script: if part.script == 0 { piece.context_script } else { part.script },
            form,
        };
        (key, direction)
    }

    fn form(
        &mut self,
        worker: &mut Typesetter,
        ctx: &Context<'_>,
        piece: &Piece,
        part: &Part,
        s: &str,
        form: Form,
    ) -> Result<Arc<[ShapedGlyph]>> {
        let (key, direction) = Self::key(ctx, piece, part, form);
        let sides = if form == Form::Ordinary { joined::Sides::of(ctx, piece, part) } else { Default::default() };
        if !sides.is_empty() {
            sides.shape(worker, (part, s), &options(ctx, piece.slot, (key, direction)), &mut self.scratch)?;
            return Ok(Arc::from(&self.scratch[..]));
        }
        if direction == RunDirection::RightToLeft || !super::canvas::may_cut(s) {
            return self.word(worker, ctx, piece.slot, (key, direction), s);
        }
        // The cells of a line are words of one character, most of them known.
        let mut all = Vec::with_capacity(s.len() / 2);
        let mut start = 0;
        for word in super::canvas::words(s) {
            let word = &s[word];
            let glyphs = self.word(worker, ctx, piece.slot, (key, direction), word)?;
            all.extend(glyphs.iter().map(|g| ShapedGlyph { cluster: g.cluster + start, ..*g }));
            start += word.utf16_len() as u32;
        }
        Ok(all.into())
    }

    /// A text that the canvas of 1.x shapes at once.
    fn word(
        &mut self,
        worker: &mut Typesetter,
        ctx: &Context<'_>,
        slot: usize,
        (key, direction): (Key, RunDirection),
        s: &str,
    ) -> Result<Arc<[ShapedGlyph]>> {
        if let Some(g) = self.words.get(&key).and_then(|words| words.get(s)) {
            return Ok(g.clone());
        }
        worker.shape_graphemes_into(key.font, s, &options(ctx, slot, (key, direction)), &mut self.scratch)?;
        let glyphs: Arc<[ShapedGlyph]> = Arc::from(&self.scratch[..]);
        if self.count >= WORDS {
            self.words.clear();
            self.letters.clear();
            self.count = 0;
        }
        if s.len() <= 256 && glyphs.len() <= 128 {
            self.words.entry(key).or_default().insert(s.into(), glyphs.clone());
            self.count += 1;
        }
        Ok(glyphs)
    }

    // An emergency cut in styled text charges the mark on its own.
    // A kerning pair with the last letter must not change its cost.
    pub fn marked_width(&mut self, worker: &mut Typesetter, ctx: &Context<'_>, piece: &Piece) -> Result<f64> {
        let (mut head, mut mark) = (piece.clone(), piece.clone());
        head.hyphen = false;
        mark.units.start = mark.units.end;
        mark.lead = false;
        mark.cuts.clear();
        Ok(self.measure(worker, ctx, &head)? + self.measure(worker, ctx, &mark)?)
    }

    pub fn measure(&mut self, worker: &mut Typesetter, ctx: &Context<'_>, piece: &Piece) -> Result<f64> {
        if let Some(mark) = piece.cap_hyphen() {
            let mut head = piece.clone();
            head.hyphen = false;
            return Ok(self.measure(worker, ctx, &head)? + self.measure(worker, ctx, &mark)?);
        }
        // Without a language of its own, 1.x adds the hyphen to the measured part.
        if piece.hyphen && ctx.style.text.host_shaping && !piece.units.is_empty() && !piece.replaces_dot(ctx.input) {
            return self.marked_width(worker, ctx, piece);
        }
        if let Some(width) = ctx.input.code_width(&piece.units) {
            return Ok(width);
        }
        if piece.units.len() == 1
            && let Ok(i) = ctx.input.advances.binary_search_by_key(&(piece.units.start as u32), |(u, _)| *u)
        {
            return Ok(ctx.input.advances[i].1);
        }
        self.advance_for(worker, ctx, piece, false)
    }
    pub(super) fn design_advance(&mut self, worker: &mut Typesetter, ctx: &Context<'_>, piece: &Piece) -> Result<f64> {
        self.advance_for(worker, ctx, piece, true)
    }
    fn advance_for(&mut self, worker: &mut Typesetter, ctx: &Context<'_>, piece: &Piece, whole: bool) -> Result<f64> {
        let raw = &ctx.input.units[piece.units.clone()];
        let mut text = String::from_utf16(raw).map_err(|_| Error::InvalidPosition)?;
        if ctx.input.standalone.is_some() && !ctx.input.kept.is_empty() {
            ctx.input.restore_label_spaces(&piece.units, &mut text, 0);
        }
        if piece.replaces_dot(ctx.input) {
            text.pop();
        }
        if piece.hyphen {
            text.push('-')
        }
        if piece.lead {
            text.insert(0, '-')
        }
        let mut total = 0.0;
        for part in parts(worker, ctx.faces, piece.slot, &text) {
            let run = self.shape(worker, ctx, piece, &part, &text[part.text.clone()])?;
            let direction = piece.direction(ctx.style.writing.vertical());
            if whole {
                let units = run.iter().map(|g| advance(g, direction)).sum::<f64>();
                let upem = worker.fonts.get(part.font).expect("a validated font").metrics().units_per_em;
                total += units * ctx.faces.specs[piece.slot].px / f64::from(upem);
            } else {
                let scale = ctx.scale(worker, part.font, piece.slot);
                for g in run.iter() {
                    total += advance(g, direction) * scale;
                }
            }
        }
        let (tracking, word_spacing) = ctx.spacing(piece.slot);
        if tracking != 0.0 && piece.context_script != super::script::ARABIC && !joining_script_in(raw) {
            total +=
                text.graphemes(true).filter(|s| !s.chars().all(super::direction::control)).count() as f64 * tracking;
        }
        if piece.space {
            total += word_spacing
        }
        Ok(total.max(0.0))
    }

    // A discretionary mark is full-size punctuation with an empty
    // authored interval, even when the previous glyph is a small cap.
    pub(super) fn split_hyphen(
        &mut self,
        worker: &mut Typesetter,
        ctx: &Context<'_>,
        pieces: &mut Vec<Piece>,
    ) -> Result<()> {
        if let Some(head) = pieces.last_mut()
            && let Some(mut mark) = head.cap_hyphen()
        {
            mark.width = self.measure(worker, ctx, &mark)?;
            head.width -= mark.width;
            head.hyphen = false;
            pieces.push(mark);
        }
        Ok(())
    }

    /// Sets the note calls over the line. Each one ends where the text
    /// before it ends, and the pen comes back to that place.
    fn over(&mut self, worker: &mut Typesetter, ctx: &Context<'_>, pieces: &[Piece]) -> Result<Vec<Piece>> {
        let mut out = Vec::with_capacity(pieces.len() + 2);
        let step = |at, level, width| Piece::new(at..at, 0, level, false, width);
        let mut rest = pieces;
        while let [p, after @ ..] = rest {
            let call = ctx.input.over(p.units.start).filter(|_| !p.space && !p.units.is_empty());
            let Some(call) = call else {
                out.push(p.clone());
                rest = after;
                continue;
            };
            // The figures and the brackets of a call can be pieces of their own.
            let count = rest.iter().take_while(|p| !p.space && call.contains(&p.units.start)).count().max(1);
            let (set, after) = rest.split_at(count);
            rest = after;
            let back = out.len();
            out.push(step(p.units.start, p.level, 0.));
            let (mut width, mut room) = (0., 0.);
            for p in set {
                let size = ctx.faces.specs[p.slot].px;
                let mut p = p.clone();
                room += p.width;
                p.width = match ctx.cell(&p) {
                    Some(ems) => ems * size,
                    None => self.measure(worker, ctx, &p)?,
                };
                p.row = (ctx.style.text.size + size) / 2.;
                width += p.width;
                out.push(p);
            }
            out[back].width = -width;
            if room > 0. {
                out.push(step(set[count - 1].units.end, p.level, room));
            }
        }
        Ok(out)
    }

    /// The pieces of a line that cuts its last word where the paragraph
    /// says, with the hyphen. An object is not cut.
    fn divided(&mut self, worker: &mut Typesetter, ctx: &Context<'_>, pieces: &[Piece]) -> Result<Option<Vec<Piece>>> {
        let Some(at) = pieces.iter().rposition(|p| !p.space) else { return Ok(None) };
        let last = &pieces[at];
        let code = ctx.input.example(last.units.start).is_some();
        if last.hyphen || ctx.input.fixed(last.units.start) && !code {
            return Ok(None);
        }
        let mut mark = Piece::new(last.units.end..last.units.end, last.slot, last.level, false, 0.);
        mark.hyphen = true;
        mark.rotation = u8::from(ctx.style.writing.vertical());
        mark.width = self.measure(worker, ctx, &mark)?;
        let mut out = pieces[..=at].to_vec();
        // A character in a cell of its own, or in a frame, has no letters
        // beside it.
        let cell = last.combined || last.form != Form::Ordinary || last.rotation != mark.rotation;
        let units = &ctx.input.units[last.units.clone()];
        let wide = |&u: &u16| postext_measure::cjk::classes::is_cjk_code_point(u32::from(u), false);
        out[at].hyphen = !(code || cell || units.last().is_some_and(wide));
        // The dot of `l·l` stays before a hyphen that the paragraph gives.
        out[at].hyphen &= !out[at].replaces_dot(ctx.input);
        if out[at].hyphen {
            out[at].width += mark.width;
        } else {
            out.push(mark);
        }
        Ok(Some(out))
    }

    pub fn line(&mut self, worker: &mut Typesetter, ctx: &Context<'_>, spec: LineSpec<'_>) -> Result<Arc<Line>> {
        let filled;
        // The pieces of a line of verse live here once they are resized.
        let mut spec = LineSpec { ..spec };
        if let Some(fill) = &mut self.fill {
            filled = fill.apply(worker, ctx, spec.pieces);
            spec.natural = filled.iter().map(|p| p.width).sum();
            spec.pieces = &filled;
        }
        let ended;
        if let Some(given) = self.close.and_then(|c| c.given).filter(|_| spec.last) {
            spec.width = given.width;
            spec.indent = given.indent;
            spec.last = given.last;
            if given.hyphen
                && let Some(pieces) = self.divided(worker, ctx, spec.pieces)?
            {
                ended = pieces;
                spec.pieces = &ended;
                spec.natural = ended.iter().map(|p| p.width).sum();
                spec.hyphenated = true;
            }
        }
        let closed;
        if (spec.last || self.close.is_some_and(|c| c.given.is_some()))
            && let Some(close) = &mut self.close
            && let Some(pieces) = close.apply(ctx, &mut spec)
        {
            closed = pieces;
            spec.pieces = &closed;
        }
        let calls;
        if ctx.input.has_over() && spec.pieces.iter().any(|p| ctx.input.over(p.units.start).is_some()) {
            calls = self.over(worker, ctx, spec.pieces)?;
            spec.pieces = &calls;
        }
        let edged;
        if let Some(pieces) = trim_chips(ctx, &mut spec) {
            edged = pieces;
            spec.pieces = &edged;
        }
        let style = ctx.style;
        let ragged_space_ratio = ctx.loose_ratio(spec.last, spec.ratio);
        if ragged_space_ratio.is_some() {
            spec.ratio = None;
            debug_assert_eq!(spec.tracking, 0.);
        }
        let vertical = style.writing.vertical();
        let (height, baseline) =
            if let Some((_, eq)) = ctx.input.equations.first().filter(|(_, eq)| eq.formula.display()) {
                // A turned line is measured from its left edge, which is the foot
                // of a formula that lies on its side.
                (eq.layout.height(), if vertical { eq.layout.height() - eq.layout.ascent } else { eq.layout.ascent })
            } else {
                let height = style.text.leading;
                (height, height * if vertical { 0.5 } else { 0.8 })
            };
        let alphabetic_offset = ctx.faces.central_em * style.text.size;
        // A clockwise turn maps positive logical y to decreasing sheet x.
        let sideways_baseline = baseline - alphabetic_offset;
        let seat = |display: bool| if vertical && !display { sideways_baseline } else { baseline };
        let first = spec.pieces.first().ok_or_else(|| Error::Layout("empty line".into()))?;
        let last = spec.pieces.last().unwrap();
        let end = last.units.end;
        let mut plain = ctx.input.plain(first.units.start..end);
        // A visible discretionary mark belongs to the preceding line.
        // A bare U+200B stays between the two printed source ranges.
        if last.hyphen && ctx.input.map[end] as usize > plain.end {
            plain.end = ctx.input.map[end] as usize;
        }
        let mut source = ctx.text.original_range(plain.clone()).ok_or(Error::InvalidPosition)?;
        let words = ctx.text.given.as_ref().map_or(ctx.length, |g| g.end.min(ctx.length));
        if plain.start == 0 {
            source.start = 0
        } else if let Some(at) = ctx.text.escape_at(plain.start) {
            source.start = source.start.min(at);
        }
        if plain.end == ctx.text.units() {
            source.end = words
        } else if let Some(at) = ctx.text.escape_at(plain.end) {
            source.end = source.end.max(at).min(ctx.length);
        } else if let Some(next) = ctx.text.original(plain.end) {
            // A wrapped line ends at the next plain boundary, including
            // any closing markup before an omitted space or hard break.
            source.end = source.end.max(next).min(ctx.length);
        }
        let mut word = String::with_capacity(end - first.units.start + 1);
        let mut offsets = Vec::with_capacity(spec.pieces.len());
        let mut levels = Vec::with_capacity(spec.pieces.len());
        let mut n = 0;
        let mut prefix = 0.;
        for p in spec.pieces {
            levels.push(p.level);
            if p.lead {
                word.push('-');
            }
            let start = word.len();
            for c in char::decode_utf16(ctx.input.units[p.units.clone()].iter().copied()) {
                word.push(c.map_err(|_| Error::InvalidPosition)?);
            }
            ctx.input.restore_label_spaces(&p.units, &mut word, start);
            let replaced = p.replaces_dot(ctx.input);
            if replaced {
                word.pop();
            }
            if p.hyphen {
                word.push('-')
            }
            // The next byte offset also closes this piece. Keep the
            // natural prefix here before the solver's spacing is applied.
            offsets.push((start - usize::from(p.lead), n, prefix));
            prefix += p.width;
            n += p.units.len() + usize::from(p.hyphen && !replaced) + usize::from(p.lead);
        }
        // The 1.x painter uses Latin for a neutral, eight-bit line in
        // document mode. Keep the requested context policy, including
        // the explicit opt-out on a line of digits in an Arabic book.
        let latin_line = latin_line(style, &word);
        let mut order = vec![];
        postext_bidi::visual_order(&levels, 0, levels.len(), &mut order);
        let mut letter_edges = Vec::new();
        let mut code = if ctx.input.code.is_empty() {
            Vec::new()
        } else {
            Vec::with_capacity(ctx.input.code_count(first.units.start..end))
        };
        let mut cuts = Vec::new();
        let hidden = &ctx.input.hidden;
        let invisible = hidden
            [hidden.partition_point(|&v| v < plain.start)..hidden.partition_point(|&v| v < plain.end)]
            .iter()
            .filter_map(|&i| ctx.text.original_range(i..i + 1))
            .collect();
        let mut glyphs = Vec::with_capacity(n);
        let capacity = if vertical { spec.pieces.iter().filter(|p| !p.cell_tail).count() } else { spec.pieces.len() };
        let mut runs = Vec::with_capacity(capacity);
        let proof = spec.last && proof_end(ctx, last);
        // A Latin line in an RTL frame can still be in logical order,
        // as can an isolated sign. Only reordered pieces prevent the
        // generated separator from filling the rest of the line.
        let gap = if proof
            && spec.width - spec.natural > 0.01
            && order.iter().enumerate().all(|(i, &piece)| piece as usize == i)
        {
            spec.width - spec.natural
        } else {
            0.
        };
        let mut pen = 0.0;
        // The room between two scripts is set, as the words are.
        let shared = |p: &Piece| p.space && !p.cell.has(Cell::GAP);
        let spaces = spec.pieces.iter().filter(|p| shared(p)).count();
        let word_width: f64 =
            spec.pieces.iter().filter(|p| !shared(p) && !p.cell.has(Cell::HANGS)).map(|p| p.width).sum();
        // Justified text can also compress spaces on an overfull final
        // line. Preserve the natural box and the solver's reported ratio.
        let justify = spec.ratio.is_some()
            || (style.align == Alignment::Justify && spec.natural > spec.width && !word.contains('\t'));
        let space_width =
            if spaces > 0 && justify { Some(((spec.width - word_width) / spaces as f64).max(0.0)) } else { None };
        // A mark that hangs past the measure takes no part in the alignment.
        // In a line from right to left it can come first.
        let hung = |p: &Piece| p.cell.has(Cell::HANGS);
        let hang: f64 = spec.pieces.iter().filter(|p| hung(p)).map(|p| p.width).sum();
        let ahead = if order.first().is_some_and(|&i| hung(&spec.pieces[i as usize])) { hang } else { 0. };
        for id in order {
            let index = id as usize;
            let p = &spec.pieces[index];
            let (first, unit, natural_start) = offsets[index];
            let bytes = first..offsets.get(index + 1).map_or(word.len(), |o| o.0);
            if !p.units.is_empty()
                && let Some(example) = ctx.input.example(p.units.start)
            {
                // The center of a vertical line is its ideographic axis.
                // Turn the horizontal label around the body's alphabetic
                // baseline, including the frame, glyphs and link rectangle.
                code.push(example.place(
                    ctx,
                    super::code::Placement {
                        interval: p.units.clone(),
                        gaps: &p.cuts,
                        bytes,
                        unit,
                        natural_start,
                        baseline: sideways_baseline,
                        start: pen,
                        width: p.width,
                        runs: &mut runs,
                        glyphs: &mut glyphs,
                        letters: &mut letter_edges,
                    },
                )?);
                pen += p.width;
                continue;
            }
            let logical = &word[bytes.clone()];
            let mut pieces = parts(worker, ctx.faces, p.slot, logical);
            if let Some(ch) = p.paint_as
                && let [part] = pieces.as_mut_slice()
            {
                part.font = ctx.faces.choose(worker, p.slot, ch.encode_utf8(&mut [0; 4]));
            }
            if p.level & 1 == 1 {
                pieces.reverse()
            }
            let mark = proof && index + 1 == spec.pieces.len();
            if mark && (index == 0 || !spec.pieces[index - 1].space) {
                pen += gap;
            }
            let piece_start = pen;
            let piece_width = if p.space {
                space_width.filter(|_| shared(p)).unwrap_or(p.width)
                    + if index + 2 == spec.pieces.len() { gap } else { 0. }
            } else {
                p.width
            };
            if pieces.is_empty() {
                pen += piece_width;
                continue;
            }
            let count = pieces.len();
            if !p.cuts.is_empty()
                && !p.continuation
                && p.level.is_multiple_of(2)
                && pieces.iter().skip(1).all(|part| part.continues_space(logical))
                && !vertical
                && p.kashida.is_empty()
                && !p.combined
            {
                super::segments::record(&mut cuts, bytes.start, logical, &p.cuts);
            }
            // The whole tate-chu-yoko group fits in one cell. A change
            // of face or script must not allocate another cell. The
            // regular one-run case needs no preliminary shape.
            let mut group_advance = 0.;
            if p.combined && count > 1 {
                for part in &pieces {
                    let shaped = self.shape(worker, ctx, p, part, &logical[part.text.clone()])?;
                    let scale = ctx.scale(worker, part.font, p.slot);
                    group_advance += shaped.iter().map(|g| f64::from(g.x_advance) * scale).sum::<f64>();
                }
            }
            for (j, mut part) in pieces.into_iter().enumerate() {
                if latin_line && !p.space && p.context_script == 0 && part.script == 0 {
                    part.script = u32::from_be_bytes(*b"Latn");
                }
                let logical_part = &logical[part.text.clone()];
                let (paint, inserted) = elongate(logical_part, part.unit, &p.kashida);
                // Keep the tab's cluster and stop. A font split by
                // unicode-range can have its space in another file than
                // the default for an unsupported control character.
                let visible = if paint == "\t" {
                    part.font = ctx.faces.choose(worker, p.slot, " ");
                    " "
                } else {
                    paint.as_ref()
                };
                let shaped = self.shape(worker, ctx, p, &part, visible)?;
                let run_start = glyphs.len();
                let run_pen = pen;
                let scale = ctx.scale(worker, part.font, p.slot);
                let raised = if p.slot & 4 != 0 {
                    ctx.input.shift(p.units.start) * ctx.faces.size(p.slot)
                } else {
                    ctx.input.offset(p.units.start)
                };
                let shift = p.shift + ctx.row(p) + raised;
                // A raised character that stands keeps the baseline of the
                // letters beside it, on their side.
                let across = if vertical && raised != 0. {
                    let body = style.text.size;
                    p.shift + ctx.row(p) - raised - ctx.faces.central_em * (body - ctx.faces.specs[p.slot].px)
                } else {
                    shift
                };
                let direction = p.direction(vertical);
                let tracking = if p.combined
                    || p.context_script == super::script::ARABIC
                    || joining_script_in(&ctx.input.units[p.units.clone()])
                {
                    0.0
                } else {
                    ctx.spacing(p.slot).0 + spec.tracking + p.extra_tracking
                };
                let unscaled = if p.combined && count == 1 {
                    shaped.iter().map(|g| f64::from(g.x_advance) * scale).sum::<f64>()
                } else {
                    group_advance
                };
                // The width of a cell can have some of the room of the line.
                let horizontal = if p.combined && unscaled > 0.0 {
                    (piece_width.min(ctx.faces.specs[p.slot].px) / unscaled).min(1.0)
                } else {
                    p.scale
                };
                let length = paint.utf16_len();
                if !vertical
                    && !p.space
                    && count == 1
                    && p.level.is_multiple_of(2)
                    && inserted.is_empty()
                    && paint.len() <= 256
                    && p.scale == 1.0
                    && (part.script == u32::from_be_bytes(*b"Latn") || part.script == 0)
                    && (!p.cuts.is_empty() || tracking != 0.0 || shaped.len() != paint.chars().count())
                {
                    self.letters(
                        worker,
                        ctx,
                        edges::Segment { piece: p, part: &part, text: &paint, x: piece_start, cluster: unit },
                        &mut letter_edges,
                    )?;
                }
                let mut k = 0;
                while k < shaped.len() {
                    let at = shaped[k].cluster as usize;
                    let mut z = k + 1;
                    while z < shaped.len() && shaped[z].cluster as usize == at {
                        z += 1
                    }
                    let until = if matches!(direction, RunDirection::RightToLeft | RunDirection::BottomToTop) {
                        if k > 0 { shaped[k - 1].cluster as usize } else { length }
                    } else {
                        shaped.get(z).map_or(length, |next| next.cluster as usize)
                    };
                    let from = part.unit + at - inserted.partition_point(|&i| i < at);
                    let to = part.unit + until - inserted.partition_point(|&i| i < until);
                    let a = p.units.start + from.min(p.units.len());
                    let b = p.units.start + to.min(p.units.len());
                    let range = ctx.input.plain(a..b.max(a));
                    let original = ctx.text.original_range(range).ok_or(Error::InvalidPosition)?;
                    let upright = matches!(p.form, Form::Upright | Form::Vertical);
                    let mut cell_x = if upright {
                        -shaped[k..z].iter().map(|g| f64::from(g.x_advance)).sum::<f64>() * scale * 0.5
                    } else {
                        0.
                    };
                    let em = ctx.faces.specs[p.slot].px;
                    for (g_index, g) in shaped[k..z].iter().enumerate() {
                        let mut width = if upright {
                            if g_index + k + 1 == z { em } else { 0. }
                        } else {
                            advance(g, direction) * scale * horizontal
                        };
                        if g_index + k + 1 == z {
                            // The solver charges spacing per grapheme, not per
                            // glyph. A single ligature can cover several advances.
                            if tracking != 0. {
                                let ends = &ctx.input.clusters;
                                let count = if ends.is_empty() {
                                    b.saturating_sub(a)
                                } else {
                                    let first = ends.partition_point(|&c| c as usize <= a);
                                    let last = ends.partition_point(|&c| c as usize <= b);
                                    last.saturating_sub(first)
                                };
                                width += tracking * count as f64;
                            }
                        }
                        // Match the exact solver extent at the end of the run,
                        // including adjusted spaces and inserted glyphs.
                        if j + 1 == count && k + g_index + 1 == shaped.len() {
                            width =
                                if mark { piece_width - (pen - piece_start) } else { piece_start + piece_width - pen }
                        }
                        let x = f64::from(g.x_offset) * scale;
                        let y = -f64::from(g.y_offset) * scale;
                        let origin = if p.combined {
                            Point::new(
                                baseline - unscaled * horizontal / 2.0 + pen - piece_start + x * horizontal + across,
                                piece_start + em * (0.5 + ctx.faces.central_em) + y + p.ink,
                            )
                        } else if upright {
                            // Each cluster advances once, even if an accent
                            // needs several horizontally positioned glyphs.
                            let point = Point::new(
                                baseline + cell_x + x + across,
                                pen + (0.5 + ctx.faces.central_em) * em + y + p.ink,
                            );
                            cell_x += f64::from(g.x_advance) * scale;
                            point
                        } else if vertical && p.rotation == 0 {
                            Point::new(baseline + x + across, pen + y + p.ink)
                        } else if vertical {
                            Point::new(sideways_baseline - y - shift, pen + x + p.ink)
                        } else {
                            Point::new(pen + x + p.ink, baseline + y + shift)
                        };
                        glyphs.push(Glyph {
                            id: g.id,
                            cluster: (unit + from) as u32,
                            cluster_end: (unit + to) as u32,
                            source_start: original.start as u32,
                            source_end: original.end as u32,
                            origin,
                            pen,
                            advance: width,
                        });
                        pen += width;
                    }
                    k = z;
                }
                if j + 1 == count {
                    pen = piece_start + piece_width
                }
                let at = ctx.input.map[p.units.start] as usize;
                let i = ctx.text.spans.partition_point(|s| s.range.end <= at);
                let added = ctx.input.bracket(p.units.start);
                let span = ctx.text.spans.get(i).filter(|s| added.is_none() && s.range.contains(&at));
                let font = &style.text;
                let label = ctx.label.filter(|&(end, _)| at < end);
                let own = |s| ctx.input.character(style, s).and_then(|c| c.color);
                let plain_color = match span {
                    _ if label.is_some() => label.map_or(font.color, |l| l.1),
                    _ if p.space => font.color,
                    _ if added.is_some_and(|b| b.place != Place::Text) => {
                        style.annotations.as_ref().and_then(|a| a.fold.color).unwrap_or(font.color)
                    }
                    Some(s) if own(s).is_some() => own(s).unwrap_or(font.color),
                    Some(s) if matches!(s.role, Inline::Reference(_)) => font.reference_color,
                    Some(s) if s.marks.bold || (s.marks.italic && style.emphasis == crate::Emphasis::Bold) => {
                        font.bold_color
                    }
                    Some(s) if s.marks.italic && !ctx.input.stands(p.units.start) => font.italic_color,
                    _ => font.color,
                };
                let marked = span.and_then(|_| ctx.input.look(i)).and_then(|d| d.color());
                let color = marked.filter(|_| !p.space && ctx.label.is_none_or(|l| at >= l.0)).unwrap_or(plain_color);
                let (weight, italic) = ctx.faces.variant(style, p.slot);
                // The space before an object starts at the same place.
                let object = (!p.units.is_empty()).then_some(p.units.start);
                let mut run = GlyphRun {
                    chip: object.and_then(|at| ctx.input.chip(at)).cloned(),
                    equation: object.and_then(|at| ctx.input.equation(at)).cloned(),
                    glyphs: run_start..glyphs.len(),
                    text: bytes.start + part.text.start..bytes.start + part.text.end,
                    font: part.font,
                    asked: ctx.faces.stack(p.slot)[0],
                    weight,
                    italic,
                    script_size: p.slot & 4 != 0,
                    small_caps: p.slot & usize::from(super::capitals::SMALL) != 0,
                    figures: if ctx.faces.specs[p.slot].faces[0].feat_id == ctx.faces.specs[0].faces[0].feat_id {
                        crate::style::figures::mask(&font.features)
                    } else {
                        let named = span.and_then(|s| ctx.input.character(style, s)).and_then(|c| c.family.as_deref());
                        named.map_or(0, crate::style::figures::named)
                    },
                    size: ctx.faces.specs[p.slot].px,
                    color,
                    level: p.level,
                    script_context: (part.script == 0 && p.context_script != 0).then(|| p.context_script.to_be_bytes()),
                    rotation: p.rotation,
                    combined: p.combined,
                    scale: Point::new(horizontal, 1.0),
                    space: p.space,
                    overline: style.emphasis == crate::Emphasis::Overline
                        && !p.space
                        && span.is_some_and(|s| s.marks.italic)
                        && ctx.input.chip(p.units.start).is_none()
                        && ctx.input.equation(p.units.start).is_none(),
                    underline: span.is_some_and(|s| s.marks.underline),
                    strike: style.strike || span.is_some_and(|s| s.marks.strike),
                    span: span.map(|_| i as u32),
                    leader: false,
                    cell: {
                        let mut cell = p.cell;
                        if let Some(Inline::Mark(mark)) = span.map(|s| &s.role) {
                            cell.marks |= match mark.as_ref() {
                                "upright" => Cell::UPRIGHT,
                                "sideways" => Cell::SIDEWAYS,
                                _ => 0,
                            };
                        }
                        cell
                    },
                    decor: None,
                    continuation: !vertical
                        && p.level.is_multiple_of(2)
                        && !p.combined
                        && if j == 0 { p.continuation } else { part.continues_space(logical) },
                    link_span: span
                        .and_then(|_| super::links::target(ctx.text, i, ctx.input.plain(p.units.clone()).end)),
                    linked: false,
                    start: run_pen,
                    advance: if mark && count == 1 { piece_width } else { pen - run_pen },
                    ink: None,
                };
                let length = p.units.len() - usize::from(p.replaces_dot(ctx.input));
                run.decor = super::decor::Seat {
                    plain: ctx.input.plain(p.units.clone()),
                    font: ctx.faces.stack(p.slot)[0],
                    span: span.map(|_| i),
                    shift,
                    trail: tracking,
                    hyphen: if p.hyphen { painted::hyphen(&glyphs[run.glyphs.clone()], unit + length) } else { 0. },
                    ruled: run.underline || run.strike,
                }
                .decor(worker.fonts(), ctx);
                let metrics =
                    worker.fonts().get(part.font).ok_or_else(|| Error::InvalidFont("glyph run face".into()))?.metrics();
                if let Some(chip) = &mut run.chip {
                    if p.trim != [false; 2] {
                        let chip = Arc::make_mut(chip);
                        for (margin, _) in [&mut chip.left, &mut chip.right].into_iter().zip(p.trim).filter(|m| m.1) {
                            *margin = 0.;
                        }
                    }
                    if chip.kind == super::InlineBoxKind::Swatch && p.level & 1 == 1 && chip.right > 0. {
                        let square = Arc::make_mut(chip);
                        std::mem::swap(&mut square.left, &mut square.right);
                    }
                    run.ink = Some(chip.placement(run.start, seat(false), vertical).bounds(chip.bounds()));
                } else if let Some(eq) = &run.equation {
                    run.color = style.math.color.unwrap_or(color);
                    run.ink =
                        Some(eq.placement(run.start, seat(eq.formula.display()), vertical).bounds(eq.layout.view_box));
                } else if !p.space {
                    if added.is_none() && painted::crosses(ctx.text, i, ctx.input.plain(p.units.clone()).end) {
                        let word = painted::Word {
                            units: p.units.start,
                            length,
                            unit,
                            part: &part,
                            text: logical_part,
                            slot: p.slot,
                            shift,
                            trail: tracking,
                            color: plain_color,
                        };
                        for mut run in word.split(worker.fonts(), ctx, run, &glyphs) {
                            run.measure_ink(worker, &glyphs, metrics.units_per_em)?;
                            runs.push(run);
                        }
                        continue;
                    }
                    run.measure_ink(worker, &glyphs, metrics.units_per_em)?;
                }
                marks::append_cell(&mut runs, run, p.cell_tail && j == 0, pen);
            }
        }
        super::code::decorate(worker.fonts(), ctx, &mut runs, &code);
        if runs.iter().any(|r| r.link_span.is_some()) {
            super::links::resolve(&mut runs, ctx.text);
        }
        letter_edges.sort_unstable_by_key(|e| e.0);
        let rtl = style.rtl && !vertical;
        let align = if spec.ratio.is_some() { Alignment::Start } else { style.align };
        let offset = if rtl { style.end_inset.unwrap_or(style.inset) } else { style.inset + spec.indent };
        // Tracking after the last text glyph contributes to the final
        // caret but lies outside the ink used to align the line (EF-153).
        let trailing = style.text.tracking + spec.tracking;
        let slack = if trailing != 0.
            && !rtl
            && matches!(align, Alignment::Center | Alignment::Right | Alignment::End)
            && !last_is_object(ctx, spec.pieces.last().unwrap())
        {
            (spec.width - (pen - hang - trailing)).max(0.)
        } else {
            spec.width - (pen - hang)
        };
        // A line that the paragraph gives keeps its start when it is too wide.
        let given = self.close.is_some_and(|c| c.given.is_some());
        let from = if given && slack < 0. { Alignment::Start } else { align };
        let alignment = from.offset(rtl, slack) - ahead;
        let mut long: Vec<u32> = vec![];
        for (p, at) in spec.pieces.iter().zip(&offsets).filter(|(p, _)| !p.kashida.is_empty()) {
            long.extend(p.kashida.iter().enumerate().map(|(k, &i)| at.1 as u32 + i - k as u32));
        }
        let kashida = (!long.is_empty()).then(|| long.into());
        // Visual order can differ from the byte order of the string.
        cuts.sort_unstable_by_key(|cut| cut.byte);
        // Its width is the choice of the author, and no word of it is at fault.
        let over = !given && pen > spec.width + 1e-8;
        let number_overflow = over && super::number::protected(&word);
        let word_overflow = number_overflow
            || (over
                && !spec.pieces.iter().any(|p| p.space)
                && joining_script_in(&ctx.input.units[first.units.start..end]));
        Ok(Arc::new(Line {
            cuts: (!cuts.is_empty()).then(|| cuts.into()),
            fields: None,
            readings: None,
            kunten: None,
            pen: None,
            kashida,
            code: (!code.is_empty()).then(|| Arc::new(code)),
            listing: None,
            plain_fallback: false,
            formatted_fallback: false,
            cells: false,
            resumed_wrap: false,
            task: None,
            base_color: style.text.color,
            drawn: Default::default(),
            overline_color: (style.emphasis == crate::Emphasis::Overline).then_some(style.text.italic_color),
            number_overflow,
            word_overflow,
            word_divided: None,
            joined: false,
            text: word.into(),
            plain,
            source,
            runs: runs.into(),
            glyphs: glyphs.into(),
            letter_edges: letter_edges.into(),
            invisible,
            writing: style.writing,
            rtl,
            offset,
            alignment,
            measure: spec.width,
            hanging_advance: 0.,
            hanging_spaces: None,
            natural: spec.natural + gap,
            advance: pen,
            height,
            baseline,
            alphabetic_offset,
            space_ratio: spec.ratio,
            ragged_space_ratio,
            cjk_loose: false,
            letter_spacing: style.text.tracking,
            tracking: spec.tracking,
            hyphenated: spec.hyphenated,
            // An emergency division may land on the author's hyphen
            // (including the letter-number seam of a product code) even
            // when the ordinary compound breaker had no opportunity there.
            hard_hyphen: spec.hard
                || (spec.hyphenated
                    && !last.hyphen
                    && !spec.last
                    && !last.units.is_empty()
                    && ctx.input.units[last.units.end - 1] == u16::from(b'-')
                    && !ctx.input.inside_address(last.units.end)),
            inserted_hyphen: last.hyphen,
            repeated_hyphen: first.lead,
            given_hyphen: false,
            last: spec.last,
            // Alignment and fitting both use the measure without the
            // hanging punctuation. Its ink and advance stay on the line.
            overfull: pen - hang > spec.width + 0.5,
        }))
    }
}

// The line breaker sees the ordinary space before a proof mark.
// Stretch the gap only after the final break has been chosen. A
// reordered line or the last word of a longer phrase stays as set.
fn proof_end(ctx: &Context<'_>, last: &Piece) -> bool {
    ctx.text.spans.last().is_some_and(|s| s.proof_end() && ctx.input.plain(last.units.clone()) == s.range)
}

fn last_is_object(ctx: &Context<'_>, p: &Piece) -> bool {
    p.space
        || p.combined
        || ctx.input.example(p.units.start).is_some()
        || ctx.input.chip(p.units.start).is_some()
        || ctx.input.equation(p.units.start).is_some()
}

fn advance(g: &ShapedGlyph, direction: RunDirection) -> f64 {
    match direction {
        RunDirection::TopToBottom | RunDirection::BottomToTop => -f64::from(g.y_advance),
        _ => f64::from(g.x_advance),
    }
}
fn elongate<'a>(s: &'a str, offset: usize, indices: &[u32]) -> (std::borrow::Cow<'a, str>, Vec<usize>) {
    if indices.is_empty() {
        return (s.into(), vec![]);
    }
    let mut units: Vec<_> = s.encode_utf16().collect();
    let mut inserted = vec![];
    for (k, &index) in indices.iter().enumerate() {
        let start = offset + k - inserted.len();
        if let Some(i) = (index as usize).checked_sub(start)
            && i <= units.len()
        {
            units.insert(i, 0x640);
            inserted.push(i);
        }
    }
    (String::from_utf16_lossy(&units).into(), inserted)
}

pub(super) struct Context<'a> {
    pub label: Option<(usize, crate::Color)>,
    pub faces: &'a Faces<'a>,
    pub input: &'a Input,
    pub style: &'a ParagraphStyle,
    pub text: &'a Text,
    pub length: usize,
}
impl Context<'_> {
    /// Public measurement precedes the placed line's decision to give
    /// up justification and undo its tracking.
    pub(super) fn loose_ratio(&self, last: bool, ratio: Option<f64>) -> Option<f64> {
        if self.input.standalone.is_some() {
            return None;
        }
        Line::loose_ratio(self.style.align, last, ratio)
    }

    /// Ems of a piece that stands in one cell of a line set down the page.
    fn cell(&self, piece: &Piece) -> Option<f64> {
        use postext_measure::cjk::classes::{cjk_class_of, is_vertical_cell, vertical_cell_ems};
        if piece.combined {
            return Some(1.);
        }
        let units = &self.input.units[piece.units.clone()];
        let c = char::decode_utf16(units.iter().copied()).next()?.ok()? as u32;
        let enclosed = self.style.cjk["enclosedAsCjk"] != false;
        let alone = piece.rotation == 0 && self.style.writing.vertical() && is_vertical_cell(c);
        (alone && units.len() == char::from_u32(c)?.len_utf16())
            .then(|| vertical_cell_ems(super::cjk::region(self.style), cjk_class_of(c, enclosed)))
    }
    /// Tracking and extra word space in the type of a slot.
    pub fn spacing(&self, slot: usize) -> (f64, f64) {
        let text = &self.style.text;
        let own = (slot / NATIVE_FONT_SLOTS).checked_sub(1).and_then(|i| self.input.groups.get(i));
        own.map_or((text.tracking, text.word_spacing), |g| {
            (text.tracking + g.letter_spacing, text.word_spacing + g.word_spacing)
        })
    }
    /// Movement across the line of a piece in a row of its own.
    fn row(&self, p: &Piece) -> f64 {
        let vertical = self.style.writing.vertical();
        if p.row == 0. || vertical && p.rotation == 0 {
            return p.row;
        }
        let center = if vertical { self.faces.central_em } else { crate::FontFace::DEFAULT_CENTRAL_BASELINE };
        center * (self.faces.specs[p.slot].px - self.style.text.size) - p.row
    }
    fn scale(&self, worker: &Typesetter, id: FontId, slot: usize) -> f64 {
        self.faces.specs[slot].px / f64::from(worker.fonts.get(id).expect("a validated font").metrics().units_per_em)
    }
}

/// A chip at a line edge gives up the margin that keeps it apart from its
/// neighbours. The spaces of a justified line take that room.
fn trim_chips(ctx: &Context<'_>, spec: &mut LineSpec<'_>) -> Option<Vec<Piece>> {
    let margins = |p: Option<&Piece>| ctx.input.margins(p?.units.start);
    if ctx.input.chips.is_empty() {
        return None;
    }
    let left = margins(spec.pieces.first()).map_or(0., |m| m.0);
    let right = margins(spec.pieces.last()).map_or(0., |m| m.1);
    if left <= 0. && right <= 0. {
        return None;
    }
    let mut pieces = spec.pieces.to_vec();
    if let Some(p) = pieces.first_mut().filter(|_| left > 0.) {
        p.width -= left;
        p.trim[0] = true;
    }
    if let Some(p) = pieces.last_mut().filter(|_| right > 0.) {
        p.width -= right;
        p.trim[1] = true;
    }
    spec.natural -= left + right;
    let spaces = pieces.iter().filter(|p| p.space).count() as f64;
    if let Some(ratio) = spec.ratio.as_mut().filter(|_| spaces > 0. && ctx.faces.space > 0.) {
        *ratio += (left + right) / (spaces * ctx.faces.space);
    }
    Some(pieces)
}

impl GlyphRun {
    pub(crate) fn measure_ink(&mut self, worker: &mut Typesetter, glyphs: &[Glyph], units_per_em: u16) -> Result<()> {
        let slot = worker.slot(self.font)?;
        for glyph in &glyphs[self.glyphs.clone()] {
            if let Some([x, y, w, h]) = worker.registry.glyph_extents(slot.font_id, glyph.id) {
                let area = crate::Rect::new(f64::from(x), f64::from(y) + f64::from(h), f64::from(w), -f64::from(h));
                let paint = self.placement(glyph, units_per_em).bounds(area);
                self.ink = Some(self.ink.map_or(paint, |r| r.union(paint)));
            }
        }
        Ok(())
    }
}
