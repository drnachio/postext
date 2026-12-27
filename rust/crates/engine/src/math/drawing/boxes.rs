//! Measured boxes and the ink they hold. Dimensions are em of the size the
//! element is set in. Ink transforms are in thousandths and y-up.
use super::*;

/// The character a script or an accent is attached to, seen through the
/// groups that hold nothing else.
#[derive(Clone, Copy)]
pub(super) struct Core {
    pub h: f64,
    pub d: f64,
    pub ic: f64,
    pub sk: f64,
    /// Its size against the size of the box.
    pub scale: f64,
    pub char: bool,
    pub large: bool,
    /// Accents above and below on the way to it.
    pub over: Option<bool>,
    pub under: Option<bool>,
}
#[derive(Default)]
pub(super) struct Boxed {
    pub w: f64,
    pub h: f64,
    pub d: f64,
    /// Space of the atom on both sides.
    pub l: f64,
    pub r: f64,
    pub ic: f64,
    pub sk: f64,
    /// Size against the parent and against the formula.
    pub ratio: f64,
    pub scale: f64,
    /// Shift of a box with a border or a padding at its left.
    pub dx: f64,
    /// A delimiter built out of pieces.
    pub built: bool,
    pub core: Option<Core>,
    /// Labels of the rows of a table, by their height, and the space the
    /// table keeps for them at its left.
    pub labels: Vec<(f64, Boxed)>,
    pub aside: f64,
    pub ink: Vec<Ink>,
}
impl Boxed {
    pub fn empty() -> Self {
        Self { h: f64::NEG_INFINITY, d: f64::NEG_INFINITY, ratio: 1., scale: 1., ..Self::default() }
    }
    pub fn clean(mut self) -> Self {
        for v in [&mut self.w, &mut self.h, &mut self.d] {
            if *v == f64::NEG_INFINITY {
                *v = 0.
            }
        }
        self
    }
    /// Width of the atom with its spaces, in em of the parent.
    pub fn outer(&self) -> f64 {
        (self.w + self.l + self.r) * self.ratio
    }
    pub fn width(&self) -> f64 {
        self.w * self.ratio
    }
    pub fn height(&self) -> f64 {
        self.h * self.ratio
    }
    pub fn depth(&self) -> f64 {
        self.d * self.ratio
    }
    pub fn core(&self) -> Core {
        self.core.unwrap_or(Core {
            h: self.h,
            d: self.d,
            ic: self.ic,
            sk: self.sk,
            scale: 1.,
            char: false,
            large: false,
            over: None,
            under: None,
        })
    }
    /// Grow for a box at a place, without its ink.
    pub fn cover(&mut self, b: &Self, x: f64, y: f64) {
        self.w = self.w.max(x + b.outer());
        self.h = self.h.max(y + b.height());
        self.d = self.d.max(b.depth() - y);
    }
    /// Add the ink of a box, without growing.
    pub fn draw(&mut self, mut b: Self, x: f64, y: f64) {
        let at = Point::new(pos(x + b.dx), pos(y));
        b.transform(at, fixed(b.ratio, 1000.));
        if self.ink.is_empty() {
            self.ink = b.ink;
        } else {
            self.ink.extend(b.ink);
        }
    }
    /// Add a box after the last one.
    pub fn append(&mut self, mut b: Self) {
        let x = self.w;
        let left = b.l * b.ratio;
        if !b.labels.is_empty() {
            self.labels = std::mem::take(&mut b.labels);
            self.aside = x + left
        }
        self.h = self.h.max(b.height());
        self.d = self.d.max(b.depth());
        self.w += b.outer();
        self.draw(b, x + left, 0.)
    }
    // A group follows its children. When travelling backwards the
    // transform at a parent is known before any of its descendants.
    // This preserves the rounding of nested SVG transforms, without
    // repeatedly translating all the ink in a subtree.
    pub fn transform(&mut self, origin: Point, scale: f64) {
        if self.ink.is_empty() || origin == Point::ZERO && scale == 1. {
            return;
        }
        let n = self.ink.len();
        let last = &mut self.ink[n - 1];
        if (n == 1 || matches!(last.shape,Shape::Group(count) if count+1==n)) && last.origin == Point::ZERO {
            last.origin = origin;
            last.factor.x *= scale;
            last.factor.y *= scale;
        } else {
            self.ink.push(Ink {
                origin,
                factor: Point::new(scale, scale),
                shape: Shape::Group(n),
                fill: MathFill::Foreground,
            });
        }
    }
    pub fn flatten(&mut self) {
        let mut stack: Vec<(usize, Point, f64)> = Vec::new();
        for (i, p) in self.ink.iter_mut().enumerate().rev() {
            while stack.last().is_some_and(|(start, ..)| *start > i) {
                stack.pop();
            }
            if let Some((_, at, s)) = stack.last() {
                p.origin.x = at.x + p.origin.x * s;
                p.origin.y = at.y + p.origin.y * s;
                p.factor.x *= s;
                p.factor.y *= s;
            }
            if let Shape::Group(n) = p.shape {
                stack.push((i - n, p.origin, p.factor.x));
            }
        }
        self.ink.retain(|p| !matches!(p.shape, Shape::Group(_)));
    }
    pub fn scale_ink(&mut self, x: f64, y: f64) {
        for i in &mut self.ink {
            i.origin.x *= x;
            i.factor.x *= x;
            i.origin.y *= y;
            i.factor.y *= y;
        }
    }
    pub fn mark(&mut self, shape: Shape, fill: MathFill) {
        self.ink.push(Ink { shape, origin: Point::ZERO, factor: Point::new(1., 1.), fill })
    }
    pub fn rule(&mut self, x: f64, y: f64, w: f64, h: f64, fill: MathFill) {
        let q = [x, y, w, h].map(|v| (pos(v) * 10.).round() as i32);
        if q[2] > 0 && q[3] > 0 {
            self.mark(Shape::Rule(q), fill)
        }
    }
    /// Ink drawn under everything else.
    pub fn below(&mut self, under: Vec<Ink>) {
        if !under.is_empty() {
            let over = std::mem::replace(&mut self.ink, under);
            self.ink.extend(over)
        }
    }
}
