use crate::math::{Formula, MathLayout, MathOptions};
use crate::tree::value::{Value, json};
use crate::{
    Color, Equation, PathElement,
    math::{MathFill, MathPart},
    tree::hex,
};
use std::fmt::Write;

impl Formula {
    /// Measure an editable expression and serialize a standalone `MathRender`
    /// in the same units as an equation in a document tree.
    pub fn preview_bytes(tex: &str, display: bool, options: MathOptions) -> crate::Result<Vec<u8>> {
        let (formula, error) = Self::preview(tex, display)?;
        let layout = formula.layout(options)?;
        let mut rendered = record(&formula, &layout, None);
        if let Some(message) = error {
            rendered["error"] = json!(message);
        }
        serde_json::to_vec(&rendered).map_err(|e| crate::Error::Layout(e.to_string()))
    }
}

/// A formula as positioned letters and flat paths in its own view box.
pub(super) fn write(e: &Equation, color: Option<Color>) -> Value {
    let mut out = record(&e.formula, &e.layout, color);
    if let Some(error) = &e.error {
        out["error"] = json!(error.as_ref());
    }
    out
}

fn record(formula: &Formula, layout: &MathLayout, color: Option<Color>) -> Value {
    let b = layout.view_box;
    let mut paths = vec![];
    let mut svg = String::new();
    let mut letters = vec![];
    let _: Result<(), std::convert::Infallible> = layout.visit(|part| {
        let fill = match part.fill() {
            MathFill::Foreground => "currentColor".into(),
            MathFill::Error => "red".into(),
            MathFill::Rgb([r, g, b]) => hex(Color::rgb(r, g, b)),
        };
        match part {
            MathPart::Text(t) => {
                let text = t.scalar.to_string();
                let _ = write!(svg, r#"<text transform="matrix(1 0 0 1 {} {})" font-size="{}px" font-family="serif" fill="{fill}">{}</text>"#,
                    t.origin.x, t.origin.y, t.em, crate::xml::Xml(&text));
                letters.push(json!({"text":text,"x":t.origin.x,"y":t.origin.y,"em":t.em,
                    "fill":fill,"beforePath":paths.len()}));
            }
            MathPart::Contours(_,path) => {
                let d = data(path);
                let _ = write!(svg, "<path d=\"{d}\" fill=\"{fill}\"/>");
                paths.push(json!({"d":d,"fill":fill}));
            }
        }
        Ok(())
    });
    let height = layout.height();
    let color = color.map(hex);
    let ink = color.as_ref().map(|c| format!(" color=\"{c}\"")).unwrap_or_default();
    let svg = format!(
        "<svg{ink} xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" width=\"{}\" height=\"{height}\">{svg}</svg>",
        b.x, b.y, b.width, b.height, layout.width
    );
    let mut out = json!({"tex":formula.tex(),"displayMode":formula.display(),"svg":svg,"paths":paths,
        "viewBox":{"minX":b.x,"minY":b.y,"width":b.width,"height":b.height},"widthPx":layout.width,
        "heightPx":height,"ascentPx":layout.ascent,"depthPx":layout.depth,"scale":layout.scale});
    if let Some(color) = color {
        out["color"] = json!(color);
    }
    if !letters.is_empty() {
        out["fallbackText"] = letters.into();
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
