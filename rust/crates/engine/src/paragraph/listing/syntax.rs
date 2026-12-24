//! A listing is scanned once, even when it needs a second pass at a
//! smaller size. Keep the token boundaries in the listing's UTF-8 bytes.
//! Geometry and source positions remain in the usual UTF-16 coordinates.
use crate::{
    Block, BlockKind, Color,
    code::{Kind, Language, Token},
    paragraph::Line,
};
use serde_json::Value;
use std::sync::Arc;

#[derive(Clone, Copy)]
struct Look {
    slot: usize,
    color: Color,
}
const SLOTS: usize = Kind::Output as usize + 1;

pub(super) struct Syntax {
    tokens: Vec<Token>,
    looks: [Look; SLOTS],
}

impl Syntax {
    pub fn new(block: &Block, config: &Value, base: Color) -> Self {
        use Kind::*;
        let mut syntax = Self { tokens: Vec::new(), looks: [Look { slot: 0, color: base }; SLOTS] };
        if config["highlight"] == "none" {
            return syntax;
        }
        let BlockKind::Code(name) = &block.kind else {
            return syntax;
        };
        let Some(lang) = Language::from_name(name) else {
            return syntax;
        };
        lang.scan(&block.text.value, &mut syntax.tokens);

        for (kind, hex) in [
            (Keyword, "#8b2c8f"),
            (String, "#3d7a2a"),
            (Number, "#985f00"),
            (Comment, "#7a7f87"),
            (Function, "#2b5fb4"),
            (Type, "#99540a"),
            (Operator, ""),
            (Punctuation, ""),
            (Variable, "#b23b2e"),
            (Meta, "#985f00"),
            (Prompt, ""),
            (Output, "#5c6168"),
        ] {
            let value = &config["tokens"][kind.name().unwrap()];
            let bold = value["bold"].as_bool().unwrap_or(kind == Prompt);
            let italic = value["italic"].as_bool().unwrap_or(kind == Comment);
            syntax.looks[kind as usize] = Look {
                slot: usize::from(bold) + 2 * usize::from(italic),
                color: Color::read(&value["color"], Color::from_hex(hex).unwrap_or(base)),
            };
        }
        syntax
    }

    /// Intersect a physical source row with its token intervals. Tabs
    /// are resolved later, since they depend on all preceding columns.
    pub fn spans<'a>(&'a self, raw: &'a str, first: usize) -> impl Iterator<Item = (&'a str, usize)> + 'a {
        self.looks(raw, first).map(|(slice, look)| (slice, look.slot))
    }

    /// The same with the ink of each part.
    #[cfg(feature = "publication")]
    pub fn inked<'a, 's>(
        &'s self,
        raw: &'a str,
        first: usize,
    ) -> impl Iterator<Item = (&'a str, Color, usize)> + use<'a, 's> {
        self.looks(raw, first).map(|(slice, look)| (slice, look.color, look.slot))
    }

    fn looks<'a, 's>(&'s self, raw: &'a str, first: usize) -> impl Iterator<Item = (&'a str, Look)> + use<'a, 's> {
        let mut next = self.tokens.partition_point(|t| t.end <= first);
        let mut at = 0;
        std::iter::from_fn(move || {
            if at == raw.len() {
                return None;
            }
            let (end, look) = self
                .tokens
                .get(next)
                .map_or((raw.len(), self.looks[0]), |t| ((t.end - first).min(raw.len()), self.looks[t.kind as usize]));
            let slice = &raw[at..end];
            next += 1;
            at = end;
            Some((slice, look))
        })
    }

    /// One token can span any number of rows, soft wraps and fallback
    /// fonts. Use its source byte, independent of the chosen glyphs.
    pub fn paint(&self, line: &mut Line, first: usize) -> crate::Result<()> {
        if self.tokens.is_empty() {
            return Ok(());
        }
        let mut index = self.tokens.partition_point(|t| t.end <= first);
        for run in Arc::make_mut(&mut line.runs) {
            if run.space || run.text.is_empty() {
                continue;
            }
            let at = first + run.text.start;
            // Code runs are placed left to right, including on mirrored pages.
            while self.tokens.get(index).is_some_and(|t| t.end <= at) {
                index += 1;
            }
            let t = self.tokens.get(index).ok_or(crate::Error::InvalidPosition)?;
            run.color = self.looks[t.kind as usize].color;
        }
        Ok(())
    }
}
