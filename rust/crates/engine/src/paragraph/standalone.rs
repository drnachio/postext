//! Measure a plain or formatted paragraph on the exchange API's axes.
//! The caller owns a worker. Its fonts and words survive successive calls,
//! while the input spans, widths and breakpoints belong to one request.
use super::{Composer, Measures};
use crate::tree::value::{Value as Output, json};
use crate::{Document, Engine, Error, Hyphenation, Result, Snapshot};
use serde_json::Value;
use std::sync::Arc;

mod capture;
mod cells;
mod diagram;
mod input;
pub(super) mod marks;
mod objects;
pub(super) use capture::Capture;
pub(crate) use objects::Objects;
mod settings;
mod trace;
pub(super) use trace::Traces;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Plain,
    Styled,
}

/// A paragraph worker for consumers of the Postext line exchange format.
///
/// Native callers that want positioned glyphs directly can use [Composer].
/// This adapter also emits the same logical segments that viewers read from
/// the document tree. No markup parsing or page layout is done per request.
pub struct ParagraphSession {
    composer: Composer,
    context: Snapshot,
}

/// A plain call uses formatted words for a face with contextual signs,
/// a number that cannot fit, or a group whose nonbreaking spaces would
/// be lost to emergency wrapping. Inspect only candidates for the latter
/// two, using the faces and UTF-16 projection already built for layout.
pub(super) fn formatted(
    worker: &mut crate::Typesetter,
    ink: &mut super::ink::Ink,
    ctx: &super::Context<'_>,
    widths: &super::Widths<'_>,
) -> Result<bool> {
    use super::{ink::Piece, number, script};
    use postext_measure::rich::tokenize::{SC_NONE, is_breaking_space_u16, word_piece_script_u16};
    let units = &ctx.input.units;
    let contextual =
        ctx.style.script_context && !ctx.style.writing.vertical() && script::sensitive(worker, &ctx.faces.specs[0]);
    if contextual && script::needs_context(units) {
        return Ok(true);
    }
    let narrow = widths.sizes.iter().copied().fold(f64::INFINITY, f64::min);
    let mut from = 0;
    for word in units.split(|&u| is_breaking_space_u16(u)) {
        let start = from;
        let end = start + word.len();
        from = end + 1;
        if word.is_empty() {
            continue;
        }
        let candidate = word.iter().any(|&u| number::group(u))
            || contextual && word_piece_script_u16(word) != SC_NONE
            || word.iter().any(|&u| (48..=57).contains(&u) || u > 127)
                && String::from_utf16(word).is_ok_and(|s| number::protected(&s));
        if candidate && ink.measure(worker, ctx, &Piece::new(start..end, 0, 0, false, 0.))? > narrow {
            return Ok(true);
        }
    }
    Ok(false)
}

fn invalid(field: &str) -> Error {
    Error::Configuration(format!("paragraph.{field}"))
}

fn list<T>(v: &Value, name: &str, item: impl Fn(&Value) -> Option<T>) -> Result<Vec<T>> {
    let Some(value) = v.get(name) else { return Ok(vec![]) };
    let values = value.as_array().ok_or_else(|| invalid(name))?;
    if values.len() > 1_000_000 {
        return Err(Error::Limit("paragraph measures"));
    }
    values.iter().map(|n| item(n).ok_or_else(|| invalid(name))).collect()
}

impl ParagraphSession {
    /// Share the host's immutable faces and dictionaries. Initialize the
    /// neutral publication context for the line writer just once. It has
    /// no reference targets or generated material.
    pub fn new(engine: &Engine) -> Result<Self> {
        let mut session = engine.session(Document::markdown("").with_config(serde_json::json!({
            "header":{"elements":[]},"footer":{"elements":[]}
        }))?)?;
        let context = session.compose()?;
        let composer = session.composer;
        Ok(Self { composer, context })
    }

    /// Set a paragraph described by a UTF-8 string or an array of styled
    /// spans, a registered font, line height, measures and optional settings.
    /// The breaker and the glyph runs are the same ones used for books.
    pub fn measure(&mut self, request: &Value, rules: Arc<Hyphenation>) -> Result<Value> {
        self.compose(request, rules).map(Value::from)
    }

    /// The same measurement encoded as UTF-8 for the session protocol.
    /// No intermediate JSON object tree is built.
    pub fn measure_bytes(&mut self, request: &Value, rules: Arc<Hyphenation>) -> Result<Vec<u8>> {
        let result = self.compose(request, rules)?;
        serde_json::to_vec(&result).map_err(|e| Error::Layout(e.to_string()))
    }

    fn compose(&mut self, request: &Value, rules: Arc<Hyphenation>) -> Result<Output> {
        let widths = list(request, "widths", Value::as_f64)?;
        let indents = list(request, "indents", Value::as_f64)?;
        let opts = &request["options"];
        let avoid = list(opts, "avoidHyphenAtLines", |n| u32::try_from(n.as_u64()?).ok())?;
        let measures = Measures {
            widths: &widths,
            indents: &indents,
            avoid_hyphens: &avoid,
            looseness: opts["looseness"].as_i64().unwrap_or_default().clamp(-100000, 100000) as i32,
            whole_words: false,
        };
        let mut style = settings::read(request, &self.context.styles().body, rules)?;
        self.composer.input.requested = settings::variants(&request["font"])?;
        let mut text = input::read(request, &mut style)?;
        let linked = input::separate_links(request, &mut text, &style);
        // A language-specific shaper measures each divided word whole.
        // Authored dashes are known here. Dictionary cuts are known only
        // once Input has prepared the word, before the solver runs.
        let compound = text.value.contains('-') && super::repeat::compound(&text.value);
        let whole_words = !style.writing.vertical()
            && !style.text.shaping_language().is_empty()
            && !(super::keeps_compounds(&style) && compound);
        let rich = (style.repeat_hyphen && compound)
            || whole_words
                && text.value.contains(['-', '\u{2010}', '\u{2011}', '\u{2012}', '\u{2013}', '\u{2014}', '\u{2015}'])
            || style.writing.vertical() && super::vertical::needs_cells(&text.value, &style)
            || !style.optimal
                && (style.stacks.is_some() || style.spaces.any() && super::spaces::ruled(&text.value, &style))
            || request["spans"].is_array()
            || style.zone.is_some()
            || style.rtl
            || opts.get("breakAt").is_some()
            || text.value.contains(['\u{2028}', '\u{2007}'])
            || !text.value.is_ascii()
                && (matches!(
                    super::cjk::route(&text.value, &style, true),
                    super::cjk::Route::Quoted | super::cjk::Route::Cells
                ) || text
                    .value
                    .chars()
                    .any(|c| matches!(c, '\u{3371}'..='\u{337a}' | '\u{3380}'..='\u{33df}' | '\u{33ff}'))
                    || text.value.encode_utf16().any(super::input::word_list)
                    || text.value.chars().any(|c| c >= '\u{590}')
                        && postext_measure::rich::tokenize::needs_bidi_u16(
                            &text.value.encode_utf16().collect::<Vec<_>>(),
                        ));
        if !rich {
            style.text.tracking = 0.;
            style.text.word_spacing = 0.;
        }
        self.composer.input.standalone = Some(if rich { Kind::Styled } else { Kind::Plain });
        let tabs = style.tabs.is_some()
            || text.value.contains('\t')
                && text.spans.iter().any(|s| matches!(&s.role,crate::Inline::Mark(name) if name.as_ref()=="tab"));
        let separators = input::normalize(&mut text, rich, tabs);
        // Plain and formatted headings use the same UTF-16 boundary.
        text.label =
            opts["labelLength"].as_u64().and_then(|n| usize::try_from(n).ok()).unwrap_or_default().min(text.units());
        input::breaks(&mut text, opts, rich)?;
        if text.units() == 0 {
            return Ok(json!({"lines":[],"totalHeight":0}));
        }
        let path = if rich { "rich" } else { "plain" };
        let fixed =
            if opts["keepBreaks"]["path"] == path { list(&opts["keepBreaks"], "at", Value::as_u64)? } else { vec![] };
        if fixed.windows(2).any(|p| p[0] >= p[1]) {
            return Err(invalid("keepBreaks.at"));
        }
        let small = if text.spans.iter().any(|s| s.marks.small_caps) { super::capitals::SMALL } else { 0 };
        let mut traces = (style.optimal && text.value.contains(super::forced::BREAKS))
            .then(|| Traces::new(&text.value, &fixed, small));
        if traces.is_none() {
            let kept = fixed
                .iter()
                .map(|&at| u32::try_from(at).map_err(|_| invalid("keepBreaks.at")))
                .collect::<Result<Vec<_>>>()?;
            self.composer.rich.exchange_breaks(!rich, &kept, small);
        }
        let simple = !style.rtl
            && !text.value.contains(super::forced::BREAKS)
            && !text.is_given()
            && text.spans.iter().all(capture::simple);
        let mut capture = Capture::new(separators, simple);
        capture.number_seams = list(opts, "numberSeams", |n| u32::try_from(n.as_u64()?).ok())?;
        capture.number_seams.sort_unstable();
        capture.linked = linked;
        capture.cells = simple
            // The cell solver already returns an authored run of spaces
            // as one segment. Only rewritten control characters need to
            // recover their source spelling after placement.
            && capture.separators.as_ref().is_none_or(|s| !s.iter().any(|u| matches!(u,9|10|12|13)))
            && text.spans.iter().all(|s| s.role == crate::Inline::Text);
        if !rich && whole_words && opts["keepBreaks"]["path"] == "rich" {
            capture.formatted_breaks = list(&opts["keepBreaks"], "at", |n| u32::try_from(n.as_u64()?).ok())?;
            if capture.formatted_breaks.windows(2).any(|p| p[0] >= p[1]) {
                return Err(invalid("keepBreaks.at"));
            }
        }
        let objects = Objects::new(&text, request);
        let mut set = |style: &crate::ParagraphStyle, capture: &mut Capture| {
            let setting = super::Setting::Unplaced { capture, objects, traces: traces.as_mut() };
            self.composer
                .setting(&text, text.units(), style, &measures, setting)?
                .ok_or_else(|| Error::Layout("unconditional measurement declined".into()))
        };
        let mut paragraph = set(&style, &mut capture)?;
        // An overfull solution is not a set of reusable breakpoints.
        // Fall back with the original greedy settings, including the
        // plain API's word separators and the styled API's whole words.
        if capture.retry {
            style.optimal = false;
            paragraph = set(&style, &mut capture)?;
        }
        let rich = rich || self.composer.input.standalone == Some(Kind::Styled);
        let path = if rich { "rich" } else { "plain" };
        let lines = if let Some(lines) = capture.lines {
            lines
        } else {
            let space = if style.align == crate::Alignment::Justify { self.composer.word_space(&style)? } else { 0. };
            let mut lines = crate::tree::unplaced::lines(
                &self.context,
                &paragraph,
                &style,
                (&text, objects),
                &indents,
                rich,
                space,
            )?;
            if let Some(separators) = capture.separators {
                for (line, item) in paragraph.lines.iter().zip(&mut lines) {
                    input::restore(item, &separators, line.plain.start);
                }
            }
            lines
        };
        let mut block = json!({"totalHeight":style.text.leading * lines.len() as f64});
        block["lines"] = Output::Array(lines);
        if paragraph.runt {
            block["lastLineRunt"] = true.into();
        }
        if let Some(t) = traces {
            let at = t.collect();
            if !at.is_empty() {
                block["breaks"] = json!({"path":path,"at":at});
            }
        } else if style.optimal && !text.is_given() && !self.composer.rich.out_breaks.is_empty() {
            block["breaks"] = json!({"path":path, "at": self.composer.rich.out_breaks.as_slice()});
        }
        Ok(block)
    }
}
