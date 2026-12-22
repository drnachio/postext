//! Draw controls in the frame that owns the visible poster. The matrix
//! stays compact on the VDT. Only a requested page emits module runs.
use super::{Brush, Command, Group, Owner, Path, Stream, Winding};
use crate::{
    Point, Result, Transform,
    vdt::{Image, PlayShape, Video},
};

impl<'a> Stream<'a, '_> {
    pub(super) fn video(&mut self, img: &'a Image, video: &'a Video, mapping: Transform) -> Result<()> {
        (self.send)(Command::Push(Group::new(Owner::Video(img))))?;
        if img.file.is_some() || img.svg.is_some() {
            self.poster(img)?;
        } else {
            self.fill(img.bounds, crate::Color::rgb(31, 31, 31))?;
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
            self.controls(video)?;
            (self.send)(Command::Pop)?;
        }
        (self.send)(Command::Pop)
    }

    fn controls(&mut self, video: &'a Video) -> Result<()> {
        if let Some(mark) = &video.play_mark {
            let bg = mark.background_ink();
            if !mark.plate.is_empty() {
                (self.send)(Command::Path(Path::Contours(&mark.plate), Brush::Fill(bg, Winding::NonZero)))?;
            }
            let triangle = Path::Contours(&mark.arrow);
            (self.send)(Command::Path(triangle, Brush::Fill(mark.color.color, Winding::NonZero)))?;
            if mark.shape == PlayShape::Triangle {
                (self.send)(Command::Path(triangle, Brush::RoundStroke(bg, mark.rect.height * 0.08)))?;
            }
        }
        if let Some(qr) = &video.qr {
            let plate = if qr.plate.is_empty() { Path::Rect(qr.rect) } else { Path::Contours(&qr.plate) };
            (self.send)(Command::Path(plate, Brush::Fill(qr.background.color, Winding::NonZero)))?;
            let at = Point::new(qr.rect.x, qr.rect.y);
            for rect in qr.runs() {
                self.fill(rect.translate(at), qr.color.color)?;
            }
        }
        Ok(())
    }
}
