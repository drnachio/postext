//! Unplaced word measurements need neither glyph geometry nor paint.
//! Read the accepted solver output before any alignment or justification.
//! Complex writing, decorations, objects and positioned cells continue
//! through the same glyph/segment writer as a page.
use super::{Kind, input};
use crate::paragraph::Context;
use crate::tree::value::{Value, json};
use postext_measure::rich::Measured;

pub(super) fn simple(span: &crate::markup::Span) -> bool {
    use crate::Inline;
    let fixed =
        matches!(&span.role, Inline::Mark(name) if matches!(name.as_ref(), "fixed-gap" | "label-gap" | "label-lead"));
    !span.attrs.contains_key(crate::style::annotations::INSERTED)
        && !span.attrs.contains_key(crate::style::annotations::DOTS)
        && (span.role == Inline::Text || fixed || span.address())
        && !span.marks.small_caps
        && span.marks.character.is_none()
}

pub(in crate::paragraph) struct Capture {
    pub direct: bool,
    pub cells: bool,
    pub number_seams: Vec<u32>,
    pub linked: bool,
    pub retry: bool,
    pub(in crate::paragraph) formatted_breaks: Vec<u32>,
    pub lines: Option<Vec<Value>>,
    pub separators: Option<Vec<u16>>,
}

impl Capture {
    pub fn new(separators: Option<Vec<u16>>, direct: bool) -> Self {
        Self {
            direct,
            number_seams: Vec::new(),
            linked: false,
            cells: false,
            retry: false,
            lines: None,
            separators,
            formatted_breaks: vec![],
        }
    }

    pub fn record(&mut self, measured: &Measured<'_>, ctx: &Context<'_>, marked_spaces: bool, undivided: bool) -> bool {
        if measured.segments.iter().any(|s| s.level != 0 || s.rtl || s.script_context != 0 || s.kashida_count > 0)
            || !ctx.input.inline.is_empty()
            || ctx.style.repeat_hyphen
        {
            return false;
        }
        let plain = ctx.input.standalone == Some(Kind::Plain);
        let greedy = plain && !ctx.style.optimal;
        let height = ctx.style.text.leading;
        let mut lines = Vec::with_capacity(measured.lines.len());
        let mut at = 0;
        for (n, line) in measured.lines.iter().enumerate() {
            if line.seg_count == 0 {
                return false;
            }
            let mut segments: Vec<Value> = Vec::with_capacity(line.seg_count);
            let mut content = String::new();
            let mut inserted = false;
            let from = measured.segments[line.seg_start].text_start as usize;
            for seg in &measured.segments[line.seg_start..line.seg_start + line.seg_count] {
                let source = if seg.text_in_out { measured.text } else { &ctx.input.units };
                let start = seg.text_start as usize;
                let end = start + seg.text_len as usize;
                let Some(raw) = source.get(start..end) else {
                    return false;
                };
                let Ok(word) = String::from_utf16(raw) else {
                    return false;
                };
                content.push_str(&word);
                let fixed = !seg.text_in_out && ctx.input.fixed.binary_search(&seg.text_start).is_ok();
                let mut part = json!({"kind":if seg.is_space && !fixed{"space"}else{"text"},"width":seg.width});
                if fixed && ctx.input.label.is_some() {
                    part["labelTab"] = true.into();
                }
                part["text"] = word.into();
                if seg.bold || marked_spaces && seg.is_space && seg.font_slot & 1 != 0 {
                    part["bold"] = true.into();
                }
                if seg.italic || marked_spaces && seg.is_space && seg.font_slot & 2 != 0 {
                    part["italic"] = true.into();
                }
                if plain
                    && !seg.text_in_out
                    && ctx.input.character_space(start)
                    && let Some(previous) = segments.last_mut().filter(|s| s["kind"] == "text")
                {
                    let before = previous["text"].as_str().unwrap_or_default();
                    previous["text"] = format!("{before}{}", part["text"].as_str().unwrap_or_default()).into();
                    previous["width"] = (previous["width"].as_f64().unwrap_or_default() + seg.width).into();
                } else {
                    segments.push(part);
                }
                inserted = seg.text_in_out && raw.last() == Some(&u16::from(b'-'));
                if !seg.text_in_out {
                    at = end;
                } else if inserted {
                    at += raw.len() - 1;
                } else {
                    return false;
                }
            }
            if at > ctx.input.units.len() {
                return false;
            }
            let (divided, hard) = super::super::rich::division(ctx.input, line, at, undivided, inserted);
            if greedy && !line.is_last_line && !line.hyphenated && ctx.input.units.get(at) == Some(&32) {
                content.push(' ');
            }
            let y = n as f64 * height;
            let mut result = json!({
                "bbox":{"x":line.indent,"y":y,"width":line.content_width,"height":height},
                "baseline":y+height*0.8,"isLastLine":line.is_last_line,
                "hyphenated":divided && !(greedy && hard)
            });
            result["text"] = content.into();
            result["segments"] = Value::Array(segments);
            if hard && !greedy {
                result["hardHyphen"] = true.into();
            }
            if let Some(ratio) = line.space_ratio {
                // Plain greedy fitting allows a small tolerance. Report
                // the ratio for the requested measure, as placement does.
                let extra = if greedy && ctx.faces.space > 0. {
                    let spaces = measured.segments[line.seg_start..line.seg_start + line.seg_count]
                        .iter()
                        .filter(|s| s.is_space)
                        .count();
                    super::super::fit::EPSILON / spaces.max(1) as f64 / ctx.faces.space
                } else {
                    0.
                };
                result["justifiedSpaceRatio"] = (ratio - extra).into();
                if let Some(limit) = line.limit_ratio {
                    result["justifiedSpaceLimitRatio"] = (limit - extra).into();
                }
            }
            if line.letter_spacing != 0. {
                result["letterSpacing"] = line.letter_spacing.into();
            }
            if let Some(seps) = &self.separators {
                input::restore(&mut result, seps, ctx.input.map.get(from).copied().unwrap_or_default() as usize);
            }
            lines.push(result);
        }
        self.lines = Some(lines);
        true
    }
}
