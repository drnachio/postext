//! An unwrapped label keeps edge spaces. Resolve its bidi levels before
//! measuring. A directional run break inside a word does not reset the
//! script of a neutral suffix such as the period in a Latin abbreviation.
use super::{
    Composer, Context, Faces, Line, faces,
    ink::{self, LineSpec, Piece},
};
use crate::{ParagraphStyle, Result, markup::Text};
use postext_measure::rich::tokenize::is_breaking_space_u16;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

impl Composer {
    pub(crate) fn mark(&mut self, raw: &str, style: &ParagraphStyle, width: f64) -> Result<Option<Arc<Line>>> {
        if raw.is_empty() {
            return Ok(None);
        }
        // Vertical composition has its own rotation, compression and
        // combined-number policy. Hard breaks still delimit paragraphs.
        if style.writing.vertical() || raw.contains(['\n', '\u{2028}', '\u{2029}']) || style.small_caps {
            return Ok(self.plain(raw, style, width)?.lines.first().cloned());
        }
        let text = Text::plain(raw, 0);
        let mut stacks = faces::Stacks::default();
        let faces = Faces::new(&mut self.worker, &style.text, &mut stacks)?;
        self.input.prepare(&mut self.languages, &text, raw, 0, style)?;
        if self.input.units.is_empty() {
            return Ok(None);
        }
        let ctx = Context { label: None, faces: &faces, input: &self.input, style, text: &text, length: text.units() };
        let levels = self.direction.prepare(&ctx).map(|p| p.whole(self.input.units.len()));
        let mut pieces: Vec<Piece> = Vec::new();
        let projected;
        let display = if self.input.hidden.is_empty() {
            raw
        } else {
            projected = String::from_utf16(&self.input.units).map_err(|_| crate::Error::InvalidPosition)?;
            &projected
        };
        let mut at = 0;
        let mut script = 0;
        for g in display.graphemes(true) {
            let end = at + g.encode_utf16().count();
            let space = is_breaking_space_u16(self.input.units[at]);
            let level = levels.map_or(0, |v| v[at]);
            if space {
                script = 0;
            }
            if let Some(last) = pieces.last_mut()
                && last.level == level
                && !space
                && !last.space
            {
                last.units.end = end;
            } else {
                let mut piece = Piece::new(at..end, 0, level, space, 0.);
                piece.context_script = script;
                pieces.push(piece);
            }
            let tag = ink::script(g);
            if tag != 0 {
                script = tag;
            }
            at = end;
        }
        let mut natural = 0.;
        for p in &mut pieces {
            p.width = self.ink.measure(&mut self.worker, &ctx, p)?;
            natural += p.width;
        }
        let spec = LineSpec {
            pieces: &pieces,
            width,
            indent: 0.,
            natural,
            ratio: None,
            tracking: 0.,
            hyphenated: false,
            hard: false,
            last: true,
        };
        self.ink.line(&mut self.worker, &ctx, spec).map(Some)
    }
}
