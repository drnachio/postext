//! Resolve each proof against its own last child after equation numbering.
//! A generated row participates in the same order as a detached run-in.
use super::{BlockId, BlockKind, Numbering, ParsedChapter, Value};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum EndMark {
    Text { value: Arc<str>, italic: bool },
    Math(&'static str),
}

fn square(mark: &str) -> Option<&'static str> {
    match mark {
        "∎" | "■" | "▪" => Some(r"\blacksquare"),
        "□" | "◻" | "▫" => Some(r"\square"),
        _ => None,
    }
}

fn tagged(tex: &str) -> bool {
    tex.match_indices(r"\tag")
        .any(|(i, name)| !tex[i + name.len()..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))
}

impl Numbering {
    pub(super) fn statement_row(&mut self) -> usize {
        let n = self.generated;
        self.generated += 1;
        n
    }

    pub(super) fn close_statement(
        &mut self,
        chapter: &ParsedChapter,
        start: BlockId,
        end: BlockId,
        style: &Value,
        math: bool,
    ) {
        let Some(value) = style["endMark"].as_str().filter(|s| !s.is_empty()) else { return };
        let command = square(value);
        let mark = match command.filter(|_| math) {
            Some(tex) => EndMark::Math(tex),
            None => EndMark::Text { value: value.into(), italic: style["body"]["italic"] == true },
        };
        let last = BlockId { index: end.index - 1, ..end };
        if last == start {
            if self.counted(start).is_some_and(|s| s.detached.is_some()) {
                self.end_marks.insert(start, mark);
                return;
            }
        } else if let Some(b) = chapter.block(last.index) {
            match &b.kind {
                BlockKind::Paragraph | BlockKind::Quote | BlockKind::ListItem(..) if !b.text.value.is_empty() => {
                    self.end_marks.insert(last, mark);
                    return;
                }
                BlockKind::Math(tex) => {
                    let display = self.tagged(last).unwrap_or(tex);
                    if let Some(symbol) = command
                        && !tagged(display)
                    {
                        self.equations.insert(last, format!(r"{display}\tag*{{${symbol}$}}"));
                        return;
                    }
                }
                _ => {}
            }
        }
        let ordinal = self.statement_row();
        self.closing_rows.insert(end, (ordinal, mark));
    }
}
