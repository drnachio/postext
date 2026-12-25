//! Physical panel art is clipped independently of the uncut lettering.
//! Foreground cut-outs and sound effects intentionally cross cell edges.
use super::{Brush, Color, Command, Error, Group, Owner, Path, Result, Stream, Transform, Winding};
use crate::{
    Comic, Dashed,
    comics::{
        Role,
        lettering::{LetterPaint, sheet::PlacedBalloon},
    },
    vdt::Image,
};

fn colour(value: &str) -> Result<Color> {
    Color::from_hex(value).ok_or_else(|| Error::Layout(format!("invalid comic ink {value}")))
}

impl<'a> Stream<'a, '_> {
    fn comic_picture(&mut self, image: &'a Image, placement: crate::comics::ArtBox) -> Result<()> {
        if image.bounds.width <= 0. || image.bounds.height <= 0. {
            return Ok(());
        }
        if !placement.mirrored {
            return (self.send)(Command::Image(image));
        }
        let mut group = Group::new(Owner::ImageCrop);
        let b = placement.bounds;
        group.transform = Transform([-1., 0., 0., 1., b.right(), b.y]);
        (self.send)(Command::Push(group))?;
        (self.send)(Command::Image(image))?;
        (self.send)(Command::Pop)
    }

    pub(super) fn comic(&mut self, board: &'a Comic, mapping: Transform) -> Result<()> {
        let drawings = board.drawings()?;
        let panels = &board.sheet().panels;
        for (panel, art) in panels.iter().zip(drawings) {
            if !self.visible.intersects(mapping.bounds(panel.bounds.expand(panel.border_width * 2.))) {
                continue;
            }
            (self.send)(Command::Push(Group::new(Owner::ComicPanel(panel))))?;
            (self.send)(Command::Push(Group::new(Owner::ContourClip(&art.paths.clip))))?;
            if let Some(s) = panel.background.as_deref() {
                self.fill(panel.bounds, colour(s)?)?;
            }
            if let (Some(image), Some(src)) = (&art.art, &panel.art) {
                self.comic_picture(image, src.placement)?;
            }
            (self.send)(Command::Pop)?;
            if let Some(border) = &art.paths.border {
                let brush = Brush::RoundStroke(colour(&panel.border_color)?, panel.border_width);
                (self.send)(Command::Path(Path::Contours(border), brush))?;
            }
            (self.send)(Command::Pop)?;
        }
        if let Some(text) = board.panel_text().filter(|t| t.frames.iter().any(|f| f.panel.is_some())) {
            let mut group = Group::new(Owner::Decoration);
            group.transform = Transform::translation(board.strip().map_or(crate::Point::ZERO, |s| s.offset));
            (self.send)(Command::Push(group))?;
            for frame in text.frames.iter() {
                self.panel(frame)?;
            }
            (self.send)(Command::Pop)?;
        }
        for (panel, art) in panels.iter().zip(drawings) {
            if let (Some(image), Some(src)) = (&art.overlay, &panel.overlay)
                && self.visible.intersects(mapping.bounds(src.placement.bounds))
            {
                (self.send)(Command::Push(Group::new(Owner::ComicOverlay(panel))))?;
                self.comic_picture(image, src.placement)?;
                (self.send)(Command::Pop)?;
            }
        }
        // A joined group stores its compound outline on its leading
        // balloon. Stable order within the two passes retains that join.
        for sound in [false, true] {
            for (placed, ink) in board.balloons() {
                if (placed.balloon.role == Role::Sound) == sound
                    && (self.visible.intersects(mapping.bounds(placed.bounds()))
                        || self.visible.intersects(mapping.bounds(placed.paint_bounds(ink))))
                {
                    self.balloon(board, placed, ink)?;
                }
            }
        }
        Ok(())
    }

    fn balloon(&mut self, board: &'a Comic, placed: PlacedBalloon<'a>, ink: &'a LetterPaint) -> Result<()> {
        let b = placed.balloon;
        let s = &b.style;
        let mut group = Group::new(Owner::Balloon(crate::BalloonInk {
            board,
            panel: placed.panel,
            index: placed.index,
            letters: ink,
        }));
        group.transform = placed.transform();
        (self.send)(Command::Push(group))?;
        if let Some(shape) = &b.shape {
            let path = Path::Contours(&shape.path);
            let fill = (!s.fill.is_empty()).then(|| colour(&s.fill)).transpose()?;
            let w = s.stroke_width;
            if w > 0. && !s.stroke.is_empty() {
                let stroke = colour(&s.stroke)?;
                let round = |ink, width| Command::Path(path, Brush::RoundStroke(ink, width));
                if let Some(gap) = shape.double_gap {
                    (self.send)(round(stroke, 2. * (2. * w + gap)))?;
                    if let Some(fill) = fill {
                        (self.send)(round(fill, 2. * (w + gap)))?;
                    }
                }
                if let Some(pattern) = shape.dash.as_deref().filter(|d| !d.is_empty()) {
                    if let Some(fill) = fill {
                        (self.send)(round(fill, 3. * w))?;
                    }
                    (self.send)(Command::Dashed(Dashed {
                        path: &shape.path,
                        color: stroke,
                        width: 2. * w,
                        pattern,
                        factor: 2.,
                    }))?;
                } else {
                    (self.send)(round(stroke, 2. * w))?;
                }
            }
            if let Some(fill) = fill {
                (self.send)(Command::Path(path, Brush::Fill(fill, Winding::NonZero)))?;
            }
        }
        let fonts = self.view.fonts();
        let letters = |i| ink.letters(fonts, i).ok_or(Error::InvalidPosition);
        if s.outline.halo > 0. {
            let ground = colour(s.halo_color.as_deref().unwrap_or("#ffffff"))?;
            for i in 0..ink.commands().len() {
                (self.send)(Command::Halo(letters(i)?, ground, 2. * s.outline.halo))?;
            }
        }
        for i in 0..ink.commands().len() {
            (self.send)(Command::Glyphs(letters(i)?))?;
        }
        (self.send)(Command::Pop)
    }
}
