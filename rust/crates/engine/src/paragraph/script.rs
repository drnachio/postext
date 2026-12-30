//! Resolve letterless pieces once. Measurement uses script markers,
//! final shaping receives an ISO 15924 tag and the original source.
use super::{Context, ink::Piece};
use crate::{Result, Typesetter};
use postext_measure::rich::tokenize::{
    HAN_MARKS, NATIVE_FONT_SLOTS, SC_ARAB, SC_CYRL, SC_GREK, SC_HANI, SC_HEBR, SC_LATN, SC_NONE, ScriptResolver,
    doubled_cuts, is_breaking_space_u16, is_letterless_u16, measure_script_text_width, needs_bidi_u16,
    piece_script_u16, word_piece_script_u16,
};
use postext_measure::{FaceSlot, FontSpec, cjk::classes::is_cjk_code_point};

pub(super) const ARABIC: u32 = u32::from_be_bytes(*b"Arab");
pub(super) fn tag(code: u8) -> u32 {
    u32::from_be_bytes(match code {
        SC_LATN => *b"Latn",
        SC_GREK => *b"Grek",
        SC_CYRL => *b"Cyrl",
        SC_ARAB => *b"Arab",
        SC_HEBR => *b"Hebr",
        // A browser ends its word before a Han letter, so the marks
        // beside one are shaped in no script.
        SC_HANI => *b"Zyyy",
        _ => return 0,
    })
}

pub(super) fn fallback(ctx: &Context<'_>) -> u8 {
    match ctx.style.fallback_script.as_ref() {
        Some(b"Latn") => SC_LATN,
        Some(b"Grek") => SC_GREK,
        Some(b"Cyrl") => SC_CYRL,
        Some(b"Arab") => SC_ARAB,
        Some(b"Hebr") => SC_HEBR,
        Some(b"Hani") => HAN_MARKS,
        _ => SC_NONE,
    }
}

// One probe per font setting on the worker. Compare the complete
// ordered registry stack even when the compact hashes match.
struct Entry {
    hash: u64,
    size: f64,
    language: u32,
    faces: Box<[FaceSlot]>,
    sensitive: bool,
}

#[derive(Default)]
pub(super) struct Probes(Vec<Entry>);

fn sensitive(worker: &mut Typesetter, spec: &FontSpec<'_>) -> bool {
    let probes = &mut worker.cascades.scripts.0;
    if let Some(hit) = probes.iter().rev().find(|e| {
        e.hash == spec.key_hash && e.size == spec.px && e.language == spec.lang_id && &*e.faces == spec.stack()
    }) {
        return hit.sensitive;
    }
    // Same punctuation and tolerance as the original font probe.
    // Avoid a false positive from a missing Hebrew kerning table.
    const TEST: &str = ".,:;!?()[]«»“”‘’'\"-–—/…*%&0123456789";
    let word = TEST.encode_utf16().collect::<Vec<_>>();
    let mut scratch = Vec::with_capacity(word.len() + 2);
    // The first face answers. A sign that it lacks would take the others to
    // another face, and the script with it.
    // Of a font split over files, it is the one with the signs.
    let first = if worker.fonts.sliced() { spec.cluster_face(&worker.registry, [0x2e].into_iter()) } else { 0 };
    let own = FontSpec::new(spec.stack().get(first..=first).unwrap_or_default(), spec.px, spec.lang_id);
    let (mut lo, mut hi) = (f64::INFINITY, 0_f64);
    for code in [SC_LATN, SC_GREK, SC_CYRL, SC_ARAB] {
        let Some(w) =
            measure_script_text_width(&mut worker.registry, &mut worker.words, &own, &word, code, false, &mut scratch)
        else {
            return false;
        };
        lo = lo.min(w);
        hi = hi.max(w);
    }
    let sensitive = lo.is_finite() && lo > 0. && hi - lo > lo * 0.0005;
    if probes.len() >= 128 {
        probes.clear();
    }
    probes.push(Entry {
        hash: spec.key_hash,
        size: spec.px,
        language: spec.lang_id,
        faces: spec.stack().into(),
        sensitive,
    });
    sensitive
}

// A dash stays with the preceding piece. A word with letters can
// still have a neutral initial, middle or final piece at a division.
pub(super) fn needs_context(text: &[u16]) -> bool {
    let joint = |&u: &u16| matches!(u, 0x2d | 0x2010..=0x2015);
    text.split(|&u| is_breaking_space_u16(u)).any(|word| {
        is_letterless_u16(word)
            || (word.iter().any(joint)
                && word_piece_script_u16(word) != SC_NONE
                && word.split_inclusive(joint).any(is_letterless_u16))
    })
}

impl super::Composer {
    /// Whether a text goes the way of formatted text because its face draws
    /// a word without letters otherwise in each script.
    pub(crate) fn reads_script(&mut self, text: &str, style: &crate::ParagraphStyle) -> Result<bool> {
        if !style.script_context || style.writing.vertical() || !needs_context(&text.encode_utf16().collect::<Vec<_>>())
        {
            return Ok(false);
        }
        let mut stacks = super::faces::Stacks::default();
        let faces = super::faces::Faces::new(&mut self.worker, style, &[], &mut stacks)?;
        Ok(sensitive(&mut self.worker, &faces.specs[0]))
    }
}

pub(super) fn mask(worker: &mut Typesetter, ctx: &Context<'_>) -> u8 {
    group_mask(worker, ctx, 0)
}

/// The mask of one group of font slots.
pub(super) fn group_mask(worker: &mut Typesetter, ctx: &Context<'_>, group: usize) -> u8 {
    if !ctx.style.script_context || ctx.style.writing.vertical() {
        return 0;
    }
    let mut seen = 0_u8;
    let mut result = 0;
    for span in &ctx.input.spans {
        if result == u8::MAX {
            break;
        }
        if usize::from(span.font_slot) / NATIVE_FONT_SLOTS != group {
            continue;
        }
        let bit = 1 << (span.font_slot & 7);
        if seen & bit != 0 {
            continue;
        }
        let from = span.start as usize;
        let text = &ctx.input.units[from..from + span.len as usize];
        if !ctx.style.rtl && !needs_bidi_u16(text) && ctx.input.breaks.is_empty() && !needs_context(text) {
            continue;
        }
        seen |= bit;
        if sensitive(worker, &ctx.faces.specs[span.font_slot as usize]) {
            result |= bit;
        }
    }
    result
}

// When a mixed word has to break, its neutral pieces use its own
// letters. A letter in the preceding word must never supply the hint.
pub(super) fn mixed(worker: &mut Typesetter, ctx: &Context<'_>, piece: &Piece) -> u8 {
    if !ctx.style.script_context
        || ctx.style.writing.vertical()
        || piece.level & 1 != 0
        || piece.space
        || piece.context_script != 0
        || ctx.input.example(piece.units.start).is_some()
    {
        return SC_NONE;
    }
    let script = word_piece_script_u16(&ctx.input.units[piece.units.clone()]);
    if script != SC_NONE && sensitive(worker, &ctx.faces.specs[piece.slot]) { script } else { SC_NONE }
}

pub(super) fn fragment(ctx: &Context<'_>, word: &Piece, piece: &mut Piece, initial: u8) {
    if initial != SC_NONE {
        let local = piece.units.start - word.units.start..piece.units.end - word.units.start;
        piece.context_script = tag(piece_script_u16(&ctx.input.units[word.units.clone()], local, initial));
    }
}

/// Whether a word without letters takes its script from the letters of a
/// code or a chip. The kernel only knows the direction of those.
pub(super) fn labelled(worker: &mut Typesetter, ctx: &Context<'_>) -> bool {
    let input = ctx.input;
    let units = &input.units;
    if input.inline.is_empty() || !ctx.style.script_context || ctx.style.writing.vertical() {
        return false;
    }
    let mut projected = units.clone();
    if !postext_measure::rich::project_inline_direction(&mut projected, &input.inline) {
        return false;
    }
    let mut printed = ScriptResolver::new(units, fallback(ctx));
    let mut kernel = ScriptResolver::new(&projected, fallback(ctx));
    let mut found = vec![];
    let mut at = 0;
    let ends = input.inline.iter().map(|w| (w.start as usize, (w.start + w.len) as usize));
    for (end, next) in ends.chain([(units.len(), units.len())]) {
        for word in units[at.min(end)..end].split_inclusive(|&u| is_breaking_space_u16(u)) {
            let from = at;
            at += word.len();
            let to = at - usize::from(is_breaking_space_u16(word[word.len() - 1]));
            if from < to && is_letterless_u16(&units[from..to]) {
                let differs = [false, true].map(|odd| printed.resolve(from, to, odd) != kernel.resolve(from, to, odd));
                if differs != [false; 2] {
                    found.push((from, differs));
                }
            }
        }
        at = next;
    }
    if found.is_empty() || mask(worker, ctx) == 0 {
        return false;
    }
    let mut levels = super::direction::Cache::default();
    let levels = levels.paragraph(ctx);
    found.iter().any(|&(at, differs)| differs[usize::from(levels[at] & 1 != 0)])
}

/// The doubled marks of a word without letters stand on their own.
pub(super) fn divided(input: &super::Input, unit: super::general::Unit) -> Vec<super::general::Unit> {
    let from = unit.piece.units.start;
    let cuts = if unit.piece.space || input.example(from).is_some() {
        vec![]
    } else {
        doubled_cuts(&input.units[unit.piece.units.clone()])
    };
    let mut rest = unit;
    let mut out = Vec::with_capacity(cuts.len() + 1);
    for cut in cuts {
        let mut piece = rest.piece.clone();
        piece.units.end = from + cut;
        rest.piece.units.start = from + cut;
        out.push(super::general::Unit { piece, end: None, number: rest.number, composite: rest.composite });
    }
    out.push(rest);
    out
}

/// Whether a word holds a letter or a mark of the ideographic scripts.
pub(super) fn ideographic(word: &[u16]) -> bool {
    char::decode_utf16(word.iter().copied()).flatten().any(|c| is_cjk_code_point(c as u32, false))
}

pub(super) fn assign(worker: &mut Typesetter, ctx: &Context<'_>, piece: &mut Piece, contexts: &mut ScriptResolver<'_>) {
    if !ctx.style.script_context
        || ctx.style.writing.vertical()
        || piece.space
        || piece.units.is_empty()
        || ctx.input.example(piece.units.start).is_some()
        || !is_letterless_u16(&ctx.input.units[piece.units.clone()])
        || ideographic(&ctx.input.units[piece.units.clone()])
        || !sensitive(worker, &ctx.faces.specs[piece.slot])
    {
        return;
    }
    piece.context_script = tag(contexts.resolve(piece.units.start, piece.units.end, piece.level & 1 != 0));
}
