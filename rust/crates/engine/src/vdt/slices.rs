//! Pictures cut in nine: the corners keep their size and the edges and the
//! middle fill the rest of the box.
use super::Image;
use crate::Rect;
use std::sync::Arc;

/// A side is never filled with more repeats than these.
const MOST: f64 = 200.;
const EPS: f64 = 1e-6;

/// The pieces of a picture that frames a box of any proportions.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageSlices {
    /// The pieces in painting order, each with the part of the picture it
    /// shows. They are placed from the top left corner of the picture.
    pub pieces: Arc<[Image]>,
    /// The insets did not fit.
    pub clamped: Option<SliceClamp>,
}

/// Insets of a picture that are larger than the picture or its box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliceClamp {
    /// The insets of the left and the right did not fit.
    pub across: bool,
    /// The insets of the top and the foot did not fit.
    pub down: bool,
    /// Sum of the two insets on the side where they are most over, in
    /// layout units.
    pub insets: f64,
    /// The room they had there.
    pub room: f64,
}

/// How the pieces between the corners fill their place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Filling {
    Stretch,
    Repeat,
    Empty,
}

pub(crate) struct Cut {
    /// Size of the picture in layout units.
    pub natural: (f64, f64),
    /// Top, right, bottom and left.
    pub insets: [f64; 4],
    pub edges: Filling,
    pub center: Filling,
}

/// One direction of the cut.
struct Axis {
    natural: f64,
    room: f64,
    /// Insets in the picture and in the box.
    source: [f64; 2],
    placed: [f64; 2],
    /// The sum asked for and the least room it had.
    over: Option<(f64, f64)>,
}

/// Part of the picture as fractions and its place in the box.
struct Run {
    from: f64,
    share: f64,
    at: f64,
    length: f64,
}

impl Axis {
    fn new(natural: f64, room: f64, insets: [f64; 2]) -> Self {
        let insets = insets.map(|v| if v.is_finite() { v.max(0.) } else { 0. });
        let asked = insets[0] + insets[1];
        let mut over = None;
        let mut fit = |pair: [f64; 2], limit: f64| {
            let sum = pair[0] + pair[1];
            if sum <= limit + EPS {
                return pair;
            }
            over = Some((asked, over.map_or(limit, |(_, least): (f64, f64)| least.min(limit))));
            pair.map(|v| v * limit / sum)
        };
        let source = fit(insets, natural);
        let placed = fit(source, room);
        Self { natural, room, source, placed, over }
    }
    fn runs(&self, part: usize, filling: Filling) -> Vec<Run> {
        let ([a, b], [x, y]) = (self.source, self.placed);
        let (from, to, at, end) = match part {
            0 => (0., a, 0., x),
            1 => (a, self.natural - b, x, self.room - y),
            _ => (self.natural - b, self.natural, self.room - y, self.room),
        };
        let (span, length) = (to - from, end - at);
        if length <= EPS || span / self.natural <= EPS {
            return vec![];
        }
        let step = if filling == Filling::Repeat && part == 1 && span > EPS { span.max(length / MOST) } else { length };
        let mut runs = vec![];
        let mut pos = at;
        while pos < end - EPS {
            let take = step.min(end - pos);
            let share = span / self.natural * take / step;
            runs.push(Run { from: from / self.natural, share, at: pos, length: take });
            pos += take;
        }
        runs
    }
}

impl Cut {
    /// The pieces of `image` for its bounds.
    pub fn slices(&self, image: &Image) -> ImageSlices {
        let [top, right, bottom, left] = self.insets;
        let across = Axis::new(self.natural.0, image.bounds.width, [left, right]);
        let down = Axis::new(self.natural.1, image.bounds.height, [top, bottom]);
        let shown = image.crop.unwrap_or(Rect::new(0., 0., 1., 1.));
        let mut pieces = vec![];
        for row in 0..3 {
            for column in 0..3 {
                let filling = if (row, column) == (1, 1) { self.center } else { self.edges };
                if filling == Filling::Empty {
                    continue;
                }
                let columns = across.runs(column, filling);
                for y in down.runs(row, filling) {
                    pieces.extend(columns.iter().map(|x| Image {
                        bounds: Rect::new(x.at, y.at, x.length, y.length),
                        crop: Some(Rect::new(
                            shown.x + x.from * shown.width,
                            shown.y + y.from * shown.height,
                            x.share * shown.width,
                            y.share * shown.height,
                        )),
                        slices: None,
                        labels: None,
                        tint: None,
                        ..image.clone()
                    }));
                }
            }
        }
        // One description is enough.
        for p in pieces.iter_mut().skip(1) {
            (p.decorative, p.alt) = (true, Arc::default());
        }
        let worst =
            [across.over, down.over].into_iter().flatten().reduce(|a, b| if b.0 - b.1 > a.0 - a.1 { b } else { a });
        let clamped = worst.map(|(insets, room)| SliceClamp {
            across: across.over.is_some(),
            down: down.over.is_some(),
            insets,
            room,
        });
        ImageSlices { pieces: pieces.into(), clamped }
    }
}

impl Image {
    /// The pictures to place in a document whose pictures are objects of
    /// their own: its pieces, unless they are too many, or itself.
    pub(crate) fn parts(&self) -> Vec<std::borrow::Cow<'_, Image>> {
        use std::borrow::Cow;
        match &self.slices {
            Some(s) if (1..=64).contains(&s.pieces.len()) => {
                let at = self.bounds.origin();
                let place = |p: &Image| Cow::Owned(Image { bounds: p.bounds.translate(at), ..p.clone() });
                s.pieces.iter().map(place).collect()
            }
            _ => vec![Cow::Borrowed(self)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(size: (f64, f64)) -> Image {
        Image {
            id: "frame".into(),
            file: Some("frame.png".into()),
            video: None,
            diagram: None,
            svg: None,
            bounds: Rect::new(7., 9., size.0, size.1),
            alt: Arc::default(),
            decorative: true,
            crop: None,
            intrinsic: None,
            slices: None,
            labels: None,
            tint: None,
        }
    }
    fn cut(size: (f64, f64), insets: [f64; 4], edges: Filling, center: Filling) -> ImageSlices {
        Cut { natural: (100., 50.), insets, edges, center }.slices(&image(size))
    }

    #[test]
    fn corners_keep_their_size() {
        let s = cut((300., 200.), [10.; 4], Filling::Stretch, Filling::Stretch);
        assert_eq!(s.pieces.len(), 9);
        assert_eq!(s.clamped, None);
        assert_eq!(s.pieces[0].bounds, Rect::new(0., 0., 10., 10.));
        assert_eq!(s.pieces[0].crop, Some(Rect::new(0., 0., 0.1, 0.2)));
        assert_eq!(s.pieces[4].bounds, Rect::new(10., 10., 280., 180.));
        assert_eq!(s.pieces[8].bounds, Rect::new(290., 190., 10., 10.));
    }

    #[test]
    fn one_piece_speaks_for_the_picture() {
        let whole = Image { alt: "A gilded frame".into(), decorative: false, ..image((300., 200.)) };
        let cut = Cut { natural: (100., 50.), insets: [10.; 4], edges: Filling::Stretch, center: Filling::Stretch };
        let s = cut.slices(&whole);
        assert_eq!(&*s.pieces[0].alt, "A gilded frame");
        assert!(!s.pieces[0].decorative && s.pieces[1..].iter().all(|p| p.decorative && p.alt.is_empty()));
    }

    #[test]
    fn edges_repeat_and_the_last_piece_is_cut() {
        let s = cut((220., 50.), [10.; 4], Filling::Repeat, Filling::Empty);
        // Three repeats of 80 along each long side, one of 30 down.
        let top: Vec<_> = s.pieces.iter().filter(|p| p.bounds.y == 0.).map(|p| p.bounds.width).collect();
        assert_eq!(top, [10., 80., 80., 40., 10.]);
        assert_eq!(s.pieces.len(), 12);
        assert!((s.pieces[3].crop.unwrap().width - 0.4).abs() < 1e-9);
    }

    #[test]
    fn insets_that_do_not_fit_shrink_together() {
        let s = cut((30., 200.), [10., 40., 10., 20.], Filling::Stretch, Filling::Stretch);
        let clamp = s.clamped.unwrap();
        assert_eq!((clamp.across, clamp.down, clamp.insets, clamp.room), (true, false, 60., 30.));
        assert_eq!(s.pieces[0].bounds.width, 10.);
        assert_eq!(s.pieces[1].bounds.width, 20.);
    }
}
