//! Public measurements of simple cell runs. The shared solver has
//! already grouped equal cells and chosen ink offsets, spacing, and
//! orientation. Reconstructing their widths by adding painted glyphs
//! would apply a second round of kerning across those cell boundaries.
use super::Capture;
use crate::paragraph::{Context, Widths, cjk::division::Divisions, number};
use crate::tree::value::{Value, json};
use postext_measure::cjk::layout::*;
use postext_measure::rich::tokenize::joining_script_in;

impl Capture {
    pub(in crate::paragraph) fn cells(
        &mut self,
        ctx: &Context<'_>,
        out: &EmitBuffers,
        count: usize,
        divisions: &Divisions,
        widths: &Widths<'_>,
    ) -> bool {
        let p = ctx.style;
        let height = p.text.leading;
        let baseline =
            if p.writing.vertical() { height * 0.5 + ctx.faces.central_em * p.text.size } else { height * 0.8 };
        let mut lines = Vec::with_capacity(count);
        for i in 0..count {
            let loc = &out.lines_u32[i * 3..];
            let dim = &out.lines_f64[i * 4..];
            let flags = loc[2];
            let mut segments = Vec::with_capacity(loc[1] as usize);
            let mut text = String::new();
            let mut end = 0;
            let mut spaces = false;
            for index in loc[0] as usize..(loc[0] + loc[1]) as usize {
                let seg = &out.segs_u32[3 * index..];
                let sizes = &out.segs_f64[5 * index..];
                let bits = seg[2];
                if bits & (CJK_SEG_FLAG_UPPER_ROW | CJK_SEG_FLAG_LOWER_ROW | CJK_SEG_FLAG_MOVE) != 0 {
                    return false;
                }
                let source = if bits & CJK_SEG_FLAG_TEXT_IN_OUT != 0 { &out.out_text } else { &ctx.input.units };
                let Some(raw) = source.get(seg[0] as usize..(seg[0] + seg[1]) as usize) else {
                    return false;
                };
                if !raw.is_empty() && bits & CJK_SEG_FLAG_TEXT_IN_OUT == 0 {
                    end = (seg[0] + seg[1]) as usize;
                }
                let Ok(word) = String::from_utf16(raw) else { return false };
                text.push_str(&word);
                let mut part = if bits & CJK_SEG_FLAG_IS_SPACE != 0 {
                    spaces = true;
                    let mut gap = json!({"kind":"space","width":sizes[0]});
                    if bits & CJK_SEG_FLAG_AUTOSPACE != 0 {
                        gap["autospace"] = true.into();
                    }
                    gap
                } else {
                    let mut part = json!({"kind":"text","width":sizes[0]});
                    for (flag, name) in [
                        (CJK_SEG_FLAG_BOLD, "bold"),
                        (CJK_SEG_FLAG_ITALIC, "italic"),
                        (CJK_SEG_FLAG_CAPTION_LABEL, "captionLabel"),
                        (CJK_SEG_FLAG_INSERTED, "inserted"),
                        (CJK_SEG_FLAG_TCY, "tcy"),
                        (CJK_SEG_FLAG_HANGS, "hangs"),
                    ] {
                        if bits & flag != 0 {
                            part[name] = true.into();
                        }
                    }
                    for (flag, name, value) in [
                        (CJK_SEG_FLAG_HAS_TRACKING, "tracking", sizes[1]),
                        (CJK_SEG_FLAG_HAS_INK_OFFSET, "inkOffset", sizes[2]),
                        (CJK_SEG_FLAG_HAS_INK_SCALE, "inkScale", sizes[3]),
                        (CJK_SEG_FLAG_HAS_BASELINE_SHIFT, "baselineShift", sizes[4]),
                    ] {
                        if bits & flag != 0 {
                            part[name] = value.into();
                        }
                    }
                    if bits & CJK_SEG_FLAG_TCY == 0 {
                        if bits & CJK_SEG_FLAG_ORIENT_UPRIGHT != 0 {
                            part["orientation"] = "upright".into();
                        } else if bits & CJK_SEG_FLAG_ORIENT_SIDEWAYS != 0 {
                            part["orientation"] = "sideways".into();
                        }
                    }
                    part
                };
                part["text"] = word.into();
                segments.push(part);
            }
            let cut = divisions.at(end);
            if cut == Some(false) {
                let Some(last) = segments.last_mut() else { return false };
                let Some(word) = last["text"].as_str() else { return false };
                last["text"] = format!("{word}-").into();
                text.push('-');
            }
            let y = i as f64 * height;
            let mut line = json!({
                "bbox":{"x":dim[0],"y":y,"width":dim[1],"height":height},
                "baseline":y+baseline,"isLastLine":flags & CJK_LINE_FLAG_IS_LAST != 0,
                "hyphenated":cut.is_some() || divisions.joint(end),"cjkComposed":true
            });
            if cut == Some(true) {
                line["hardHyphen"] = true.into();
            }
            let (width, indent) = widths.at(i);
            if dim[1] > width + indent - dim[0] + 1e-8 {
                if number::protected(&text) {
                    line["wordOverflow"] = true.into();
                    line["numberOverflow"] = true.into();
                } else if !spaces && joining_script_in(&text.encode_utf16().collect::<Vec<_>>()) {
                    line["wordOverflow"] = true.into();
                }
            }
            line["text"] = text.into();
            line["segments"] = Value::Array(segments);
            if flags & CJK_LINE_FLAG_HAS_SPACE_RATIO != 0 {
                line["justifiedSpaceRatio"] = dim[2].into();
                if flags & CJK_LINE_FLAG_HAS_LIMIT_RATIO != 0 {
                    line["justifiedSpaceLimitRatio"] = dim[3].into();
                }
            }
            if flags & (CJK_LINE_FLAG_LOOSE | CJK_LINE_FLAG_RAGGED) != 0 {
                line["ragged"] = true.into();
            }
            if flags & CJK_LINE_FLAG_LOOSE != 0 {
                line["cjkLoose"] = true.into();
            }
            lines.push(line);
        }
        self.lines = Some(lines);
        true
    }
}
