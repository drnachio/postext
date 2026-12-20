use super::{
    Alternate, Color, ColorModel, ColorSpace, Element, Gradient, GradientKind, MixedInk, Paint, Resources,
    SpecialColor, Stop, StrokeKind, StrokeStyle, Swatch, Tint, Warning,
};
use indexmap::IndexMap;

fn space(s: Option<&str>) -> ColorSpace {
    match s {
        Some("RGB") => ColorSpace::Rgb,
        Some("LAB") => ColorSpace::Lab,
        Some("HSB") => ColorSpace::Hsb,
        Some("MixedInk") => ColorSpace::MixedInk,
        _ => ColorSpace::Cmyk,
    }
}

pub(in super::super) fn label_pairs<'a>(labels: impl Iterator<Item = &'a Element>) -> Option<IndexMap<String, String>> {
    let mut result = None;
    for pair in labels.flat_map(|el| el.named("KeyValuePair")) {
        let props = result.get_or_insert_with(IndexMap::new);
        if let Some(key) = pair.attr("Key").filter(|s| !s.is_empty()) {
            props.insert(key.into(), pair.string("Value"));
        }
    }
    result
}

fn color(el: &Element) -> Color {
    let model = match el.attr("Model") {
        Some("Spot") => ColorModel::Spot,
        Some("Registration") => ColorModel::Registration,
        Some("MixedInkModel") => ColorModel::MixedInkModel,
        _ => ColorModel::Process,
    };
    let special = match el.attr("ColorOverride") {
        Some("Specialblack") => Some(SpecialColor::Black),
        Some("Specialpaper") => Some(SpecialColor::Paper),
        Some("Specialregistration") => Some(SpecialColor::Registration),
        Some("Hiddenreserved") => Some(SpecialColor::Reserved),
        _ => None,
    };
    let alternate = match (el.attr("AlternateSpace"), el.numbers("AlternateColorValue")) {
        (Some(s), Some(value)) if !matches!(s, "" | "NoAlternateColor") && !value.is_empty() => {
            Some(Alternate { space: space(Some(s)), value })
        }
        _ => None,
    };
    Color {
        model,
        special,
        alternate,
        space: space(el.attr("Space")),
        value: el.numbers("ColorValue").unwrap_or_default(),
        visible: el.boolean("Visible") != Some(false),
        label: label_pairs(el.child("Properties").into_iter().flat_map(|p| p.named("Label"))),
    }
}
fn stroke(tag: &str, name: &str) -> StrokeKind {
    match tag {
        "DashedStrokeStyle" => StrokeKind::Dashed,
        "DottedStrokeStyle" => StrokeKind::Dotted,
        "StripedStrokeStyle" => StrokeKind::Striped,
        _ if name == "Solid" => StrokeKind::Solid,
        _ if name.contains("Dash") => StrokeKind::Dashed,
        _ if name.contains("Dot") => StrokeKind::Dotted,
        _ if ["Thick", "Thin", "Triple"].iter().any(|key| name.contains(key)) => StrokeKind::Striped,
        _ => StrokeKind::Other,
    }
}
// Ink IDs can themselves contain spaces.
fn ink_names(input: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut start = 0;
    for (at, _) in input.match_indices("Ink/") {
        if at == 0 || !input[..at].ends_with(char::is_whitespace) {
            continue;
        }
        let before = input[start..at].trim_end();
        if !before.is_empty() {
            names.push(before.into())
        }
        start = at;
    }
    if start < input.len() {
        names.push(input[start..].into())
    }
    names
}

impl Resources {
    pub(super) fn graphics(&mut self, root: &Element, warnings: &mut Vec<Warning>, part: &str) {
        for el in root.elements() {
            let Some(key) = el.attr("Self").filter(|s| !s.is_empty()) else { continue };
            let name = el.plain("Name");
            let paint = match el.local() {
                "Color" => Paint::Color(color(el)),
                "Tint" => {
                    Paint::Tint(Tint { base: el.string("BaseColor"), tint: el.number("TintValue").unwrap_or(100.) })
                }
                "Gradient" => Paint::Gradient(Gradient {
                    kind: if el.attr("Type") == Some("Radial") { GradientKind::Radial } else { GradientKind::Linear },
                    stops: el
                        .named("GradientStop")
                        .map(|s| Stop {
                            color: s.string("StopColor"),
                            location: s.number("Location").unwrap_or(0.),
                            midpoint: s.number("Midpoint").unwrap_or(50.),
                        })
                        .collect(),
                }),
                "MixedInk" | "MixedInkGroup" => Paint::MixedInk(MixedInk {
                    inks: ink_names(el.attr("InkList").unwrap_or_default()),
                    values: el.numbers("InkPercentages").or_else(|| el.numbers("InkValues")).unwrap_or_default(),
                    space: space(el.attr("Space")),
                    value: el.numbers("ColorValue").unwrap_or_default(),
                }),
                "Swatch" => Paint::None,
                tag @ ("StrokeStyle" | "DashedStrokeStyle" | "StripedStrokeStyle" | "DottedStrokeStyle") => {
                    let kind = stroke(tag, &name);
                    let dash_array = if tag == "DashedStrokeStyle" {
                        el.numbers("DashArray").filter(|a| !a.is_empty())
                    } else {
                        None
                    };
                    self.stroke_styles.insert(key.into(), StrokeStyle { id: key.into(), name, kind, dash_array });
                    continue;
                }
                _ => continue,
            };
            if self.swatches.contains_key(key) {
                warnings.push(Warning::duplicate("Swatch", key, part));
            } else {
                self.swatches.insert(key.into(), Swatch { id: key.into(), name, paint });
            }
        }
    }
}
