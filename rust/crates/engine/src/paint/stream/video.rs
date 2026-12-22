//! Draw controls in the frame that owns the visible poster. The matrix
//! stays compact on the VDT. Only a requested page emits module runs.
use super::{Brush, Command, Group, Owner, Path, Stream, Winding};
use crate::{
    Result, Transform,
    vdt::{Image, PlayShape, Video},
};

impl<'a> Stream<'a, '_> {
    pub(super) fn video(&mut self, img: &'a Image, video: &'a Video, mapping: Transform) -> Result<()> {
        (self.send)(Command::Push(Group::new(Owner::Video(img))))?;
        if img.file.is_some() || img.svg.is_some() {
            self.poster(img)?;
        } else {
            self.fill(img.bounds, Video::FALLBACK)?;
        }
        if video.play_mark.is_some() || video.qr.is_some() {
            let mut overlay = Group::new(Owner::VideoOverlay);
            let [a, b, c, d, _, _] = mapping.0;
            let body = img.bounds;
            // Keep printed codes readable on a reflected page. Turns and
            // scales still apply to the entire body.
            overlay.transform = if a * d - b * c < 0. {
                Transform([-1., 0., 0., 1., body.right(), body.y])
            } else {
                Transform::translation(body.origin())
            };
            (self.send)(Command::Push(overlay))?;
            video.plates(|shape, brush| (self.send)(Command::Path(shape, brush)))?;
            if let Some(qr) = &video.qr
                && qr.color.color.a != 0
            {
                (self.send)(Command::Qr(qr.ink()))?;
            }
            (self.send)(Command::Pop)?;
        }
        (self.send)(Command::Pop)
    }
}

impl Video {
    /// Opaque frame used when the author supplied no poster.
    pub const FALLBACK: crate::Color = crate::Color::rgb(31, 31, 31);

    /// Visit the control and QR paths relative to the poster origin in
    /// drawing order. The caller supplies the visible poster or fallback.
    pub fn paint_controls<'a>(&'a self, mut draw: impl FnMut(Path<'a>, Brush) -> Result<()>) -> Result<()> {
        self.plates(&mut draw)?;
        if let Some(qr) = &self.qr {
            qr.ink().paths(draw)?;
        }
        Ok(())
    }

    fn plates<'a>(&'a self, mut draw: impl FnMut(Path<'a>, Brush) -> Result<()>) -> Result<()> {
        if let Some(mark) = &self.play_mark {
            let bg = mark.background_ink();
            if !mark.plate.is_empty() {
                draw(Path::Contours(&mark.plate), Brush::Fill(bg, Winding::NonZero))?;
            }
            let triangle = Path::Contours(&mark.arrow);
            draw(triangle, Brush::Fill(mark.color.color, Winding::NonZero))?;
            if mark.shape == PlayShape::Triangle {
                draw(triangle, Brush::RoundStroke(bg, mark.rect.height * 0.08))?;
            }
        }
        if let Some(qr) = &self.qr {
            let plate = if qr.plate.is_empty() { Path::Rect(qr.rect) } else { Path::Contours(&qr.plate) };
            draw(plate, Brush::Fill(qr.background.color, Winding::NonZero))?;
        }
        Ok(())
    }
}
