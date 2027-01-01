//! How a run looks to a reader, whatever says so: its own properties, its
//! character style or the style of its paragraph. An editor that keeps no
//! styles writes them on every run, so the properties of a run no longer
//! tell a word made bold from a heading. Its look still does, against the
//! look of the same text as it was written.
use super::{Node, WordDocument, attr, child, enabled, val};

pub(super) const BOLD: u8 = 1;
pub(super) const ITALIC: u8 = 2;
pub(super) const SMALL_CAPS: u8 = 4;
pub(super) const RAISED: u8 = 8;
pub(super) const LOWERED: u8 = 16;
pub(super) const CODE: u8 = 32;
/// Set in capitals, with the letters as typed.
pub(super) const CAPITALS: u8 = 64;
pub(super) const HIDDEN: u8 = 128;
/// The part of a look that Markdown can mark.
pub(super) const MARKS: u8 = 63;

/// What one set of run properties says. A bit outside `says` is left to
/// the style below it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Look {
    says: u8,
    on: u8,
}

fn has(text: &str, words: &[&str]) -> bool {
    let text = text.to_ascii_lowercase();
    words.iter().any(|w| text.contains(w))
}

pub(super) fn monospaced(face: &str) -> bool {
    has(face, &["mono", "courier", "consolas", "menlo", "typewriter"])
}

impl Look {
    pub(super) fn of(run: Node<'_, '_>) -> Self {
        let mut look = Self::default();
        for (name, bit) in
            [("b", BOLD), ("i", ITALIC), ("smallCaps", SMALL_CAPS), ("caps", CAPITALS), ("vanish", HIDDEN)]
        {
            if child(run, name).is_some() {
                look.set(bit, if enabled(run, name) { bit } else { 0 });
            }
        }
        if let Some(value) = val(run, "vertAlign") {
            let on = match value {
                "superscript" => RAISED,
                "subscript" => LOWERED,
                _ => 0,
            };
            look.set(RAISED | LOWERED, on);
        }
        if let Some(face) = child(run, "rFonts").and_then(|f| attr(f, "ascii").or_else(|| attr(f, "hAnsi"))) {
            let mono = monospaced(face);
            look.set(CODE, if mono { CODE } else { 0 });
        }
        look
    }
    /// The look of a style, which can mark code by its name alone.
    pub(super) fn of_style(id: &str, run: Option<Node<'_, '_>>) -> Self {
        let mut look = run.map(Self::of).unwrap_or_default();
        if has(id, &["code", "verbatim"]) {
            look.set(CODE, CODE);
        }
        look
    }
    fn set(&mut self, bits: u8, on: u8) {
        self.says |= bits;
        self.on = self.on & !bits | on;
    }
    pub(super) fn under(self, top: Self) -> Self {
        Self { says: self.says | top.says, on: self.on & !top.says | top.on }
    }
    pub(super) fn bits(self) -> u8 {
        self.on
    }
}

impl WordDocument {
    fn style_look(&self, id: &str) -> Look {
        let own: Vec<_> = self.chain(id).map(|s| s.look).collect();
        own.into_iter().rev().fold(Look::default(), Look::under)
    }
    /// What the paragraphs of a style give to their runs.
    pub(super) fn paragraph_look(&self, style: &str) -> Look {
        self.default_look.under(self.style_look(if style.is_empty() { &self.default_style } else { style }))
    }
    pub(super) fn run_look(&self, paragraph: Look, run: Option<Node<'_, '_>>) -> Look {
        let Some(run) = run else {
            return paragraph;
        };
        let style = val(run, "rStyle").map(|id| self.style_look(id)).unwrap_or_default();
        paragraph.under(style).under(Look::of(run))
    }
}
