//! Two physical pages projected from a single split and picture fit.
use super::{
    Direction, Divider, FrameLayout, Leaf, PanelBox, Picture, Script, Sheet,
    polygon::{HalfPlane, hull},
    polygon_bounds,
};
use crate::{Error, Point, Rect, Result};

const OVERRUN: f64 = 1.;

/// A physical page of a spread, independent of reading order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    /// Lower horizontal coordinates.
    Left,
    /// Higher horizontal coordinates.
    Right,
}

/// Reusable geometry for publishing one script across a page pair.
#[derive(Clone, Debug)]
pub struct SpreadLayout {
    board: FrameLayout,
    spine: f64,
    shift: f64,
    left_width: f64,
    right_x: f64,
    leaves: [Option<Leaf>; 2],
}

/// One uncut composition and its physical projections. Only the two
/// physical sheets contribute warnings and page numbers to a publication.
#[derive(Clone, Debug, PartialEq)]
pub struct Spread {
    /// Grid before clipping. Use this for editing split handles.
    pub whole: Sheet,
    /// Physical left page, in local page coordinates.
    pub left: Sheet,
    /// Physical right page, in local page coordinates.
    pub right: Sheet,
    /// X coordinate of the spine on the uncut page.
    pub spine: f64,
    /// Rectangle reserved for binding when placing lettering.
    pub avoid: Rect,
}

impl SpreadLayout {
    /// Combine two resolved pages from the same publication. Supply the
    /// width of the entire left sheet, including untrimmed paper. The
    /// left page determines drawing styles and effective density.
    pub fn new(mut left: FrameLayout, right: &FrameLayout, left_width: f64) -> Result<Self> {
        let spine = left.trim.right();
        let shift = spine - right.trim.x;
        let leaves = [left.leaf.take(), right.leaf];
        let span = |a: Rect, b: Rect| {
            let y = a.y.min(b.y);
            Rect::new(a.x, y, shift + b.x + b.width - a.x, a.bottom().max(b.bottom()) - y)
        };
        left.frame = span(left.frame, right.frame);
        left.trim = span(left.trim, right.trim);
        left.bleed = span(left.bleed, right.bleed);
        if !left_width.is_finite()
            || left_width <= 0.
            || !shift.is_finite()
            || !left.trim.is_valid()
            || !left.frame.is_valid()
            || !left.bleed.is_valid()
            || leaves[0].is_some() != leaves[1].is_some()
        {
            return Err(Error::Layout("invalid comic spread".into()));
        }
        Ok(Self { board: left, spine, shift, left_width, right_x: right.trim.x, leaves })
    }

    /// The uncut frame and its artwork settings.
    pub fn board(&self) -> &FrameLayout {
        &self.board
    }

    /// Avoid the central eight millimetres of the uncut frame.
    pub fn avoid(&self) -> Rect {
        let band = (8. / 25.4) * self.board.dpi;
        let frame = self.board.frame;
        Rect::new(self.spine - band / 2., frame.y - 1., band, frame.height + 2.)
    }

    /// Compose one physical spread. A page may be previewed as a spread
    /// even if its script has no explicit spread attribute.
    pub fn layout(&self, source: &Script, fence: usize, lookup: impl FnMut(&str) -> Option<Picture>) -> Result<Spread> {
        let whole = self.board.layout(source, fence, lookup)?;
        let left = self.project(&whole, Side::Left);
        let right = self.project(&whole, Side::Right);
        Ok(Spread { whole, left, right, spine: self.spine, avoid: self.avoid() })
    }

    fn project(&self, whole: &Sheet, side: Side) -> Sheet {
        let f = whole.frame;
        let (x, width, cut, dx, leaf) = match side {
            Side::Left => (f.x, self.spine - f.x, self.left_width + OVERRUN, 0., self.leaves[0]),
            Side::Right => (self.right_x, f.right() - self.spine, self.shift - OVERRUN, -self.shift, self.leaves[1]),
        };
        let mut scratch = Vec::new();
        let mut panels = Vec::new();
        for p in &whole.panels {
            if let Some(mut piece) = panel_piece(p, side, cut, &mut scratch) {
                if dx != 0. {
                    piece.translate(Point::new(dx, 0.));
                }
                panels.push(piece);
            }
        }
        let dividers = whole
            .dividers
            .iter()
            .filter_map(|line| {
                let mut line = clip_divider(line, side, self.spine)?;
                if dx != 0. {
                    line.translate(Point::new(dx, 0.));
                }
                Some(line)
            })
            .collect();
        let warnings = whole
            .warnings
            .iter()
            .filter(|w| {
                let right = whole.panels.get(w.panel).is_some_and(|p| p.bounds.x + p.bounds.width / 2. >= self.spine);
                right == (side == Side::Right)
            })
            .cloned()
            .collect();
        Sheet {
            fence: whole.fence,
            frame: Rect::new(x, f.y, width.max(0.), f.height),
            direction: whole.direction,
            side: Some(side),
            leaf,
            dpi: whole.dpi,
            length: whole.length,
            split: whole.split.clone(),
            panels,
            dividers,
            warnings,
        }
    }
}

fn panel_piece(p: &PanelBox, side: Side, at: f64, scratch: &mut Vec<Point>) -> Option<PanelBox> {
    let sign = match side {
        Side::Left if p.bounds.right() <= at => return Some(p.clone()),
        Side::Right if p.bounds.x >= at => return Some(p.clone()),
        Side::Left if p.bounds.x > at => return None,
        Side::Right if p.bounds.right() < at => return None,
        Side::Left => 1.,
        Side::Right => -1.,
    };
    let mut piece = p.clone();
    HalfPlane { normal: Point::new(sign, 0.), limit: sign * at }.clip(&mut piece.polygon, scratch);
    if piece.polygon.len() < 3 {
        return None;
    }
    piece.bounds = polygon_bounds(&piece.polygon);
    piece.radius = 0.;
    (piece.bounds.width >= 0.5 && piece.bounds.height >= 0.5).then_some(piece)
}

fn clip_divider(line: &Divider, side: Side, spine: f64) -> Option<Divider> {
    let [a, b] = line.segment;
    let dx = b.x - a.x;
    let (min, max) = match side {
        Side::Left => (f64::NEG_INFINITY, spine),
        Side::Right => (spine, f64::INFINITY),
    };
    let (mut t0, mut t1) = (0_f64, 1_f64);
    if dx.abs() < 1e-9 {
        if a.x < min - 0.01 || a.x > max + 0.01 {
            return None;
        }
    } else {
        let x = (min - a.x) / dx;
        let y = (max - a.x) / dx;
        t0 = t0.max(x.min(y));
        t1 = t1.min(x.max(y));
        if t1 - t0 <= 1e-6 {
            return None;
        }
    }
    let at = |t: f64| Point::new(a.x + t * dx, a.y + t * (b.y - a.y));
    Some(Divider { segment: [at(t0), at(t1)], ..line.clone() })
}

impl Sheet {
    /// Two halves are partners if they represent opposite sides at
    /// the same absolute source position. Both offsets use UTF-16.
    pub fn is_partner(&self, start: usize, other: &Self, other_start: usize) -> bool {
        self.side.is_some() && other.side.is_some() && self.side != other.side && start == other_start
    }

    /// A crossing panel is continued only on its second page in reading order.
    pub fn continues(&self, panel: &PanelBox) -> bool {
        match (self.side, self.direction) {
            (Some(Side::Left), Direction::Rtl) => panel.bounds.right() > self.frame.right() + 0.25,
            (Some(Side::Right), Direction::Ltr) => panel.bounds.x < self.frame.x - 0.25,
            _ => false,
        }
    }

    /// Gutter reserved for lettering in the physical page's coordinate system.
    pub fn gutter(&self, height: f64) -> Option<Rect> {
        let half = (4. / 25.4) * self.dpi;
        let x = match self.side? {
            Side::Left => self.frame.right() - half,
            Side::Right => self.frame.x - 2. * OVERRUN,
        };
        Some(Rect::new(x, 0., half + 2. * OVERRUN, height))
    }
}

impl Spread {
    /// Frame descriptors retained by the 1.x joined interchange view.
    /// They are clipped to the left sheet and can omit right-only panels.
    /// Use [Self::whole] for complete native editing geometry.
    pub fn legacy_frames(&self) -> &[PanelBox] {
        &self.left.panels
    }

    /// Reconstruct the joined 1.x painting surface from physical pieces.
    /// This differs from [Self::whole] for dividers and clipped corners.
    pub fn joined(&self) -> Sheet {
        let (l, r) = (&self.left, &self.right);
        let by = Point::new(l.frame.right() - r.frame.x, 0.);
        let moved = r.frame.translate(by);
        let frame =
            Rect::new(l.frame.x, l.frame.y.min(moved.y), moved.right() - l.frame.x, l.frame.height.max(moved.height));
        let mut panels = Vec::with_capacity(self.whole.panels.len());
        let mut right = r.panels.iter().peekable();
        // Both views are ordered by the original panel index even in RTL.
        for p in &l.panels {
            while let Some(q) = right.next_if(|q| q.index < p.index) {
                let mut piece = q.clone();
                piece.translate(by);
                panels.push(piece);
            }
            let mut piece = p.clone();
            if let Some(q) = right.next_if(|q| q.index == p.index) {
                piece.polygon.extend(q.polygon.iter().map(|&v| v + by));
                piece.polygon = hull(piece.polygon);
                piece.bounds = polygon_bounds(&piece.polygon);
                piece.radius = 0.;
            }
            panels.push(piece);
        }
        panels.extend(right.cloned().map(|mut p| {
            p.translate(by);
            p
        }));
        let mut dividers = Vec::with_capacity(l.dividers.len() + r.dividers.len());
        dividers.extend_from_slice(&l.dividers);
        dividers.extend(r.dividers.iter().cloned().map(|mut d| {
            d.translate(by);
            d
        }));
        Sheet {
            fence: l.fence,
            frame,
            direction: l.direction,
            side: None,
            leaf: l.leaf,
            dpi: l.dpi,
            length: l.length,
            split: l.split.clone(),
            panels,
            dividers,
            warnings: self.whole.warnings.clone(),
        }
    }
}
