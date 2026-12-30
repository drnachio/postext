//! What the settings of a box say about its surface, and the ink that this
//! leaves on a box of some size.
//!
//! Corners, sides and gradients belong to the axes of the text. The place of
//! the box is given in those axes, with the map that puts it on the page.
use super::design::{gradient, is_gradient};
use crate::{
    Color, Point, Rect, Transform,
    paint::{
        Gradient, Ink, Shape, Winding,
        boxes::{Borders, Outline, RIGHT, Radii, TOP, Tab, strip, turned},
    },
    vdt::{BoxPaint, Form},
};
use serde_json::Value;
use std::sync::Arc;

/// Background of a box. `graded` keeps the settings of a gradient, as its
/// line depends on the size of the box.
#[derive(Clone)]
pub(crate) struct Fill {
    pub color: Color,
    graded: Option<Arc<Value>>,
    explicit_clear: bool,
}

impl Fill {
    const CLEAR: Self = Self { color: Color::CLEAR, graded: None, explicit_clear: false };

    pub fn read(v: &Value, fallback: Color) -> Self {
        if !is_gradient(v) {
            let raw = v.as_str().or_else(|| v["hex"].as_str()).and_then(Color::css);
            return Self {
                color: raw.unwrap_or(fallback),
                graded: None,
                explicit_clear: raw.is_some_and(|c| c.a == 0),
            };
        }
        let color = Color::read(&v["stops"][0]["color"], fallback);
        let some = v["stops"].as_array().is_some_and(|s| !s.is_empty());
        Self { color, explicit_clear: false, graded: some.then(|| Arc::new(v.clone())) }
    }
    /// The gradient on a box, if the background is one.
    pub fn gradient(&self, bounds: Rect) -> Option<Gradient> {
        gradient(self.graded.as_ref()?, bounds, |c| Color::read(c, Color::CLEAR))
    }
    fn ink(&self, bounds: Rect) -> Option<Ink> {
        let ink = self.gradient(bounds).map_or(Ink::Solid(self.color), |g| Ink::Gradient(Arc::new(g)));
        (!ink.is_clear()).then_some(ink)
    }
}

/// The surface of a box.
#[derive(Clone)]
pub(crate) struct Look {
    pub fill: Fill,
    pub radii: Radii,
    pub borders: Borders,
}

/// One radius for the four corners, or one for each that is named.
pub(crate) fn radii(v: &Value, px: impl Fn(&Value) -> f64) -> Radii {
    if v["value"].is_number() || !v.is_object() {
        return [px(v).max(0.); 4];
    }
    ["topLeft", "topRight", "bottomRight", "bottomLeft"].map(|k| px(&v[k]).max(0.))
}

/// The border of each side: what the side sets, over what the whole does.
fn borders(whole: (bool, Color, f64), sides: &Value, px: impl Fn(&Value, f64) -> f64) -> Borders {
    ["top", "right", "bottom", "left"].map(|k| {
        let own = &sides[k];
        let on = own["enabled"].as_bool().unwrap_or(whole.0);
        let color = Color::read(&own["color"], whole.1);
        let width = px(&own["width"], whole.2);
        (on && color.a != 0 && width > 0.).then_some((color, width))
    })
}

impl Look {
    /// Nothing to draw.
    pub const CLEAR: Self = Self { fill: Fill::CLEAR, radii: [0.; 4], borders: [None; 4] };

    /// Settings of a boxed passage. `px` reads a length, or returns the
    /// second value without one.
    pub fn passage(cfg: &Value, fallback: Color, line: (Color, f64), px: impl Fn(&Value, f64) -> f64) -> Self {
        let border = &cfg["border"];
        let whole = (border["enabled"] == true, Color::read(&border["color"], line.0), px(&border["width"], line.1));
        let on = cfg["backgroundEnabled"] != false;
        Self {
            fill: if on { Fill::read(&cfg["background"], fallback) } else { Fill::CLEAR },
            radii: radii(&cfg["borderRadius"], |v| px(v, 0.)),
            borders: borders(whole, &border["sides"], px),
        }
    }
    /// Settings of a box in a design.
    pub fn element(style: &Value, px: impl Fn(&Value, f64) -> f64) -> Self {
        let whole = (true, Color::read(&style["borderColor"], Color::CLEAR), px(&style["borderWidth"], 0.));
        Self {
            fill: Fill::read(&style["backgroundColor"], Color::CLEAR),
            radii: radii(&style["borderRadius"], |v| px(v, 0.)),
            borders: borders(whole, &style["borderSides"], px),
        }
    }
    /// One background with round corners.
    pub fn plain(fill: Fill, radii: Radii) -> Self {
        Self { fill, radii, borders: [None; 4] }
    }

    /// The ink of a box on `area`. A joined tab becomes part of its outline,
    /// with a background of its own if it has one.
    pub fn paint(&self, area: Rect, tab: Option<(&Tab, Option<&Fill>)>, map: Transform) -> BoxPaint {
        let [first, rest @ ..] = &self.borders;
        let alike = tab.is_none() && rest.iter().all(|b| b == first) && self.radii.iter().all(|r| *r == self.radii[0]);
        let most = |list: &[f64]| list.iter().copied().fold(0., f64::max);
        let line = match self.borders.iter().flatten().next() {
            Some((color, _)) => (*color, most(&self.borders.map(|b| b.map_or(0., |(_, w)| w)))),
            None => (Color::CLEAR, 0.),
        };
        let mut paint = BoxPaint::even(map.bounds(area), self.fill.color, line, most(&self.radii));
        paint.even = alike;
        let (radii, borders) = turned(self.radii, self.borders, map);
        let mut form = Form {
            fill: self.fill.color,
            explicit_clear: self.fill.explicit_clear,
            radii,
            borders,
            grounds: 0,
            joined: tab.is_some(),
            clip: None,
        };
        if alike && self.fill.graded.is_none() {
            paint.form = Some(Arc::new(form));
            return paint;
        }
        let outline = Outline::new(area, self.radii, tab.map(|(tab, _)| tab));
        let mut filled = false;
        let fill = |bounds| self.fill.ink(bounds).inspect(|_| filled = true);
        let mut shapes = outline.shapes(fill, self.borders);
        form.grounds = usize::from(filled);
        if let Some((tab, Some(own))) = tab {
            // Over the background of the box and under its border.
            let region = Outline::of_tab(area, self.radii, tab);
            // A border that leaves no room comes without one.
            let behind = usize::from(filled);
            let own = region.shapes(|bounds| own.ink(bounds), [None; 4]);
            form.grounds += own.len();
            shapes.splice(behind..behind, own);
        }
        paint.shapes = shapes.iter().map(|s| s.transformed(map)).collect();
        paint.form = Some(Arc::new(form));
        paint
    }

    /// The stripe along a side, cut by the corners of the box. A tab that
    /// goes on from a corner leaves it square.
    pub fn stripe(
        &self,
        (side, color, width): (usize, Color, f64),
        area: Rect,
        tab: Option<&Tab>,
        map: Transform,
    ) -> (Rect, BoxPaint) {
        let r = match side {
            TOP => Rect::new(area.x, area.y, area.width, width),
            RIGHT => Rect::new(area.right() - width, area.y, width, area.height),
            _ => Rect::new(area.x, area.y, width, area.height),
        };
        let mut paint = BoxPaint::solid(color);
        if self.radii.iter().any(|r| *r > 0.) && width > 0. {
            let outline = Outline::new(area, self.radii, tab);
            let corners =
                [(area.x, area.y), (area.right(), area.y), (area.right(), area.bottom()), (area.x, area.bottom())];
            let corners = corners.map(|(x, y)| outline.radius(x, y));
            if corners.iter().any(|r| *r > 0.) {
                let path = crate::paint::outline::transformed(&strip(area, corners, side, width), map);
                let shape = Shape::filled(path, Ink::Solid(color), Winding::NonZero);
                (paint.shapes, paint.even) = ([shape].into(), false);
                let own = map.bounds(r);
                let clip = map.bounds(area).translate(Point::new(-own.x, -own.y));
                let (radii, borders) = turned(corners, [None; 4], map);
                let form = Form {
                    fill: color,
                    explicit_clear: false,
                    radii,
                    borders,
                    grounds: 1,
                    joined: false,
                    clip: Some(clip),
                };
                paint.form = Some(Arc::new(form));
            }
        }
        (map.bounds(r), paint)
    }

    /// The outer corners of a joined tab that hugs a corner of the box, and
    /// the hollow where it meets it: those of that corner, unless the tab
    /// has its own.
    pub fn joined(&self, foot: bool, right: bool, own: Option<Radii>, fillet: Option<f64>) -> ([f64; 2], f64) {
        let [top_left, top_right, bottom_right, bottom_left] = self.radii;
        let hugged = match (foot, right) {
            (false, false) => top_left,
            (false, true) => top_right,
            (true, true) => bottom_right,
            (true, false) => bottom_left,
        };
        let ends = own.map_or([hugged; 2], |[a, b, c, d]| if foot { [d, c] } else { [a, b] });
        (ends, fillet.map_or(hugged, |f| f.max(0.)))
    }
}
