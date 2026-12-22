//! Physical views into an immutable composition. Geometry remains in
//! sheet coordinates until the caller requests a translated point or path.
use super::super::{
    geometry::translate,
    panel::{Balloon, LetterConflict},
};
use super::{Lettered, SheetText};
use crate::{
    PathElement, Point, Rect,
    comics::{PanelBox, Sheet, Side, Spread},
};

/// Lettering on a physical page. A strip may be translated more than
/// once during pagination without remeasuring text or copying a path.
#[derive(Clone, Copy, Debug)]
pub struct LetteringView<'a> {
    text: &'a SheetText,
    whole: &'a Sheet,
    cut: Option<(Side, f64)>,
    by: Point,
}

/// Borrowed balloon on a page. Add [`Self::offset`] to the original
/// text and reading origins or apply it as one display transform.
#[derive(Clone, Copy, Debug)]
pub struct PlacedBalloon<'a> {
    /// Panel owning the original text and source offsets.
    pub panel: &'a Lettered,
    /// Position in [`Lettered::balloons`].
    pub index: usize,
    /// Untranslated, fully composed lettering.
    pub balloon: &'a Balloon,
    /// Total translation from the uncut page to this physical view.
    pub offset: Point,
}

impl PlacedBalloon<'_> {
    /// Rotate clockwise and lean the balloon about the centre of its
    /// projected bounds. This maps physical page coordinates to the
    /// visible result, after moving the uncut art by [Self::offset].
    pub fn effect(self) -> crate::Transform {
        use super::super::angle;
        if self.balloon.rotate == 0. && self.balloon.skew == 0. {
            return crate::Transform::IDENTITY;
        }
        let rotate = self.balloon.rotate * std::f64::consts::PI / 180.;
        let skew = self.balloon.skew * std::f64::consts::PI / 180.;
        let a = angle::cos(rotate);
        let b = angle::sin(rotate);
        let t = angle::skew_tan(skew);
        let c = -t * a - b;
        let d = a - t * b;
        let p = self.bounds().center();
        crate::Transform([a, b, c, d, p.x - (a * p.x + c * p.y), p.y - (b * p.x + d * p.y)])
    }
    /// Transform from uncut board coordinates to this physical view,
    /// including the artistic lean and rotation.
    pub fn transform(self) -> crate::Transform {
        crate::Transform::translation(self.offset).then(self.effect())
    }
    /// Conservative ink bounds in page pixels, including the control
    /// hull of a joined outline, tail, double stroke, halo and glyphs.
    /// Pass the ink paired with this balloon by [crate::Comic::balloons].
    pub fn paint_bounds(self, ink: &super::super::LetterPaint) -> Rect {
        use PathElement::{Close, Cubic, Line, Move, Quad};
        let b = self.balloon;
        let mut area = b.bounds;
        if let Some(shape) = &b.shape {
            let mut include = |p: Point| area = area.union(Rect::new(p.x, p.y, 0., 0.));
            for &op in &shape.path {
                match op {
                    Move(p) | Line(p) => include(p),
                    Quad(a, p) => {
                        include(a);
                        include(p);
                    }
                    Cubic(a, c, p) => {
                        include(a);
                        include(c);
                        include(p);
                    }
                    Close => {}
                }
            }
            let width = b.style.stroke_width;
            let edge = shape.double_gap.map_or(width * 1.5, |gap| 2. * width + gap);
            area = area.expand(edge.max(0.));
        }
        if let Some(actual) = ink.ink_bounds() {
            area = area.union(actual.expand(b.style.outline.halo));
        }
        self.transform().bounds(area)
    }
    /// Physical bounds in page pixels.
    pub fn bounds(self) -> Rect {
        self.balloon.bounds.translate(self.offset)
    }
    /// Physical tail tip, if one was drawn.
    pub fn tail_tip(self) -> Option<Point> {
        self.balloon.tail_tip.map(|p| p + self.offset)
    }
    /// Full precision path elements with the view's translation applied.
    /// No intermediate SVG or vertex buffer is constructed.
    pub fn path(&self) -> impl Iterator<Item = PathElement> + '_ {
        self.balloon.shape.iter().flat_map(|s| &s.path).map(|&op| translate(op, self.offset))
    }
}

impl SheetText {
    /// All ink on the original sheet or in a strip's local coordinates.
    pub fn view<'a>(&'a self, sheet: &'a Sheet) -> LetteringView<'a> {
        LetteringView { text: self, whole: sheet, cut: None, by: Point::new(0., 0.) }
    }
    /// Project the original lettering onto one side. The body centre
    /// determines the balloon's side. The panel centre determines which
    /// page gets its warnings. Neither is duplicated across the spine.
    pub fn side<'a>(&'a self, spread: &'a Spread, side: Side) -> LetteringView<'a> {
        let dx = if side == Side::Right { spread.right.frame.x - spread.spine } else { 0. };
        LetteringView { cut: Some((side, spread.spine)), by: Point::new(dx, 0.), ..self.view(&spread.whole) }
    }
}

impl<'a> LetteringView<'a> {
    /// Apply a final translation, for example the position of a float.
    #[must_use]
    pub fn translated(mut self, by: Point) -> Self {
        self.by = self.by + by;
        self
    }
    fn visible(self, bounds: Rect) -> bool {
        self.cut.is_none_or(|(side, x)| (bounds.center().x < x) == (side == Side::Left))
    }
    /// Owning panel in the original frame, even when clipped by the spine.
    pub fn owner(self, index: usize) -> Option<&'a PanelBox> {
        self.whole.panels.get(index).filter(|p| p.index == index)
    }
    pub(crate) fn place(self, panel: &'a Lettered, index: usize) -> PlacedBalloon<'a> {
        PlacedBalloon { panel, index, balloon: &panel.balloons()[index], offset: self.by }
    }
    /// All visible balloons in panel and script order.
    pub fn balloons(self) -> impl Iterator<Item = PlacedBalloon<'a>> + 'a {
        self.text.panels().iter().flat_map(move |panel| {
            panel
                .balloons()
                .iter()
                .enumerate()
                .filter(move |(_, balloon)| self.visible(balloon.bounds))
                .map(move |(index, _)| self.place(panel, index))
        })
    }
    /// Placement diagnostics on this page, with their original panel
    /// and index for [`Lettered::conflict_range`].
    pub fn conflicts(self) -> impl Iterator<Item = (&'a Lettered, usize, &'a LetterConflict)> + 'a {
        self.text
            .panels()
            .iter()
            .filter(move |panel| self.owner(panel.index()).is_some_and(|p| self.visible(p.bounds)))
            .flat_map(|panel| panel.conflicts().iter().enumerate().map(move |(index, c)| (panel, index, c)))
    }
}
