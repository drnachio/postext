//! Borrowed QR drawing commands for vector, texture and CPU consumers.
use super::{Brush, Command, DisplayList, Path, Winding};
use crate::{
    Color, Point, Rect,
    media::qr::Symbol,
    vdt::{NoteCode, VideoQr},
};

/// Positioned ink of one QR symbol. The caller's group supplies any
/// rotation, reflection correction and other page transforms. The light
/// background and quiet plate are separate vector commands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QrInk<'a> {
    /// Borrowed packed bits, with no row or per-rectangle allocation.
    pub symbol: &'a Symbol,
    /// Top left of the plate before the quiet margin.
    pub origin: Point,
    /// Number of clear modules on each side.
    pub quiet_zone: u8,
    /// Pitch in layout pixels. Preserve fractional coordinates.
    pub module_size: f64,
    /// Colour of every dark module.
    pub color: Color,
}

impl<'a> QrInk<'a> {
    /// Horizontal runs in the current drawing group's coordinates.
    pub fn rectangles(self) -> impl Iterator<Item = Rect> + 'a {
        let m = self.module_size;
        let off = f64::from(self.quiet_zone) * m;
        self.symbol.runs().map(move |run| {
            Rect::new(off + run.x as f64 * m, off + run.y as f64 * m, run.width as f64 * m, m).translate(self.origin)
        })
    }

    /// Expand to the ordinary vector primitives, stopping at the first
    /// visitor error. Native backends can also use the matrix directly.
    pub fn paths<E>(self, mut visit: impl FnMut(Path<'a>, Brush) -> Result<(), E>) -> Result<(), E> {
        if self.color.a != 0 {
            let brush = Brush::Fill(self.color, Winding::NonZero);
            for rect in self.rectangles() {
                visit(Path::Rect(rect), brush)?;
            }
        }
        Ok(())
    }
}

impl NoteCode {
    /// Dark modules, with the note's top left corner at `note`.
    pub fn ink(&self, note: Point) -> QrInk<'_> {
        QrInk {
            symbol: &self.symbol,
            origin: note + Point::new(self.offset, 0.),
            quiet_zone: self.quiet_zone,
            module_size: self.module_size,
            color: self.color,
        }
    }
}

impl VideoQr {
    /// Dark modules relative to the poster's visible top left.
    pub fn ink(&self) -> QrInk<'_> {
        QrInk {
            symbol: &self.symbol,
            origin: self.rect.origin(),
            quiet_zone: self.quiet_zone,
            module_size: self.module_size,
            color: self.color.color,
        }
    }
}

impl<'a> Command<'a> {
    /// Emit this command, expanding a QR into rectangle fills for
    /// renderers that use only the general vector operations.
    pub fn expand_qr<E>(self, mut visit: impl FnMut(Self) -> Result<(), E>) -> Result<(), E> {
        if let Command::Qr(ink) = self {
            ink.paths(|path, brush| visit(Command::Path(path, brush)))
        } else {
            visit(self)
        }
    }
}

impl<'a> DisplayList<'a> {
    /// Replay with a sequence of vector fills in place of each QR.
    /// No intermediate list is allocated.
    pub fn replay_expanded<E>(&self, mut visit: impl FnMut(Command<'a>) -> Result<(), E>) -> Result<(), E> {
        for &command in &self.commands {
            command.expand_qr(&mut visit)?;
        }
        Ok(())
    }
}
