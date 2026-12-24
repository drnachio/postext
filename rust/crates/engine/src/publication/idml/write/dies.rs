//! The die line, on a locked layer of its own: every path that a die cuts,
//! stroked with the ink of the die. A label on each path tells which shape
//! it is, so that an import finds it again.
use super::{
    Writer,
    geometry::{AFTER_PATH, BEFORE_PATH},
    input::Sheet,
    markup::{Attr, N, attr},
};
use crate::{
    PathElement, Rect, Transform,
    publication::holes::DieLine,
    style::{array, dim},
    vdt::{DieHole, die},
};
use serde_json::{Map, Value, json};
use std::{fmt::Write, sync::Arc};

pub(super) const LAYER: &str = "udie";

/// The swatch and the width of the line.
#[derive(Clone)]
pub(super) struct Ink {
    pub swatch: Arc<str>,
    pub width: f64,
}

pub(super) fn layer(line: &DieLine) -> String {
    format!(
        r#"<Layer Self="{LAYER}" Name="Die line" Visible="true" Locked="true" IgnoreWrap="true" ShowGuides="true" LockGuides="false" UI="true" Expendable="true" Printable="{}"><Properties><LayerColor type="enumeration">Magenta</LayerColor></Properties></Layer>"#,
        line.printed
    )
}

/// Everything about a shape but its place, which the path tells.
fn label(id: &str, shape: Option<&Value>) -> Value {
    let mut out = Map::from_iter([("id".into(), id.into())]);
    let Some(shape) = shape else { return out.into() };
    for key in ["name", "shape"] {
        if shape[key].as_str().is_some_and(|s| !s.is_empty()) {
            out.insert(key.into(), shape[key].clone());
        }
    }
    if shape["shape"] == "path" {
        out.insert("d".into(), shape["d"].clone());
        if shape["viewBox"].is_array() && shape["viewBox"] != json!([1, 1]) {
            out.insert("viewBox".into(), shape["viewBox"].clone());
        }
    }
    let gap = &shape["wrap"]["gap"];
    if shape["wrap"] == false {
        out.insert("wrap".into(), false.into());
    } else if gap.is_object() && !(gap["unit"] == "mm" && gap["value"].as_f64() == Some(3.)) {
        out.insert("wrap".into(), json!({"gap":gap}));
    }
    out.into()
}

impl Writer<'_> {
    fn die_head(&mut self, tag: &str, matrix: &str, name: &str, ink: &Ink) -> String {
        let mut out = format!(
            r#"<{tag} Self="{}" ContentType="Unassigned" ItemLayer="{LAYER}" ItemTransform="{matrix}" AppliedObjectStyle="ObjectStyle/$ID/[None]" FillColor="Swatch/None" StrokeColor="{}" StrokeWeight="{}" StrokeAlignment="CenterAlignment" OverprintStroke="true""#,
            self.ids.next(),
            Attr(&ink.swatch),
            N(ink.width)
        );
        attr(&mut out, "Name", Attr(name));
        out
    }

    /// A box with a radius in points for each corner, clockwise from the top
    /// left.
    fn die_box(&mut self, b: Rect, radii: [f64; 4], name: &str, label: &Value, ink: &Ink) -> String {
        let (matrix, path) = self.space.geometry(b, 0.);
        let mut out = self.die_head("Rectangle", &matrix, name, ink);
        for (corner, r) in ["TopLeft", "TopRight", "BottomRight", "BottomLeft"].into_iter().zip(radii) {
            if r > 0. {
                write!(out, r#" {corner}CornerOption="RoundedCorner" {corner}CornerRadius="{}""#, N(r))
                    .expect("String writer")
            }
        }
        out.push('>');
        out.push_str(&path.replacen("<Properties>", &properties(label), 1));
        out.push_str("</Rectangle>");
        out
    }

    fn die_path(&mut self, tag: &str, path: &[PathElement], name: &str, label: &Value, ink: &Ink) -> String {
        let mut out = self.die_head(tag, "1 0 0 1 0 0", name, ink);
        out.push('>');
        out.push_str(&BEFORE_PATH.replacen("<Properties>", &properties(label), 1));
        for contour in path.chunk_by(|_, next| !matches!(next, PathElement::Move(_))).filter(|c| c.len() > 1) {
            self.contour(&mut out, Transform::IDENTITY, contour.iter().copied());
        }
        out.push_str(AFTER_PATH);
        write!(out, "</{tag}>").expect("String writer");
        out
    }

    fn die_hole(&mut self, hole: &DieHole, ink: &Ink, dpi: f64) -> String {
        let design = self.design;
        let shapes = array(&design.settings["dieCuts"]["shapes"]);
        let shape = shapes.iter().find(|s| s["id"].as_str().is_some_and(|id| id.trim() == &*hole.die));
        let label = label(&hole.die, shape);
        let shape = shape.unwrap_or(&Value::Null);
        let name = format!("Die: {}", shape["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(&hole.die));
        match shape["shape"].as_str() {
            Some("rect") => self.die_box(hole.bounds, [0.; 4], &name, &label, ink),
            Some("roundRect") => {
                let r = dim(&shape["radius"], dpi, 16., 3. / 25.4 * dpi) * self.k;
                self.die_box(hole.bounds, [r; 4], &name, &label, ink)
            }
            Some("circle" | "ellipse") => self.die_path("Oval", &hole.path, &name, &label, ink),
            _ => self.die_path("Polygon", &hole.path, &name, &label, ink),
        }
    }

    /// The die line of a page, in the space of the page being written.
    pub(super) fn dies(&mut self, page: &Sheet) -> String {
        let (Some(cut), Some(ink)) = (page.die.clone(), self.die.clone()) else { return String::new() };
        let mut out: String = cut.holes.iter().map(|h| self.die_hole(h, &ink, page.dpi)).collect();
        let Some(outline) = &cut.outline else { return out };
        let design = self.design;
        let settings = &design.settings["dieCuts"];
        let own = &settings["outline"];
        if own["d"].as_str().is_some_and(|d| !d.trim().is_empty()) {
            let label = json!({"id":"#outline","d":own["d"],"viewBox":own["viewBox"]});
            out += &self.die_path("Polygon", outline, "Die: outline", &label, &ink);
        } else {
            let r = dim(&settings["corners"]["radius"], page.dpi, 16., 0.) * self.k;
            // The spine is to the left of a right-hand page, unless the book
            // is bound on the right.
            let fore_right = die::recto(page.index) != design.page.right_binding;
            let radii = match settings["corners"]["edges"].as_str() {
                Some("all") => [r; 4],
                _ if fore_right => [0., r, r, 0.],
                _ => [r, 0., 0., r],
            };
            out += &self.die_box(page.trim(), radii, "Die: corners", &json!({"id":"#corners"}), &ink);
        }
        out
    }
}

fn properties(label: &Value) -> String {
    format!(r#"<Properties><Label><KeyValuePair Key="postext:die" Value="{}"/></Label>"#, Attr(&label.to_string()))
}
