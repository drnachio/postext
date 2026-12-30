//! Keep authored separations distinguishable in a tree whose paint keys are
//! screen colours. Resolve conflicts before applying links to palette entries.
use super::{Color, HashMap, HashSet, Separation, Spot, Value, inks};
use std::borrow::Cow;

#[derive(PartialEq)]
struct Paint {
    plate: Option<Separation>,
    over: bool,
}

impl Paint {
    fn read(value: &Value) -> Option<Self> {
        let over = value["overprint"] == true;
        let plate = match value["model"].as_str()? {
            "spot" => Spot::read(&value["spot"], &[]).map(|(s, _)| Separation::Spot(s)),
            "cmyk" if value["cmyk"].is_object() => Some(Separation::Process(inks(&value["cmyk"], [0.; 4]))),
            _ => None,
        };
        (plate.is_some() || over).then_some(Self { plate, over })
    }

    fn movable(&self) -> bool {
        self.over || matches!(self.plate, Some(Separation::Spot(_)))
    }
}

fn nearest(rgb: Color, taken: &mut HashSet<Color>) -> Color {
    // At each distance prefer blue, then green, then red, addition first.
    for step in 1..=255 {
        for channel in [2, 1, 0] {
            let mut next = [rgb.r, rgb.g, rgb.b];
            let v = next[channel];
            for value in [v.checked_add(step), v.checked_sub(step)].into_iter().flatten() {
                next[channel] = value;
                let [r, g, b] = next;
                let out = Color { r, g, b, ..rgb };
                if taken.insert(out) {
                    return out;
                }
            }
        }
    }
    rgb
}

fn screen(value: &Value) -> Option<Color> {
    let v = value.get("hex")?.as_str()?.get(..7)?;
    value.get("model")?.as_str()?;
    Color::from_hex(v)
}

/// Use encounter order, the same order used to assign press plates. First
/// reserve all screen colours (including those authored later in the book).
/// Copy the settings only if a colour actually needs to move.
pub(crate) fn separate(settings: &Value) -> Cow<'_, Value> {
    let links: HashSet<_> =
        crate::style::array(&settings["colorPalette"]).iter().filter_map(|s| s["id"].as_str()).collect();
    let mut taken = HashSet::new();
    let mut plain = HashSet::new();
    let mut paints = Vec::new();
    let mut work = vec![settings];
    let mut index = 0;
    while let Some(v) = work.pop() {
        if let Some(rgb) = screen(v) {
            taken.insert(rgb);
            if !v["paletteId"].as_str().is_some_and(|id| links.contains(id)) {
                if let Some(paint) = Paint::read(v) {
                    paints.push((index, rgb, paint));
                } else {
                    plain.insert(rgb);
                }
            }
            index += 1;
        } else if let Some(m) = v.as_object() {
            work.extend(m.values().filter(|v| v.is_object() || v.is_array()).rev());
        } else if let Some(a) = v.as_array() {
            work.extend(a.iter().filter(|v| v.is_object() || v.is_array()).rev());
        }
    }
    let mut owner = HashMap::new();
    let mut moved: HashMap<Color, Vec<(Paint, Color)>> = HashMap::new();
    let mut changes = Vec::new();
    for (index, rgb, paint) in paints {
        if !(paint.over && plain.contains(&rgb)) {
            let Some(first) = owner.get(&rgb) else {
                owner.insert(rgb, paint);
                continue;
            };
            // Two process specifications keep their historical first match.
            if first == &paint || !(first.movable() || paint.movable()) {
                continue;
            }
        }
        let prior = moved.entry(rgb).or_default();
        let next = match prior.iter().find(|(p, _)| p == &paint) {
            Some((_, next)) => *next,
            None => {
                let next = nearest(rgb, &mut taken);
                prior.push((paint, next));
                next
            }
        };
        changes.push((index, next));
    }
    if changes.is_empty() {
        return Cow::Borrowed(settings);
    }
    let mut result = settings.clone();
    let mut work = vec![&mut result];
    let mut index = 0;
    let mut changes = changes.into_iter().peekable();
    while let Some(v) = work.pop() {
        if screen(v).is_some() {
            if let Some((_, rgb)) = changes.next_if(|(at, _)| *at == index) {
                let mut hex = rgb.hex();
                hex.push_str(&v["hex"].as_str().unwrap()[7..]);
                v["hex"] = hex.into();
                if changes.peek().is_none() {
                    break;
                }
            }
            index += 1;
        } else {
            match v {
                Value::Object(m) => work.extend(m.values_mut().filter(|v| v.is_object() || v.is_array()).rev()),
                Value::Array(a) => work.extend(a.iter_mut().filter(|v| v.is_object() || v.is_array()).rev()),
                _ => {}
            }
        }
    }
    Cow::Owned(result)
}
