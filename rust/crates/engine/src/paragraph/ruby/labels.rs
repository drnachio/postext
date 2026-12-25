//! Labels have no paragraph source positions. Share their local shaped
//! lines across repeated cells, width trials and subsequent paragraphs.
//! Break opportunities and neighbour allowances are always recomputed.
use super::super::{Composer, Line};
use crate::{ParagraphStyle, Result, WritingMode};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Copy)]
pub(super) enum Form {
    Normal,
    Zhuyin,
    Tone,
    Probe,
}

pub(in crate::paragraph) struct Labels {
    pub style: ParagraphStyle,
    lines: [BTreeMap<Arc<str>, Arc<Line>>; 4],
    bytes: usize,
}

impl Labels {
    pub(super) fn take(c: &mut Composer, style: ParagraphStyle) -> Box<Self> {
        if let Some(hot) = c.labels.take()
            && hot.style == style
        {
            return hot;
        }
        Box::new(Self { style, lines: Default::default(), bytes: 0 })
    }

    pub(super) fn mark(&mut self, c: &mut Composer, text: &str, form: Form) -> Result<Arc<Line>> {
        let index = form as usize;
        if let Some(line) = self.lines[index].get(text) {
            return Ok(line.clone());
        }
        let mut scaled;
        let style = if matches!(form, Form::Normal) {
            &self.style
        } else {
            scaled = self.style.clone();
            if matches!(form, Form::Zhuyin | Form::Tone) {
                scaled.text.size *= 0.6;
                scaled.text.leading = scaled.text.size;
            }
            if matches!(form, Form::Probe | Form::Tone) {
                scaled.writing = WritingMode::Horizontal;
            }
            &scaled
        };
        // A reading half written, such as a tone without its syllable,
        // prints nothing and takes no room.
        let line = c.mark(text, style, 1e8)?.unwrap_or_else(|| {
            let leading = style.text.leading;
            Arc::new(Line::spacer(style, 0., leading, leading * 0.8))
        });
        // Bound both the number of short strings and their total size.
        // Never retain an arbitrary long string pasted by an editor.
        if text.len() <= 128 {
            let cost = text.len().max(8);
            if self.bytes + cost > 1024 {
                for lines in &mut self.lines {
                    lines.clear();
                }
                self.bytes = 0;
            }
            self.lines[index].insert(Arc::from(text), line.clone());
            self.bytes += cost;
        }
        Ok(line)
    }
}
