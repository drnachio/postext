use super::Input;
use crate::{
    FontId, Inline, ParagraphStyle, Point, Result, ShapeOptions, Transform, Typesetter,
    markup::Text,
    math::{Formula, MathLayout, MathOptions},
};
use std::{collections::BTreeMap, sync::Arc};

/// A positioned text glyph for a character outside the bundled TeX font.
/// Drawing clients can resolve its outline through their own glyph cache.
#[derive(Clone, Debug, PartialEq)]
pub struct EquationGlyph {
    /// Position of this fallback character among the layout's text items.
    pub index: usize,
    /// Registered fallback face.
    pub face: FontId,
    /// Glyph in that face. Zero reports the missing-glyph symbol.
    pub id: u16,
    /// Mapping from y-up font units to the view box.
    pub transform: Transform,
    /// Whether vector export may reproduce the outline.
    pub embeddable: bool,
    /// Unicode scalar retained for text embedding.
    pub scalar: char,
}

/// An atomic equation in a composed line. The semantic tree and retained
/// vector ink serve accessibility, export and on-screen drawing together.
/// Its replacement glyph covers the authored formula including its
/// delimiters, or an empty range for a generated proof mark. The
/// equation draws its own paths independently of the text face.
#[derive(Clone, Debug, PartialEq)]
pub struct Equation {
    /// Parsed TeX after equation references and edition macros are resolved.
    pub formula: Formula,
    /// The TeX before the macros of the edition are expanded, if it has any.
    pub written: Option<Arc<str>>,
    /// Positioned glyphs for text outside the TeX alphabet.
    pub fallback: Vec<EquationGlyph>,
    /// Intrinsic geometry and reusable ink. The run advance can be smaller
    /// when a display exceeds the column measure.
    pub layout: MathLayout,
    /// A recoverable parser error. The source is set in diagnostic red.
    pub error: Option<Arc<str>>,
}
impl Equation {
    pub(crate) fn new(tex: &str, style: &ParagraphStyle, measure: f64) -> Result<Self> {
        let math = &style.math;
        let display = math.display;
        let options = MathOptions {
            em: style.text.size * math.font_size_scale,
            line_height: (!display).then_some(style.text.leading),
            measure: display.then_some(measure),
        };
        // A formula past a limit keeps its source, like one with an error.
        // It never stops the document around it.
        let (expanded, endless) = match math.macros.expand(tex) {
            Ok(text) => (text, None),
            Err(e) => (tex.into(), Some(e)),
        };
        let written = (expanded != tex).then(|| Arc::from(tex));
        let read = endless.map_or_else(|| Formula::inspect(&expanded, display), Err);
        let measured = read.and_then(|formula| {
            let layout = formula.layout(options)?;
            Ok(Self { formula, written: written.clone(), layout, fallback: vec![], error: None })
        });
        match measured {
            Err(e @ (crate::Error::Unsupported(_) | crate::Error::Limit(_))) => {
                let formula = Formula::literal(&expanded, display);
                let layout = formula.layout(options)?;
                Ok(Self { formula, written, layout, fallback: vec![], error: Some(Arc::from(e.to_string())) })
            }
            other => other,
        }
    }
    /// The TeX as the author wrote it, with its references resolved.
    pub fn authored(&self) -> &str {
        self.written.as_deref().unwrap_or_else(|| self.formula.tex())
    }

    fn resolve_fallback(&mut self, faces: &super::Faces, worker: &mut Typesetter) -> Result<()> {
        for (index, t) in self.layout.fallback_text().enumerate() {
            let mut raw = [0; 4];
            let text = t.scalar.encode_utf8(&mut raw);
            let variant = usize::from(t.variant.contains("bold")) + 2 * usize::from(t.variant.contains("italic"));
            let face = faces.choose(worker, variant, text);
            let f = worker.fonts().get(face).ok_or(crate::Error::InvalidPosition)?;
            let s = t.em / f64::from(f.metrics().units_per_em);
            let embeddable = f.embedding().outlines;
            let mut x = t.origin.x;
            for g in worker.shape(face, text, &ShapeOptions::default())? {
                let origin = Point::new(x + s * f64::from(g.x_offset), t.origin.y - s * f64::from(g.y_offset));
                let transform = Transform::scale(s, -s).then(Transform::translation(origin));
                self.fallback.push(EquationGlyph { index, face, id: g.id, transform, embeddable, scalar: t.scalar });
                x += s * f64::from(g.x_advance);
            }
        }
        Ok(())
    }
    /// Map view-box coordinates to the local axes of the line. Add the
    /// placed line origin to obtain physical page coordinates.
    pub fn placement(&self, pen: f64, baseline: f64, vertical: bool) -> Transform {
        let b = self.layout.view_box;
        let top = baseline - self.layout.ascent;
        let to_line = if vertical {
            Transform([0., 1., -1., 0., baseline + self.layout.ascent, pen])
        } else {
            Transform::translation(Point::new(pen, top))
        };
        // TeX contours keep the same scale on both axes. The two
        // independently rounded ex dimensions can differ very slightly.
        let s = if b.width > 0. { self.layout.width / b.width } else { 1. };
        Transform::translation(Point::new(-b.x, -b.y)).then(Transform::scale(s, s)).then(to_line)
    }
}

pub(super) fn measure(
    text: &Text,
    style: &ParagraphStyle,
    width: f64,
    faces: &super::Faces,
    worker: &mut Typesetter,
) -> Result<Vec<(usize, Arc<Equation>)>> {
    if !style.math.enabled || !text.value.contains('\u{fffc}') {
        return Ok(vec![]);
    }
    let mut placed = vec![];
    let mut known = BTreeMap::new();
    for span in text.spans.iter() {
        let Inline::Math(tex) = &span.role else { continue };
        if span.range.len() != 1 {
            continue;
        }
        let entry = match known.entry(tex.as_ref()) {
            std::collections::btree_map::Entry::Vacant(slot) => {
                let mut equation = Equation::new(tex, style, width)?;
                equation.resolve_fallback(faces, worker)?;
                slot.insert(Arc::new(equation))
            }
            std::collections::btree_map::Entry::Occupied(slot) => slot.into_mut(),
        };
        placed.push((span.range.start, entry.clone()));
    }
    Ok(placed)
}

impl Input {
    pub fn set_equations(&mut self, values: &[(usize, Arc<Equation>)], measure: f64) {
        if values.is_empty() || self.units.is_empty() {
            return;
        }
        let first = self.map[0] as usize;
        for (src, eq) in &values[values.partition_point(|(s, _)| *s < first)..] {
            let pos = self.unit(*src);
            if pos >= self.units.len() {
                break;
            }
            if self.map[pos] as usize == *src {
                let w = eq.layout.width;
                self.advances.push((pos as u32, if eq.formula.display() { w.min(measure) } else { w }));
                self.equations.push((pos as u32, eq.clone()));
            }
        }
        if !self.chips.is_empty() {
            self.advances.sort_unstable_by_key(|(i, _)| *i)
        }
    }
    pub fn equation(&self, at: usize) -> Option<&Arc<Equation>> {
        self.equations.binary_search_by_key(&(at as u32), |(p, _)| *p).ok().map(|i| &self.equations[i].1)
    }
}
