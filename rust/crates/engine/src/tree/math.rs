use crate::tree::value::{Value, json};
use crate::{Color, Equation, PathElement, math::MathFill, tree::hex};
use std::fmt::Write;

/// A formula as flat paths in its own view box.
pub(super) fn write(e: &Equation, color: Option<Color>) -> Value {
    let layout = &e.layout;
    let b = layout.view_box;
    let mut paths = vec![];
    let mut svg = String::new();
    // How many outlines are painted before each letter without one.
    let mut before = vec![];
    let _: Result<(), std::convert::Infallible> = layout.visit(|fill, path| {
        let Some(path) = path else {
            before.push(paths.len());
            return Ok(());
        };
        let d = data(path);
        let fill = match fill {
            MathFill::Foreground => "currentColor".into(),
            MathFill::Error => "red".into(),
            MathFill::Rgb([r, g, b]) => hex(Color::rgb(r, g, b)),
        };
        let _ = write!(svg, "<path d=\"{d}\" fill=\"{fill}\"/>");
        paths.push(json!({"d":d,"fill":fill}));
        Ok(())
    });
    let height = layout.height();
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" width=\"{}\" height=\"{height}\">{svg}</svg>",
        b.x, b.y, b.width, b.height, layout.width
    );
    let mut out = json!({"tex":e.formula.tex(),"displayMode":e.formula.display(),"svg":svg,"paths":paths,
        "viewBox":{"minX":b.x,"minY":b.y,"width":b.width,"height":b.height},"widthPx":layout.width,
        "heightPx":height,"ascentPx":layout.ascent,"depthPx":layout.depth,"scale":layout.scale});
    let letters: Vec<_> = layout
        .fallback_text()
        .zip(before)
        .map(|(t, n)| {
            json!({"text":t.scalar.to_string(),"x":t.origin.x,"y":t.origin.y,"em":t.em,"fill":"currentColor","beforePath":n})
        })
        .collect();
    if !letters.is_empty() {
        out["fallbackText"] = letters.into();
    }
    if let Some(color) = color {
        out["color"] = json!(hex(color));
    }
    if let Some(error) = &e.error {
        out["error"] = json!(error.as_ref());
    }
    out
}

/// SVG path data.
pub(super) fn data(path: &[PathElement]) -> String {
    use PathElement::*;
    let mut d = String::new();
    for e in path {
        let _ = match e {
            Move(p) => write!(d, "M{} {}", p.x, p.y),
            Line(p) => write!(d, "L{} {}", p.x, p.y),
            Quad(a, p) => write!(d, "Q{} {} {} {}", a.x, a.y, p.x, p.y),
            Cubic(a, b, p) => write!(d, "C{} {} {} {} {} {}", a.x, a.y, b.x, b.y, p.x, p.y),
            _ => write!(d, "Z"),
        };
    }
    d
}
