//! The SVG renderer resolves inheritance, CSS and references before
//! exposing its paths. Preserve the identity of a named paint through
//! that step even when its fallback is also used as an ordinary colour.
use super::{Output, Ref, paths::rgb, usvg};
use crate::{Color, Error, Result, media::svg, publication::raster::codec};
use std::collections::{HashMap, HashSet};
use usvg::{Group, Node, Paint};

fn colors(group: &Group, used: &mut HashSet<Color>) {
    fn mark(paint: &Paint, used: &mut HashSet<Color>) {
        match paint {
            Paint::Color(c) => {
                used.insert(rgb(*c));
            }
            Paint::LinearGradient(g) => used.extend(g.stops().iter().map(|s| rgb(s.color()))),
            Paint::RadialGradient(g) => used.extend(g.stops().iter().map(|s| rgb(s.color()))),
            Paint::Pattern(_) => (),
        }
    }
    if let Some(mask) = group.mask() {
        colors(mask.root(), used)
    }
    for node in group.children() {
        match node {
            Node::Group(g) => colors(g, used),
            Node::Path(p) => {
                if let Some(f) = p.fill() {
                    mark(f.paint(), used)
                }
                if let Some(s) = p.stroke() {
                    mark(s.paint(), used)
                }
            }
            Node::Text(text) => {
                for span in text.layouted() {
                    if let Some(f) = &span.fill {
                        mark(f.paint(), used)
                    }
                }
                colors(text.flattened(), used);
            }
            Node::Image(_) => (),
        }
    }
}

impl Output<'_> {
    /// Isolate the temporary keys inside this form. Raster fallbacks use
    /// only the original tree, and other forms reuse their own colours.
    pub(in super::super) fn write_painted_vector(&mut self, tree: &usvg::Tree, bytes: &[u8]) -> Result<Ref> {
        let Some(press) = &self.inks.press else { return self.write_vector(tree) };
        if self.inks.single.is_some() || !svg::mentions(bytes, true) {
            return self.write_vector(tree);
        }
        let Ok(xml) = std::str::from_utf8(bytes) else { return self.write_vector(tree) };
        let policy = self.inks.policy;
        let mut reserved = HashSet::new();
        colors(tree.root(), &mut reserved);
        let mut available = (0..=0xffffffu32)
            .map(|key| {
                let [_, r, g, b] = key.to_be_bytes();
                Color::rgb(r, g, b)
            })
            .filter(|c| !reserved.contains(c) && policy.authored(*c).is_none());
        let mut keys = HashMap::new();
        let mut paints = Vec::new();
        let mut exhausted = false;
        let marked = svg::for_press(xml, |raw, (name, tint)| {
            let css = raw.parse::<svgtypes::Color>().ok()?;
            let color = Color::rgb(css.red, css.green, css.blue);
            let tint = tint.unwrap_or(1.);
            let identity = (name.to_owned(), tint.to_bits(), color);
            let mut key = if let Some(&v) = keys.get(&identity) {
                v
            } else {
                let Some(v) = available.next() else {
                    exhausted = true;
                    return None;
                };
                paints.push((v, policy.drawing_ink(press, color, name, tint)));
                keys.insert(identity, v);
                v
            };
            key.a = css.alpha;
            Some(key.css_hex())
        });
        if exhausted {
            return Err(Error::Limit("SVG ink colours"));
        }
        if paints.is_empty() {
            return self.write_vector(tree);
        }
        let tagged = codec::parse_svg(self.book.view, marked.as_bytes(), self.options.max_pixels)?;
        // A hidden element or an unused definition should not add a plate.
        reserved.clear();
        colors(tagged.root(), &mut reserved);
        paints.retain(|(key, _)| reserved.contains(key));
        self.inks.figure_paints(&mut self.file, paints)?;
        self.write_vector(&tagged)
    }
}
