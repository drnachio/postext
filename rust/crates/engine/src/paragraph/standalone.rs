//! Measure a plain or formatted paragraph on the exchange API's axes.
//! The caller owns a worker. Its fonts and words survive successive calls,
//! while the input spans, widths and breakpoints belong to one request.
use super::{Composer, Measures};
use crate::tree::value::{Value as Output, json};
use crate::{Document, Engine, Error, Hyphenation, Result, Snapshot};
use serde_json::Value;
use std::sync::Arc;

mod capture;
mod diagram;
mod input;
pub(super) use capture::Capture;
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
        let mut text = input::read(request)?;
        let rich = (style.repeat_hyphen && super::repeat::compound(&text.value))
            || !style.optimal
                && (style.stacks.is_some() || style.spaces.any() && super::spaces::ruled(&text.value, &style))
            || request["spans"].is_array()
            || style.zone.is_some()
            || style.rtl
            || opts.get("breakAt").is_some()
            || text.value.contains(['\u{2028}', '\u{2007}'])
            || !text.value.is_ascii()
                && (super::cjk::route(&text.value, &style, true) == super::cjk::Route::Cells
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
        let mut capture = Capture::new(separators);
        let ordinary = !style.rtl
            && !style.writing.vertical()
            && !text.value.contains(super::forced::BREAKS)
            && !text.is_given()
            && text.spans.iter().all(capture::simple);
        let mut set = |style: &crate::ParagraphStyle, setting: super::Setting<'_>| {
            self.composer
                .setting(&text, text.units(), style, &measures, setting)?
                .ok_or_else(|| Error::Layout("unconditional measurement declined".into()))
        };
        let mut paragraph = if ordinary {
            set(&style, super::Setting::Unplaced(&mut capture))?
        } else if let Some(t) = &mut traces {
            set(&style, super::Setting::Trace(t))?
        } else {
            set(&style, super::Setting::Normal { split_words: true, label: None })?
        };
        // An overfull solution is not a set of reusable breakpoints.
        // Fall back with the original greedy settings, including the
        // plain API's word separators and the styled API's whole words.
        if capture.retry {
            style.optimal = false;
            paragraph = set(&style, super::Setting::Unplaced(&mut capture))?;
        }
        let lines = if let Some(lines) = capture.lines {
            lines
        } else {
            let space = if style.align == crate::Alignment::Justify { self.composer.word_space(&style)? } else { 0. };
            let mut lines =
                crate::tree::unplaced::lines(&self.context, &paragraph, &style, &text, &indents, rich, space)?;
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
