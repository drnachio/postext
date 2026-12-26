//! Glyphs of colour fonts as drawings. Every output paints them where the
//! text has the letter, and the text itself is there without ink.
use super::FontFace;
use crate::{Color, Point, Rect, Transform};
use postext_shaping::{
    paint::{self as p, PaintOutput, paint_glyph},
    ttf_parser::{Face, GlyphId, Tag},
};
use std::fmt::Write as _;
use std::sync::OnceLock;

/// The drawing of a glyph, with the box it fills in the units of the font
/// and y down.
#[derive(Debug)]
pub(crate) struct Picture {
    pub bounds: Rect,
    pub svg: String,
}

/// A glyph can have parts in the colour of the text.
struct Entry {
    color: Color,
    picture: Option<Picture>,
    next: OnceLock<Box<Entry>>,
}

/// The drawings of one face, made when a page first shows them.
pub(super) struct Drawings(Box<[OnceLock<Box<Entry>>]>);

impl Drawings {
    fn new(face: &Face<'_>) -> Option<Self> {
        let has = |tag: &[u8; 4]| face.raw_face().table(Tag::from_bytes(tag)).is_some();
        let count = if has(b"COLR") || has(b"SVG ") { face.number_of_glyphs() } else { return None };
        Some(Self((0..count).map(|_| OnceLock::new()).collect()))
    }
}

impl FontFace {
    /// Whether some of its glyphs have colours of their own.
    pub(crate) fn is_colored(&self) -> bool {
        self.drawings().is_some()
    }

    fn drawings(&self) -> Option<&Drawings> {
        self.drawings.get_or_init(|| Drawings::new(&self.open().ok()?)).as_ref()
    }

    /// The drawing of a glyph, or none for one with a plain outline.
    pub(crate) fn picture(&self, glyph: u16, color: Color) -> Option<&Picture> {
        let make = || Box::new(Entry { color, picture: self.draw(glyph, color), next: OnceLock::new() });
        let mut entry = self.drawings()?.0.get(usize::from(glyph))?.get_or_init(make);
        while entry.color != color {
            entry = entry.next.get_or_init(make);
        }
        entry.picture.as_ref()
    }

    fn draw(&self, glyph: u16, color: Color) -> Option<Picture> {
        let face = self.open().ok()?;
        let ink = u32::from_be_bytes([color.r, color.g, color.b, color.a]);
        let mut out = PaintOutput::default();
        paint_glyph(&face, GlyphId(glyph), 0, ink, &mut out);
        let mut drawing = Drawing { out: &out, body: String::new(), defs: String::new(), names: 0, area: None };
        if let [p::OP_IMAGE, p::IMG_SVG, _, _, at, len] = out.ops[..] {
            drawing.document(&face, glyph, out.blobs.get(at as usize..(at + len) as usize)?)?;
        } else {
            drawing.write()?;
        }
        let r = drawing.area.filter(|r| r.width > 0. && r.height > 0.)?;
        let mut svg = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox=""#);
        _ = write!(svg, r#"{} {} {} {}" width="{2}" height="{3}">"#, n(r.x), n(-r.bottom()), n(r.width), n(r.height));
        _ = write!(svg, r#"<defs>{}</defs><g transform="scale(1 -1)">{}</g></svg>"#, drawing.defs, drawing.body);
        Some(Picture { bounds: Rect::new(r.x, -r.bottom(), r.width, r.height), svg })
    }
}

fn n(v: f64) -> f64 {
    (v * 1e4).round() / 1e4
}

fn matrix(t: Transform) -> String {
    let [a, b, c, d, e, f] = t.0.map(n);
    format!("matrix({a} {b} {c} {d} {e} {f})")
}

struct Drawing<'a> {
    out: &'a PaintOutput,
    body: String,
    defs: String,
    names: usize,
    area: Option<Rect>,
}

/// An outline that the paint after it fills, and where it stands.
struct Clip {
    path: String,
    map: Transform,
    area: Rect,
}

const STEPS: usize = 96;

impl Drawing<'_> {
    fn float(&self, at: u32, i: usize) -> f64 {
        self.out.floats.get(at as usize + i).copied().map_or(0., f64::from)
    }

    /// An outline as path data, and the box of its points.
    fn outline(&self, from: u32, count: u32, coords: u32) -> Option<(String, Rect)> {
        let mut at = coords as usize;
        let mut path = String::new();
        let mut area: Option<Rect> = None;
        for &op in self.out.path_cmds.get(from as usize..(from + count) as usize)? {
            let (letter, points) = match op {
                p::PATH_MOVE => ('M', 1),
                p::PATH_LINE => ('L', 1),
                p::PATH_QUAD => ('Q', 2),
                p::PATH_CUBIC => ('C', 3),
                _ => ('Z', 0),
            };
            path.push(letter);
            for _ in 0..points {
                let (x, y) = (f64::from(*self.out.path_coords.get(at)?), f64::from(*self.out.path_coords.get(at + 1)?));
                at += 2;
                _ = write!(path, "{} {} ", n(x), n(y));
                let dot = Rect::new(x, y, 0., 0.);
                area = Some(area.map_or(dot, |r| r.union(dot)));
            }
        }
        Some((path, area?))
    }

    fn write(&mut self) -> Option<()> {
        let ops = &self.out.ops;
        let mut maps = vec![Transform::IDENTITY];
        let mut clips: Vec<Option<Clip>> = vec![];
        let mut at = 0;
        while let Some(&op) = ops.get(at) {
            let arg = |i: usize| ops.get(at + 1 + i).copied().unwrap_or(0);
            let map = *maps.last()?;
            let mut size = 0;
            match op {
                p::OP_PUSH_TRANSFORM => {
                    let own = Transform(std::array::from_fn(|i| self.float(arg(0), i)));
                    maps.push(own.then(map));
                    size = 1;
                }
                p::OP_POP_TRANSFORM => _ = maps.pop(),
                p::OP_PUSH_CLIP_PATH => {
                    let made = self.outline(arg(0), arg(1), arg(2));
                    clips.push(Some(match made {
                        Some((path, area)) => Clip { path, map, area: map.bounds(area) },
                        None => Clip { path: String::new(), map, area: Rect::default() },
                    }));
                    size = 3;
                }
                // The box of a glyph says how much it can take, and its
                // parts do not leave it.
                p::OP_PUSH_CLIP_RECT => {
                    clips.push(None);
                    size = 1;
                }
                p::OP_POP_CLIP => _ = clips.pop(),
                p::OP_SOLID => {
                    self.fill(&clips, arg(0));
                    size = 2;
                }
                p::OP_LINEAR | p::OP_RADIAL | p::OP_SWEEP => {
                    self.gradient(op, &clips, map, [arg(0), arg(1), arg(2), arg(3)]);
                    size = 4;
                }
                p::OP_PUSH_GROUP => self.body.push_str("<g>"),
                // Modes other than "over" are painted as over, as in 1.x.
                p::OP_POP_GROUP => {
                    self.body.push_str("</g>");
                    size = 1;
                }
                _ => return None,
            }
            at += 1 + size;
        }
        Some(())
    }

    /// A drawing of the `SVG ` table, whose document can hold several glyphs.
    fn document(&mut self, face: &Face<'_>, glyph: u16, data: &[u8]) -> Option<()> {
        let source = std::str::from_utf8(data).ok()?;
        let source = &source[source.find("<svg")?..];
        self.defs.push_str(source);
        _ = write!(self.body, r##"<use href="#glyph{glyph}" transform="scale(1 -1)"/>"##);
        // The document does not say how much the glyph fills.
        let em = f64::from(face.units_per_em());
        let width = f64::from(face.glyph_hor_advance(GlyphId(glyph))?).max(em);
        let (foot, head) = (f64::from(face.descender()).min(-0.25 * em), f64::from(face.ascender()).max(em));
        self.area = Some(Rect::new(0., foot, width, head - foot));
        Some(())
    }

    fn name(&mut self) -> usize {
        self.names += 1;
        self.names
    }

    /// Paint the innermost outline within the ones around it.
    fn shape(&mut self, clips: &[Option<Clip>], paint: &str) {
        let paths: Vec<_> = clips.iter().flatten().collect();
        let Some((last, around)) = paths.split_last() else { return };
        if paths.iter().any(|c| c.path.is_empty()) {
            return;
        }
        let area = around.iter().try_fold(last.area, |a, c| a.intersection(c.area));
        let Some(area) = area else { return };
        for clip in around {
            let id = self.name();
            _ = write!(
                self.defs,
                r#"<clipPath id="c{id}"><path transform="{}" d="{}"/></clipPath>"#,
                matrix(clip.map),
                clip.path
            );
            _ = write!(self.body, r##"<g clip-path="url(#c{id})">"##);
        }
        _ = write!(self.body, r#"<path transform="{}" d="{}" {paint}/>"#, matrix(last.map), last.path);
        self.body.push_str(&"</g>".repeat(around.len()));
        self.area = Some(self.area.map_or(area, |r| r.union(area)));
    }

    fn fill(&mut self, clips: &[Option<Clip>], rgba: u32) {
        let (hex, alpha) = ink(rgba);
        if alpha > 0. {
            self.shape(clips, &format!(r#"fill="{hex}" fill-opacity="{}""#, n(alpha)));
        }
    }

    fn gradient(&mut self, op: u32, clips: &[Option<Clip>], map: Transform, [at, extend, first, count]: [u32; 4]) {
        let word = |i: u32| self.out.stops.get(i as usize).copied().unwrap_or(0);
        let mut stops: Vec<_> =
            (first..first + count).map(|i| (f64::from(f32::from_bits(word(2 * i))), word(2 * i + 1))).collect();
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (Some(&(low, start)), Some(&(high, end))) = (stops.first(), stops.last()) else { return };
        let Some(clip) = clips.iter().rev().flatten().next() else { return };
        // The gradient is placed in the coordinates of the outline.
        let Some(back) = clip.map.inverse() else { return };
        let place = map.then(back);
        let v: [f64; 6] = std::array::from_fn(|i| self.float(at, i));
        if op == p::OP_SWEEP {
            return self.sweep(clips, place, &stops, v);
        }
        if high - low < 1e-6 {
            return self.fill(clips, if extend == 0 { end } else { start });
        }
        // SVG has its stops between 0 and 1. The line is moved instead.
        let along = |a: f64, b: f64, t: f64| a + (b - a) * t;
        let geometry = if op == p::OP_LINEAR {
            let [x0, y0, mut x1, mut y1, x2, y2] = v;
            // The third point turns the bands away from a right angle.
            let (px, py) = (y2 - y0, x0 - x2);
            let square = px * px + py * py;
            if square > 0. {
                let k = ((x1 - x0) * px + (y1 - y0) * py) / square;
                (x1, y1) = (x0 + px * k, y0 + py * k);
            }
            let end = |t| (n(along(x0, x1, t)), n(along(y0, y1, t)));
            let ((a, b), (c, d)) = (end(low), end(high));
            format!(r#"linearGradient x1="{a}" y1="{b}" x2="{c}" y2="{d}""#)
        } else {
            let [x0, y0, r0, x1, y1, r1] = v;
            let end = |t| [along(x0, x1, t), along(y0, y1, t), along(r0, r1, t).max(0.)].map(n);
            let (mut a, mut b) = (end(low), end(high));
            if a[2] > b[2] {
                (a, b) = (b, a);
                stops.iter_mut().for_each(|s| s.0 = low + high - s.0);
                stops.reverse();
            }
            format!(
                r#"radialGradient fx="{}" fy="{}" fr="{}" cx="{}" cy="{}" r="{}""#,
                a[0], a[1], a[2], b[0], b[1], b[2]
            )
        };
        let id = self.name();
        let kind = geometry.split(' ').next().unwrap_or_default().to_owned();
        let spread = ["pad", "repeat", "reflect"][extend.min(2) as usize];
        _ = write!(
            self.defs,
            r#"<{geometry} id="g{id}" gradientUnits="userSpaceOnUse" spreadMethod="{spread}" gradientTransform="{}">"#,
            matrix(place)
        );
        for (t, rgba) in &stops {
            let (hex, alpha) = ink(*rgba);
            let t = n((t - low) / (high - low));
            _ = write!(self.defs, r#"<stop offset="{t}" stop-color="{hex}" stop-opacity="{}"/>"#, n(alpha));
        }
        _ = write!(self.defs, "</{kind}>");
        self.shape(clips, &format!(r##"fill="url(#g{id})""##));
    }

    /// A gradient round a point, in thin sectors.
    fn sweep(&mut self, clips: &[Option<Clip>], place: Transform, stops: &[(f64, u32)], v: [f64; 6]) {
        let Some(clip) = clips.iter().rev().flatten().next() else { return };
        let Some(back) = clip.map.inverse() else { return };
        let area = back.bounds(clip.area);
        let centre = place.apply(Point::new(v[0], v[1]));
        let far = [
            Point::new(area.x, area.y),
            Point::new(area.right(), area.y),
            Point::new(area.x, area.bottom()),
            Point::new(area.right(), area.bottom()),
        ];
        let reach = far.into_iter().map(|q| q.distance_squared(centre).sqrt()).fold(1., f64::max) * 1.1;
        let reach = reach / place.factor().max(1e-9);
        let (from, to) = (v[2], if v[3] > v[2] { v[3] } else { v[2] + std::f64::consts::TAU });
        let id = self.name();
        _ = write!(self.defs, r#"<clipPath id="c{id}"><path d="{}"/></clipPath>"#, clip.path);
        _ = write!(self.body, r##"<g transform="{}"><g clip-path="url(#c{id})">"##, matrix(clip.map));
        for i in 0..STEPS {
            let turn = |k: f64| std::f64::consts::TAU * k / STEPS as f64;
            // Each sector goes a little under the next, so no gap shows.
            let (a, b) = (turn(i as f64), turn(i as f64 + 1.4));
            let (hex, alpha) = ink(between(stops, (turn(i as f64 + 0.5) - from) / (to - from)));
            let edge = |t: f64| place.apply(Point::new(v[0] + reach * t.cos(), v[1] + reach * t.sin()));
            let (a, b) = (edge(a), edge(b));
            _ = write!(
                self.body,
                r#"<path d="M{} {}L{} {}L{} {}Z" fill="{hex}" fill-opacity="{}"/>"#,
                n(centre.x),
                n(centre.y),
                n(a.x),
                n(a.y),
                n(b.x),
                n(b.y),
                n(alpha)
            );
        }
        self.body.push_str("</g></g>");
        self.area = Some(self.area.map_or(clip.area, |r| r.union(clip.area)));
    }
}

fn ink(rgba: u32) -> (String, f64) {
    (format!("#{:06x}", rgba >> 8), f64::from(rgba & 255) / 255.)
}

/// The colour of a place between the stops.
fn between(stops: &[(f64, u32)], t: f64) -> u32 {
    let after = stops.iter().position(|s| s.0 >= t);
    let (a, b) = match after {
        Some(0) => return stops[0].1,
        Some(i) => (stops[i - 1], stops[i]),
        None => return stops[stops.len() - 1].1,
    };
    let k = if b.0 > a.0 { (t - a.0) / (b.0 - a.0) } else { 1. };
    let (a, b) = (a.1.to_be_bytes(), b.1.to_be_bytes());
    let mix = |i: usize| (f64::from(a[i]) + (f64::from(b[i]) - f64::from(a[i])) * k).round() as u8;
    u32::from_be_bytes(std::array::from_fn(mix))
}
