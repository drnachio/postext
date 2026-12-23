//! Physical sheet sizes shared by publication defaults, validation
//! and per-template overrides. Retain the authored units through pixel
//! conversion. For example, 17 / 2.54 can round differently from 170 / 25.4.
use serde_json::{Value, json};

#[derive(Clone, Copy)]
pub(crate) struct Trim {
    unit: &'static str,
    width: u16,
    height: u16,
}

const fn cm(width: u16, height: u16) -> Trim {
    Trim { unit: "cm", width, height }
}

const fn mm(width: u16, height: u16) -> Trim {
    Trim { unit: "mm", width, height }
}

const SIZES: &[(&str, Trim)] = &[
    ("11x17", cm(11, 17)),
    ("12x19", cm(12, 19)),
    ("17x24", cm(17, 24)),
    ("21x28", cm(21, 28)),
    ("broadsheet", mm(375, 597)),
    ("berliner", mm(315, 470)),
    ("tabloid", mm(280, 430)),
    ("compact", mm(297, 420)),
    ("70x90/32", mm(107, 165)),
    ("84x108/32", mm(130, 200)),
    ("60x90/16", mm(145, 215)),
    ("70x108/16", mm(170, 260)),
    ("84x108/16", mm(205, 260)),
    ("60x84/8", mm(205, 290)),
];

pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    std::iter::once("custom").chain(SIZES.iter().map(|(name, _)| *name))
}

pub(crate) fn preset(name: &str) -> Option<Trim> {
    SIZES.iter().find_map(|&(id, size)| (name == id).then_some(size))
}

impl Trim {
    /// Resolve only absent dimensions after edition inheritance. A
    /// dimension equal to the global default can still be intentional.
    pub(crate) fn supply(self, page: &Value, resolved: &mut Value) {
        for (key, n) in [("width", self.width), ("height", self.height)] {
            if page[key].is_null() {
                resolved[key] = json!({"value":n,"unit":self.unit});
            }
        }
    }

    pub(crate) fn pixels(self, dpi: f64) -> (f64, f64) {
        let px = |n: u16| super::length_px(n.into(), self.unit, dpi, 0.).expect("fixed size at validated dpi");
        (px(self.width), px(self.height))
    }
}
