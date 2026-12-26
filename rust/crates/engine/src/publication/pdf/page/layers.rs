//! White and varnish as a press lays them.
//!
//! On the press a white goes down first, under everything, and a varnish
//! last, over everything. In a PDF any mark that does not overprint clears
//! each plate that it has no ink for: a picture on a white box takes the
//! white away from under it. So once a page has such a mark after one of
//! those inks, their marks are drawn again at the end, overprinting. That
//! touches no other plate.
use super::super::file::Num;
use super::{Output, Page};
use crate::{Command, Error, LetterInk, Letters, Owner, Result};
use std::fmt::Write;

impl<'a> Output<'a> {
    pub(super) fn layers(&mut self, p: &mut Page<'a>) -> Result<()> {
        let (state, stack) = (std::mem::take(&mut p.state), std::mem::take(&mut p.stack));
        p.data.push_str("/Artifact BMC\n");
        writeln!(p.data, "q 1 0 0 -1 0 {} cm", Num(p.height * self.scale))?;
        self.inks.replay = true;
        let view = self.book.view;
        let drawn = view.paint_for(crate::Medium::Pdf, p.index, None, |cmd| self.layer(p, cmd));
        self.inks.replay = false;
        drawn?;
        p.data.push_str("Q\nEMC\n");
        (p.state, p.stack) = (state, stack);
        Ok(())
    }
    fn layer(&mut self, p: &mut Page<'a>, cmd: Command<'a>) -> Result<()> {
        self.cancel.check()?;
        match cmd {
            Command::Push(g) => {
                self.enter(p, &g)?;
                match g.owner {
                    Owner::Line(_, line) => {
                        p.state.vertical = line.line.writing.vertical();
                        p.units.clear();
                        p.units.extend(line.text().encode_utf16());
                    }
                    Owner::Reading(_, _, part) => {
                        p.state.annotation = true;
                        p.state.vertical = part.line.writing.vertical();
                        p.label.clear();
                        p.label.extend(part.line.text.encode_utf16());
                    }
                    Owner::Chip(chip, run) => {
                        // A field paints its own face over the page.
                        p.state.widget |= chip.field.is_some() && run.span.is_some() && self.target.press.is_none();
                    }
                    Owner::Balloon(paint) => p.state.lettering = Some((paint.letters, 0)),
                    _ => (),
                }
            }
            Command::Pop => {
                p.state = p.stack.pop().ok_or_else(|| Error::Export("unbalanced PDF group".into()))?;
                self.inks.opacity = 1. - p.state.veil;
                p.data.push_str("Q\n");
            }
            Command::Qr(_) => cmd.expand_qr(|part| self.layer(p, part))?,
            Command::Path(shape, brush) => {
                use crate::Brush::{Fill, RoundStroke, Stroke};
                let (Fill(ink, _) | Stroke(ink, _) | RoundStroke(ink, _)) = brush;
                if !p.state.marks && !self.inks.hides(ink) {
                    self.mark(p, shape, brush)?
                }
            }
            Command::Shape(shape) => self.shape(p, shape)?,
            Command::Dashed(d) if !self.inks.hides(d.color) => self.dashed(p, d)?,
            Command::Halo(letters, ink, width) if !self.inks.hides(ink) => self.halo(p, letters, ink, width)?,
            Command::Glyphs(r) => self.layer_letters(p, r)?,
            Command::Equation(ink) => self.equation(p, &ink)?,
            _ => (),
        }
        Ok(())
    }
    fn layer_letters(&mut self, p: &mut Page<'a>, r: Letters<'a>) -> Result<()> {
        if let Some((ink, at)) = p.state.lettering {
            let command = ink.commands().get(at).ok_or(Error::InvalidPosition)?;
            p.state.lettering = Some((ink, at + 1));
            p.units.clear();
            p.units.extend(command.line_text().encode_utf16());
        }
        let shown = match r.ink {
            LetterInk::Hidden => false,
            LetterInk::Filled => !self.inks.hides(r.color),
            LetterInk::Outline { color, hollow, .. } => !self.inks.hides(color) || !hollow && !self.inks.hides(r.color),
        };
        if r.glyphs.is_empty() || p.state.widget || !shown {
            return Ok(());
        }
        let units = if p.state.annotation { &p.label } else { &p.units };
        let vertical = p.state.vertical && r.run.rotation == 0 && !r.run.combined;
        self.paint_detached(&mut p.data, units, r, vertical)
    }
}
