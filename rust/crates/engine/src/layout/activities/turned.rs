//! Drawn parts beside vertical text.
use super::Sheet;
use crate::{Rect, paint::outline};

impl Sheet {
    /// The drawing runs along the lines of the text, as they do. Everything
    /// measured so far takes its place in a box as wide as `depth`.
    pub(super) fn turn(&mut self, depth: f64) {
        let writing = self.style.writing;
        let area = Rect::new(0., 0., depth, self.left + self.width);
        let onto = |r: &mut Rect| *r = writing.physical(area, r.x, r.y, r.width, r.height);
        self.cells.iter_mut().for_each(|c| onto(&mut c.bounds));
        self.lines.iter_mut().for_each(|l| onto(&mut l.bounds));
        let map = writing.onto(Rect::new(0., 0., self.height, self.width));
        for layer in &mut self.layers {
            layer.path = outline::transformed(&layer.path, map).into();
        }
    }
}
