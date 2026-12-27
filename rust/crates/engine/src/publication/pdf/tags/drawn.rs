//! The words that stand on pictures: the balloons of a comic and the labels
//! of a figure.
use super::{super::file::utf16, Tags};
use crate::{Diagnostic, Result};
use std::fmt::Write;

impl Tags {
    // Allocate structure in panel reading order. Paint order moves
    // foreground images and effects above the remaining panel content.
    pub(super) fn comic(
        &mut self,
        item: usize,
        root: usize,
        board: &crate::Comic,
        log: &mut Vec<Diagnostic>,
    ) -> Result<()> {
        for entry in board.reading_order() {
            match entry {
                crate::ComicReading::Illustration(panel) => {
                    let figure = self.child(Some(root), "Figure");
                    let alt = panel.alternative();
                    if matches!(alt, std::borrow::Cow::Owned(_)) {
                        log.push(Diagnostic::warning(
                            "pdfMissingAlt",
                            format!("using a label for comic panel {}", panel.index + 1),
                        ));
                    }
                    write!(self.nodes[figure].attrs, " /Alt <FEFF{}>", utf16(&alt))?;
                    self.panels.insert((item, panel.index), figure);
                }
                crate::ComicReading::Balloon(p, _) => {
                    let text = p.balloon.plain_text();
                    if text.is_empty() {
                        continue;
                    }
                    let para = self.child(Some(root), "P");
                    // Readers turn round a replacement of several words from
                    // right to left, so those are read from their glyphs.
                    let rtl = |c| matches!(postext_bidi::class_code(c as u32), postext_bidi::R | postext_bidi::AL);
                    let glyphs = p.balloon.role != crate::comics::Role::Sound && text.chars().any(rtl);
                    let node = if glyphs { para } else { self.actual(Some(para), &text, "").unwrap() };
                    self.balloons.insert((item, p.panel.index(), p.index), node);
                }
            }
        }
        Ok(())
    }
    /// The words on a picture are read after it, in the order of the
    /// figure. A key is a list with an item for each row.
    pub(super) fn picture(&mut self, item: usize, parent: usize, img: &crate::vdt::Image) {
        let Some(labels) = img.labels.as_deref().filter(|l| !l.items.is_empty()) else { return };
        let group = self.child(Some(parent), "Div");
        for label in labels.items.iter() {
            if !label.legend {
                let node = self.child(Some(group), "P");
                self.picture_labels.insert((item, label.index, 0), node);
                continue;
            }
            let list = self.child(Some(group), "L");
            self.nodes[list].attrs = " /A << /O /List /ListNumbering /None >>".into();
            for row in 0..label.lines.len() {
                let entry = self.child(Some(list), "LI");
                let body = self.child(Some(entry), "LBody");
                self.picture_labels.insert((item, label.index, row), body);
            }
        }
    }
}
