use crate::{
    Color, Equation, GlyphRun, PathElement, Transform,
    math::{MathFill, MathPart},
};

/// A primitive within an equation, in the coordinates of its view box.
#[derive(Clone, Copy, Debug)]
pub enum EquationPart<'a> {
    /// TeX path, including any fraction bars and stretch rules.
    Contours(&'a [PathElement]),
    /// A positioned fallback glyph that can be emitted as selectable text.
    Glyph(&'a crate::paragraph::EquationGlyph),
}

/// Deferred vector math. The view and retained display list borrow one
/// semantic equation and the same compact ink. Outline coordinates are
/// expanded only while the renderer visits a visible expression.
#[derive(Clone, Copy, Debug)]
pub struct EquationInk<'a> {
    /// Resolved expression, presentation tree and intrinsic metrics.
    pub equation: &'a Equation,
    /// Source and style of the atomic replacement on the line.
    pub run: &'a GlyphRun,
    /// Mapping from the equation view box into the current drawing group.
    pub transform: Transform,
}
impl EquationInk<'_> {
    /// Visit all paths and positioned characters in paint order.
    /// Each slice is local to this call. Apply [Self::transform] once
    /// and fill with the nonzero winding rule. Text fallback uses the
    /// same registered face selection as composition.
    pub fn visit<E>(
        &self,
        mut visit: impl FnMut(Color, EquationPart<'_>) -> std::result::Result<(), E>,
    ) -> std::result::Result<(), E> {
        let mut glyphs = self.equation.fallback.iter().peekable();
        let mut index = 0;
        self.equation.layout.visit(|part| {
            let color = match part.fill() {
                MathFill::Foreground => self.run.color,
                MathFill::Error => Color::rgb(255, 0, 0),
                MathFill::Rgb([r, g, b]) => Color::rgb(r, g, b),
            };
            if let MathPart::Contours(_, path) = part {
                return visit(color, EquationPart::Contours(path));
            }
            while let Some(glyph) = glyphs.next_if(|g| g.index == index) {
                visit(color, EquationPart::Glyph(glyph))?;
            }
            index += 1;
            Ok(())
        })
    }
    /// Resolve text fallback on demand for a path-only renderer. The
    /// cache must belong to this snapshot's font library.
    pub fn paths(
        &self,
        cache: &mut crate::GlyphCache,
        mut visit: impl FnMut(Color, &[PathElement]) -> crate::Result<()>,
    ) -> crate::Result<()> {
        let mut scratch = Vec::new();
        self.visit(|color, part| match part {
            EquationPart::Contours(path) => visit(color, path),
            EquationPart::Glyph(glyph) => {
                let outline = cache.outline(glyph.face, glyph.id)?;
                use PathElement::*;
                let map = |p| glyph.transform.apply(p);
                scratch.clear();
                scratch.extend(outline.iter().map(|&p| match p {
                    Move(p) => Move(map(p)),
                    Line(p) => Line(map(p)),
                    Quad(a, b) => Quad(map(a), map(b)),
                    Cubic(a, b, c) => Cubic(map(a), map(b), map(c)),
                    Close => Close,
                }));
                if !scratch.is_empty() {
                    visit(color, &scratch)?
                }
                Ok(())
            }
        })
    }
    /// Reject vector export of fallback fonts with restricted embedding.
    pub fn check_embedding(&self) -> crate::Result<()> {
        if self.equation.fallback.iter().any(|g| !g.embeddable) {
            return Err(crate::Error::Export("outline embedding restricted for math fallback".into()));
        }
        Ok(())
    }
}
